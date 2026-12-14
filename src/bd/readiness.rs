use super::{
    capability::{Capabilities, Feature, Unavailable, classify},
    *,
};
use std::collections::{HashMap, HashSet};

pub type Flags = HashMap<String, bool>;

pub(crate) fn flags(
    reader: &optional::Reader,
    caps: &Capabilities,
    ids: &[String],
) -> Result<Flags, Unavailable> {
    match caps.require(Feature::Flags) {
        Ok(()) => read_flags(reader, ids).map_err(classify),
        Err(Unavailable::Unsupported(_)) => {
            // A legacy blocked listing omits unnamed blockers. Only positive
            // membership of the complete ready set can authorize a launch.
            caps.require(Feature::Explain)?;
            let bytes = run(reader, &["--readonly", "ready", "--limit", "0", "--json"])
                .map_err(classify)?;
            let ready = parse_issues(&bytes).map_err(classify)?;
            let requested: HashSet<_> = ids.iter().collect();
            Ok(ready
                .into_iter()
                .filter(|row| requested.contains(&row.id))
                .map(|row| (row.id, false))
                .collect())
        }
        Err(e) => Err(e),
    }
}

fn read_flags(reader: &optional::Reader, ids: &[String]) -> Result<Flags> {
    if ids
        .iter()
        .any(|id| id.is_empty() || id.contains(char::is_whitespace))
    {
        bail!("invalid issue ID")
    }
    let output =
        checked_output(reader.with_input(&["--readonly", "blocked", "--flags", "--json"], ids)?)?;
    parse_flags(ids, &output)
}

fn parse_flags(ids: &[String], bytes: &[u8]) -> Result<Flags> {
    #[derive(Deserialize)]
    struct Flag {
        id: String,
        is_blocked: bool,
    }
    let mut flags = Flags::new();
    let expected: HashSet<_> = ids.iter().collect();
    for value in parse_response::<Vec<serde_json::Value>>(bytes)? {
        if !value.is_object() {
            bail!("expected named blocked flag fields")
        }
        let row: Flag = serde_json::from_value(value)?;
        if !expected.contains(&row.id) || flags.insert(row.id, row.is_blocked).is_some() {
            bail!("unexpected or duplicate blocked flag")
        }
    }
    Ok(flags)
}

#[derive(Debug)]
pub struct Explanation {
    pub blocked_ids: Vec<String>,
    pub summary: String,
    pub links: Vec<(String, String)>,
}

pub(crate) fn explain(
    reader: &optional::Reader,
    caps: &Capabilities,
    id: &str,
) -> Result<Explanation, Unavailable> {
    caps.require(Feature::Explain)?;
    let bytes = run(reader, &["--readonly", "ready", "--explain", "--json"]).map_err(classify)?;
    parse_explanation(&bytes, id, caps.require(Feature::DetailedReasons).is_ok()).map_err(classify)
}

