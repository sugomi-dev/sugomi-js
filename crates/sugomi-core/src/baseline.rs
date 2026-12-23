//! The baseline: findings a project has decided to accept for now, in `sugomi.baseline.json`
//! beside `sugomi.json`. A report leaves them out and says how many it left out, and how many
//! entries no longer occur: debt paid, and an entry that could hide the finding coming back.

use std::collections::BTreeSet;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::findings::Finding;

/// The file of the baseline, at the root of the project.
pub const FILE: &str = "sugomi.baseline.json";

/// A finding accepted: every finding of `rule` in `file`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub rule: String,
    pub file: String,
    /// What its first finding said when the baseline was last written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finding: Option<String>,
    /// Why it is accepted: written by whoever accepts it, never by sugomi.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Baseline {
    pub accepted: Vec<Entry>,
}

/// The baseline of the project at `root`, or `None` when it has none.
pub fn load(root: &Path) -> Result<Option<Baseline>, String> {
    parse(std::fs::read_to_string(root.join(FILE)).ok())
}

/// The baseline of the project at `root` as it was at the git `reference`, or `None` when it
/// had none.
pub fn at(root: &Path, reference: &str) -> Result<Option<Baseline>, String> {
    parse(crate::changes::show(root, reference, FILE)?)
}

fn parse(text: Option<String>) -> Result<Option<Baseline>, String> {
    let Some(text) = text else {
        return Ok(None);
    };
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|error| format!("{FILE}: {error}"))
}

impl Baseline {
    /// Whether `finding` is accepted.
    pub fn accepts(&self, finding: &Finding) -> bool {
        (self.accepted.iter()).any(|e| e.rule == finding.rule && e.file == finding.file)
    }

    /// The entries of the rules in `rules` that no finding of `findings` matches anymore.
    pub fn gone(&self, findings: &[Finding], rules: &[String]) -> usize {
        let found: BTreeSet<(&str, &str)> = (findings.iter())
            .map(|f| (f.rule.as_str(), f.file.as_str()))
            .collect();
        (self.accepted.iter())
            .filter(|e| rules.contains(&e.rule) && !found.contains(&(&e.rule, &e.file)))
            .count()
    }

    /// The baseline that accepts `findings`: an entry for each rule and file, with the message of
    /// its first finding and the note it had in `previous`, if any.
    pub fn of(findings: &[Finding], previous: Option<&Baseline>) -> Self {
        let mut seen = BTreeSet::new();
        let mut accepted = Vec::new();
        for finding in findings {
            if !seen.insert((finding.rule.clone(), finding.file.clone())) {
                continue;
            }
            let kept = (previous.into_iter().flat_map(|b| &b.accepted))
                .find(|e| e.rule == finding.rule && e.file == finding.file);
            accepted.push(Entry {
                rule: finding.rule.clone(),
                file: finding.file.clone(),
                finding: Some(finding.message.clone()),
                note: kept.and_then(|e| e.note.clone()),
            });
        }
        accepted.sort_by(|a, b| (&a.rule, &a.file).cmp(&(&b.rule, &b.file)));
        Self { accepted }
    }

    /// Writes it at the root of the project.
    pub fn write(&self, root: &Path) -> Result<(), String> {
        let text = serde_json::to_string_pretty(self).expect("JSON") + "\n";
        std::fs::write(root.join(FILE), text).map_err(|error| format!("{FILE}: {error}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::findings::Level;

    fn finding(rule: &str, file: &str, message: &str) -> Finding {
        Finding {
            rule: rule.into(),
            level: Level::Error,
            file: file.into(),
            line: None,
            message: message.into(),
            why: None,
            decision: None,
            import: None,
        }
    }

    #[test]
    fn a_baseline_accepts_every_finding_of_a_rule_in_a_file_and_keeps_its_notes() {
        let findings = [
            finding("b", "x.ts", "one"),
            finding("a", "y.ts", "two"),
            finding("a", "y.ts", "three"),
        ];
        let previous = Baseline {
            accepted: vec![Entry {
                rule: "a".into(),
                file: "y.ts".into(),
                finding: None,
                note: Some("decided".into()),
            }],
        };
        let baseline = Baseline::of(&findings, Some(&previous));
        assert_eq!(
            baseline.accepted,
            [
                Entry {
                    rule: "a".into(),
                    file: "y.ts".into(),
                    finding: Some("two".into()),
                    note: Some("decided".into())
                },
                Entry {
                    rule: "b".into(),
                    file: "x.ts".into(),
                    finding: Some("one".into()),
                    note: None
                },
            ]
        );
        assert!(baseline.accepts(&finding("a", "y.ts", "")));
        assert!(!baseline.accepts(&finding("a", "x.ts", "")));
        let rules = ["a".to_string(), "c".to_string()];
        assert_eq!(baseline.gone(&findings[..1], &rules), 1);
        assert_eq!(baseline.gone(&findings, &rules), 0);
    }

    #[test]
    fn a_baseline_is_read_and_written_beside_sugomi_json() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load(dir.path()), Ok(None));
        let baseline = Baseline::of(&[finding("a", "x.ts", "m")], None);
        baseline.write(dir.path()).unwrap();
        assert_eq!(load(dir.path()), Ok(Some(baseline)));
        std::fs::write(dir.path().join(FILE), "[]").unwrap();
        assert!(
            load(dir.path())
                .unwrap_err()
                .starts_with("sugomi.baseline.json: ")
        );
        let file = dir.path().join("file");
        std::fs::write(&file, "").unwrap();
        assert!(
            Baseline::default()
                .write(&file)
                .unwrap_err()
                .starts_with("sugomi.baseline.json: ")
        );
    }
}
