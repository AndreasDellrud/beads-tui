//! Release-qualified command shapes. A transport may still refuse a supported
//! command, so classify actual reads separately from the executable probe.
use super::{CommandRunner, parse_response, run};
use semver::Version;
use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feature {
    Flags,
    Explain,
    DetailedReasons,
    Tree,
    RowLimit,
    Versions,
    Filters,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unavailable {
    Unsupported(String),
    Disabled(String),
    Failed(String),
}
impl std::fmt::Display for Unavailable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unsupported(s) => write!(f, "Unsupported: {s}"),
            Self::Disabled(s) => write!(f, "Disabled: {s}"),
            Self::Failed(s) => write!(f, "Read failed: {s}"),
        }
    }
}

pub fn classify(error: anyhow::Error) -> Unavailable {
    let message = format!("{error:#}");
    let lower = message.to_ascii_lowercase();
    if lower.contains("versioned history is not being recorded") {
        Unavailable::Disabled("Recording is off and no earlier history was recorded".into())
    } else if lower.contains("events journal is disabled") {
        Unavailable::Disabled("Events journal is disabled".into())
    } else if [
        "unknown command",
        "unknown flag",
        "not supported",
        "unsupported backend",
        "unsupported command",
        "unsupported operation",
        "capability not available",
        "does not support",
        "does not advertise",
        "only supported",
        "not available on",
        "not implemented",
        "requires a direct",
        "cannot serve version history",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
    {
        Unavailable::Unsupported(message)
    } else {
        Unavailable::Failed(message)
    }
}

#[derive(Clone, Debug)]
pub struct Capabilities(Result<Version, Unavailable>);
impl Capabilities {
    pub(crate) fn failed(&self) -> bool {
        self.0.is_err()
    }
    pub(crate) fn detect(reader: &super::optional::Reader) -> Self {
        Self::probe(reader)
    }
    fn probe(runner: &impl CommandRunner) -> Self {
        #[derive(Deserialize)]
        struct Release {
            version: String,
        }
        let result = run(runner, &["--readonly", "version", "--json"]).and_then(|bytes| {
            let release: Release = parse_response(&bytes)?;
            Ok(Version::parse(&release.version)?)
        });
        Self(result.map_err(|e| Unavailable::Failed(format!("bd version: {e:#}"))))
    }
    pub fn require(&self, feature: Feature) -> Result<(), Unavailable> {
        let version = self.0.as_ref().map_err(Clone::clone)?;
        let minimum = match feature {
            Feature::Explain | Feature::Tree => Version::new(1, 2, 2),
            Feature::RowLimit => Version::new(1, 3, 0),
            Feature::DetailedReasons | Feature::Flags | Feature::Versions | Feature::Filters => {
                Version::new(1, 4, 0)
            }
        };
        if version < &minimum || version.major != 1 {
            return Err(Unavailable::Unsupported(format!(
                "{feature:?} requires bd {minimum} or newer in 1.x (found {version})"
            )));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Probe(&'static str);
    impl CommandRunner for Probe {
        fn run(&self, args: &[&str]) -> std::io::Result<super::super::CommandResult> {
            assert_eq!(args, ["--readonly", "version", "--json"]);
            Ok(super::super::CommandResult {
                success: true,
                stdout: self.0.into(),
                stderr: vec![],
            })
        }
    }
    #[test]
    fn qualified_releases() {
        for (json, limit, modern) in [
            (r#"{"version":"1.2.2"}"#, false, false),
            (r#"{"version":"1.3.0"}"#, true, false),
            (r#"{"version":"1.3.4"}"#, true, false),
            (
                r#"{"schema_version":1,"data":{"version":"1.4.0"}}"#,
                true,
                true,
            ),
        ] {
            let caps = Capabilities::probe(&Probe(json));
            assert!(caps.require(Feature::Explain).is_ok());
            assert!(caps.require(Feature::Tree).is_ok());
            assert_eq!(caps.require(Feature::RowLimit).is_ok(), limit);
            for f in [Feature::Flags, Feature::Versions, Feature::Filters] {
                assert_eq!(caps.require(f).is_ok(), modern);
            }
        }
    }
    #[test]
    fn malformed_and_backend_failures() {
        for json in ["", "{}", r#"{"version":"bad"}"#] {
            assert!(matches!(
                Capabilities::probe(&Probe(json)).require(Feature::Flags),
                Err(Unavailable::Failed(_))
            ));
        }
        assert!(matches!(
            classify(anyhow::anyhow!(
                "this storage backend cannot serve version history"
            )),
            Unavailable::Unsupported(_)
        ));
        assert!(matches!(
            classify(anyhow::anyhow!("HTTP server does not advertise flags")),
            Unavailable::Unsupported(_)
        ));
        assert!(matches!(
            classify(anyhow::anyhow!("versioned history is not being recorded")),
            Unavailable::Disabled(_)
        ));
        assert!(matches!(
            classify(anyhow::anyhow!("database locked")),
            Unavailable::Failed(_)
        ));
    }
}