pub(crate) fn parse_explanation(bytes: &[u8], id: &str, modern: bool) -> Result<Explanation> {
    #[derive(Deserialize)]
    struct Diagnostic {
        ready: Option<Vec<Row>>,
        blocked: Option<Vec<Row>>,
    }
    #[derive(Deserialize)]
    struct Row {
        id: String,
        reason: Option<String>,
        blocked_by_count: Option<usize>,
        blocked_by: Option<Vec<serde_json::Value>>,
        resolved_blockers: Option<Vec<String>>,
        pinned_dependencies: Option<Vec<String>>,
        open_dependencies: Option<Vec<String>>,
    }
    let report: Diagnostic = parse_response(bytes)?;
    // Why is one whole-graph observation. Keep every veto even if the
    // requested row is missing or ambiguous.
    let mut blocked_ids: Vec<_> = report
        .blocked
        .iter()
        .flatten()
        .map(|r| r.id.clone())
        .collect();
    let mut found = report
        .ready
        .into_iter()
        .flatten()
        .map(|r| (false, r))
        .chain(report.blocked.into_iter().flatten().map(|r| (true, r)))
        .filter(|(_, r)| r.id == id);
    let Some((blocked, row)) = found.next() else {
        return Ok(Explanation {
            blocked_ids,
            summary: format!("{id} absent from ready and blocked results. Readiness unknown"),
            links: vec![],
        });
    };
    if found.next().is_some() {
        blocked_ids.push(id.into());
        return Ok(Explanation {
            blocked_ids,
            summary: format!("Conflicting diagnostic for {id}. Readiness unknown"),
            links: vec![],
        });
    }
    let mut links = vec![];
    let mut summary = if blocked {
        "Blocked".to_owned()
    } else {
        "Ready".to_owned()
    };
    if !modern
        && row
            .resolved_blockers
            .as_ref()
            .is_some_and(|targets| !targets.is_empty())
    {
        summary.push_str(" · legacy reasons may include pinned dependencies");
    } else if let Some(reason) = row.reason {
        summary.push_str(&format!(" · {reason}"));
    }
    for entry in row.blocked_by.into_iter().flatten() {
        if let Some(target) = entry
            .as_str()
            .or_else(|| entry["id"].as_str())
            .filter(|s| !s.trim().is_empty())
        {
            let title = entry["title"].as_str().unwrap_or_default();
            links.push((target.into(), format!("Blocked by {target}  {title}")));
        }
    }
    if blocked && (links.is_empty() || row.blocked_by_count.unwrap_or_default() > links.len()) {
        summary.push_str(" · unnamed blocker");
    }
    for (label, targets) in [
        ("Pinned (never blocks)", row.pinned_dependencies),
        ("Open (nonblocking)", row.open_dependencies),
        (
            if modern {
                "Resolved"
            } else {
                "Legacy resolved (may be pinned)"
            },
            row.resolved_blockers,
        ),
    ] {
        for target in targets.into_iter().flatten() {
            links.push((target.clone(), format!("{label}  {target}")));
        }
    }
    Ok(Explanation {
        blocked_ids,
        summary,
        links,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn omitted_is_unknown_and_invalid_batches_fail_closed() {
        let ids = ["a".into(), "b".into(), "c".into()];
        let flags = parse_flags(
            &ids,
            br#"[{"id":"a","is_blocked":true},{"id":"b","is_blocked":false}]"#,
        )
        .unwrap();
        assert_eq!(flags.get("a"), Some(&true));
        assert_eq!(flags.get("b"), Some(&false));
        assert!(!flags.contains_key("c"));
        for bytes in [
            r#"[["a",false]]"#,
            r#"{"schema_version":1,"data":[["a",false]]}"#,
            r#"[{"id":"a"}]"#,
            r#"[{"id":"d","is_blocked":false}]"#,
            r#"[{"id":"a","is_blocked":true},{"id":"a","is_blocked":false}]"#,
        ] {
            assert!(parse_flags(&ids, bytes.as_bytes()).is_err());
        }
    }
    #[test]
    fn explain_variants() {
        let report=br#"{"ready":[{"id":"a","pinned_dependencies":["p"],"open_dependencies":["o"]}],"blocked":[{"id":"b","blocked_by":["a",{"id":"p"}]},{"id":"c","blocked_by":null}]}"#;
        assert_eq!(parse_explanation(report, "a", true).unwrap().links.len(), 2);
        assert_eq!(
            parse_explanation(report, "b", true).unwrap().links[0].0,
            "a"
        );
        assert!(
            parse_explanation(report, "c", true)
                .unwrap()
                .summary
                .contains("unnamed")
        );
        let absent = parse_explanation(report, "d", true).unwrap();
        assert!(absent.summary.contains("Readiness unknown"));
        assert_eq!(absent.blocked_ids, ["b", "c"]);
        let legacy = parse_explanation(
            br#"{"ready":[{"id":"a","resolved_blockers":["p"],"reason":"1 blocker resolved"}]}"#,
            "a",
            false,
        )
        .unwrap();
        assert!(legacy.summary.contains("pinned"));
        assert!(!legacy.summary.contains("1 blocker resolved"));
        assert!(
            parse_explanation(
                br#"{"ready":[{"id":"a"}],"blocked":[{"id":"a"}]}"#,
                "a",
                true
            )
            .unwrap()
            .summary
            .contains("Conflicting diagnostic")
        );
    }
}
