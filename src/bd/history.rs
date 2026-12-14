use anyhow::{Result, ensure};
use ratatui::crossterm::event::KeyCode;
use serde::Deserialize;

#[derive(Debug)]
pub struct History {
    root: String,
    response: Versions,
    base: Option<usize>,
    inspected: Option<usize>,
}

#[derive(Debug, Deserialize)]
struct Versions {
    recording: bool,
    versions: Vec<Version>,
}

// bd versions publishes revision metadata. The saved issue state is represented
// in the response only by its size.
#[derive(Debug, Deserialize)]
struct Version {
    issue_id: String,
    local_revision: u64,
    epoch: u64,
    change_actor: String,
    change_at: String,
    change_message: String,
    attribution_status: String,
    removed_at: Option<String>,
    removed_reason: String,
    removed_restriction: String,
    state_bytes: u64,
}

pub fn parse(bytes: &[u8], root: &str) -> Result<History> {
    let response: Versions = super::parse_response(bytes)?;
    ensure!(
        response.recording || !response.versions.is_empty(),
        "versioned history is not being recorded and no versions were returned"
    );
    ensure!(
        response
            .versions
            .iter()
            .all(|version| version.issue_id == root && version.local_revision > 0),
        "bd versions returned an invalid issue ID or revision for {root}"
    );
    Ok(History {
        root: root.into(),
        response,
        base: None,
        inspected: None,
    })
}

impl History {
    pub fn rows(&self) -> Vec<String> {
        let versions = &self.response.versions;
        if let Some(selected) = self.inspected {
            return self.inspect(selected);
        }
        if versions.is_empty() {
            return vec![format!(
                "No versions recorded for {} (recording on). Legacy issues are never backfilled",
                self.root
            )];
        }

        let recording = if self.response.recording {
            ""
        } else {
            " · Recording off"
        };
        versions
            .iter()
            .enumerate()
            .map(|(index, version)| {
                let base = if Some(index) == self.base {
                    " [base]"
                } else {
                    ""
                };
                let removed = if version.removed_at.is_some() {
                    " · Removed"
                } else {
                    ""
                };
                format!(
                    "Rev {}{} · {} · {}{}{}",
                    version.local_revision,
                    base,
                    version.change_at,
                    version.change_actor,
                    removed,
                    recording
                )
            })
            .collect()
    }

    pub fn key(&mut self, index: &mut usize, key: KeyCode) {
        match (self.inspected, key) {
            (Some(selected), KeyCode::Backspace) => {
                self.inspected = None;
                *index = selected;
            }
            (None, KeyCode::Enter) if *index < self.response.versions.len() => {
                self.inspected = Some(*index);
                *index = 0;
            }
            (None, KeyCode::Char(' ')) if *index < self.response.versions.len() => {
                self.base = (self.base != Some(*index)).then_some(*index);
            }
            _ => {}
        }
    }

    fn inspect(&self, selected: usize) -> Vec<String> {
        let version = &self.response.versions[selected];
        let base = self.base.filter(|&index| index != selected);
        let recording = if self.response.recording { "on" } else { "off" };
        let mut rows = vec![format!(
            "{} · Rev {} · Recording {recording}",
            self.root, version.local_revision
        )];
        let fields = version.fields();

        if let Some(base) = base {
            let base = &self.response.versions[base];
            rows.push(format!(
                "Revision metadata compared with rev {}",
                base.local_revision
            ));
            let original_len = rows.len();
            for ((label, current), (_, previous)) in fields.into_iter().zip(base.fields()) {
                if previous != current {
                    rows.push(format!(
                        "{label}: {} → {}",
                        display(previous),
                        display(current)
                    ));
                }
            }
            if rows.len() == original_len {
                rows.push("No metadata changes".into());
            }
        } else {
            rows.push("Revision metadata · bd omits snapshot contents".into());
            rows.extend(
                fields
                    .into_iter()
                    .map(|(label, value)| format!("{label}: {}", display(value))),
            );
        }
        rows
    }
}

fn display(value: Option<String>) -> String {
    match value {
        None => "—".into(),
        Some(s) if s.is_empty() => "\"\"".into(),
        Some(s) if s == "—" => "\\—".into(),
        Some(s) => s.escape_debug().to_string(),
    }
}

impl Version {
    fn fields(&self) -> [(&'static str, Option<String>); 9] {
        [
            ("Epoch", Some(self.epoch.to_string())),
            ("Changed at", Some(self.change_at.clone())),
            ("Actor", Some(self.change_actor.clone())),
            ("Message", Some(self.change_message.clone())),
            ("Attribution", Some(self.attribution_status.clone())),
            ("Removed at", self.removed_at.clone()),
            ("Removal reason", Some(self.removed_reason.clone())),
            (
                "Removal restriction",
                Some(self.removed_restriction.clone()),
            ),
            ("Snapshot bytes", Some(self.state_bytes.to_string())),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    fn version(revision: u64, message: &str) -> Value {
        json!({
            "issue_id": "btui-1",
            "local_revision": revision,
            "epoch": 1,
            "change_actor": "fixture",
            "change_at": "2026-12-10T12:00:00Z",
            "change_message": message,
            "attribution_status": "claimed",
            "removed_at": null,
            "removed_reason": "",
            "removed_restriction": "",
            "state_bytes": 100
        })
    }

    #[test]
    fn inspects_and_compares_recorded_versions_after_recording_stops() {
        let payload = json!({"schema_version": 1, "data": {
            "recording": false,
            "versions": [version(2, "Updated"), version(1, "Created")]
        }});
        let mut history = parse(&serde_json::to_vec(&payload).unwrap(), "btui-1").unwrap();
        let mut index = 1;
        assert_eq!(history.rows().len(), 2);
        assert!(history.rows()[0].contains("Rev 2"));
        assert!(history.rows()[0].contains("Recording off"));

        history.key(&mut index, KeyCode::Enter);
        assert_eq!(index, 0);
        assert!(history.rows().iter().any(|row| row == "Message: Created"));
        history.key(&mut index, KeyCode::Backspace);
        assert_eq!(index, 1);

        history.key(&mut index, KeyCode::Char(' '));
        assert!(history.rows()[1].contains("[base]"));
        index = 0;
        history.key(&mut index, KeyCode::Enter);
        assert!(
            history
                .rows()
                .iter()
                .any(|row| row == "Message: Created → Updated")
        );
        assert!(!history.rows().iter().any(|row| row.starts_with("Actor:")));
        index = 3;
        history.key(&mut index, KeyCode::Backspace);
        assert_eq!(index, 0);
        assert!(history.rows()[1].contains("[base]"));
    }

    #[test]
    fn compares_raw_metadata_before_escaping_distinct_values() {
        for (old, new, expected) in [
            (r"a\nb", "a\nb", r"Message: a\\nb → a\nb"),
            ("", "—", "Message: \"\" → \\—"),
        ] {
            let payload = json!({"recording":true,"versions":[version(1, old), version(2, new)]});
            let mut history = parse(&serde_json::to_vec(&payload).unwrap(), "btui-1").unwrap();
            let mut index = 0;
            history.key(&mut index, KeyCode::Char(' '));
            index = 1;
            history.key(&mut index, KeyCode::Enter);
            assert!(history.rows().iter().any(|row| row == expected));
        }
    }

    #[test]
    fn handles_legacy_empty_and_disabled_separately() {
        let mut history = parse(br#"{"recording":true,"versions":[]}"#, "btui-1").unwrap();
        let mut index = 0;
        history.key(&mut index, KeyCode::Enter);
        history.key(&mut index, KeyCode::Char(' '));
        assert_eq!(
            history.rows(),
            ["No versions recorded for btui-1 (recording on). Legacy issues are never backfilled"]
        );

        let disabled = br#"{"error":"versioned history is not being recorded on this store, and nothing was recorded earlier."}"#;
        let error = parse(disabled, "btui-1").unwrap_err();
        assert!(
            error
                .to_string()
                .contains("versioned history is not being recorded")
        );
    }

    #[test]
    fn preserves_removed_revision_details() {
        let mut removed = version(1, "");
        removed["removed_at"] = json!("2026-12-11T12:00:00Z");
        removed["removed_restriction"] = json!("gone-erasure");
        let payload = json!({"recording": true, "versions": [removed]});
        let mut history = parse(payload.to_string().as_bytes(), "btui-1").unwrap();
        assert!(history.rows()[0].contains("Removed"));
        history.key(&mut 0, KeyCode::Enter);
        assert!(
            history
                .rows()
                .iter()
                .any(|row| row == "Removal restriction: gone-erasure")
        );
    }

    #[test]
    fn rejects_malformed_and_mismatched_responses() {
        for bytes in [
            &b"{"[..],
            br#"{"recording":true,"versions":null}"#,
            br#"{"versions":[]}"#,
            br#"{"recording":true,"versions":[{"local_revision":1}]}"#,
            br#"{"schema_version":2,"data":{"recording":true,"versions":[]}}"#,
            br#"{"schema_version":1,"pagination":{"returned":0,"truncated":true},"data":{"recording":true,"versions":[]}}"#,
        ] {
            assert!(parse(bytes, "btui-1").is_err());
        }

        let payload = json!({"recording": true, "versions": [version(1, "Created")]});
        assert!(parse(payload.to_string().as_bytes(), "btui-other").is_err());
    }
}
