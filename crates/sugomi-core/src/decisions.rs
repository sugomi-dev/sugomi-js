//! The `decisions` section of `sugomi.json`: the architecture decisions the rules of the
//! commands keep. A rule names the decision it keeps (`"decision": "ADR-014"`); the decision
//! says what was chosen, why, and what was rejected.

use std::path::Path;

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};

/// One string or a list of them, as a list.
#[derive(Deserialize, JsonSchema)]
#[serde(untagged)]
enum OneOrMany {
    One(String),
    Many(Vec<String>),
}

fn one_or_many<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<String>, D::Error> {
    Ok(match OneOrMany::deserialize(deserializer)? {
        OneOrMany::One(one) => vec![one],
        OneOrMany::Many(many) => many,
    })
}

/// An architecture decision.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Decision {
    /// How the rules name it: `ADR-014`.
    pub id: String,
    pub title: String,
    /// The reason for the choice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// Where it is written in full; carried as is, never checked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    /// `proposed`, `accepted`, `deprecated`...
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    /// The decisions it replaces: an id or a list of them.
    #[serde(
        default,
        deserialize_with = "one_or_many",
        skip_serializing_if = "Vec::is_empty"
    )]
    #[schemars(with = "OneOrMany")]
    pub supersedes: Vec<String>,
    /// The options weighed and rejected, so that nobody proposes them again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alternatives: Vec<Alternative>,
    /// How it is kept: by the rules that name it, or `none` when no rule can keep it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enforcement: Option<String>,
    /// Why no rule keeps it, when `enforcement` is `none`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why_not_enforceable: Option<String>,
    /// The paths it applies to: a glob or a list of them.
    #[serde(
        default,
        deserialize_with = "one_or_many",
        skip_serializing_if = "Vec::is_empty"
    )]
    #[schemars(with = "OneOrMany")]
    pub scope: Vec<String>,
    /// Why its scope holds nothing yet, when it is written before the code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub not_yet: Option<String>,
}

/// An option a decision rejected.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Alternative {
    pub option: String,
    pub why_not: String,
    /// The rule that refuses it, when one does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused_by: Option<String>,
}

/// The decisions of the `sugomi.json` at `root`: none without the file or the section.
pub fn load(root: &Path) -> Result<Vec<Decision>, String> {
    use crate::config::Error;
    let section = match crate::config::section(root, "decisions") {
        Ok(section) => section,
        Err(Error::Missing(_) | Error::NoSection(_)) => return Ok(Vec::new()),
        Err(error) => return Err(error.to_string()),
    };
    let decisions: Vec<Decision> = serde_json::from_value(section)
        .map_err(|error| format!("invalid sugomi.json: decisions: {error}"))?;
    let mut seen = std::collections::BTreeSet::new();
    if let Some(twice) = decisions.iter().find(|d| !seen.insert(&d.id)) {
        return Err(format!(
            "invalid sugomi.json: decisions: `{}` is declared twice",
            twice.id
        ));
    }
    Ok(decisions)
}

/// An error for the first rule of `rules` (its id, and the decision it names) that names a
/// decision `decisions` does not declare.
pub fn check<'a>(
    decisions: &[Decision],
    mut rules: impl Iterator<Item = (&'a str, &'a str)>,
) -> Result<(), String> {
    match rules.find(|(_, decision)| !decisions.iter().any(|d| d.id == *decision)) {
        Some((rule, decision)) => Err(format!(
            "invalid sugomi.json: the rule `{rule}` keeps the decision `{decision}`, which \
             decisions does not declare"
        )),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(text: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(crate::config::FILE_NAME), text).unwrap();
        dir
    }

    #[test]
    fn decisions_are_read_with_what_they_rejected() {
        let dir = project(
            r#"{ "decisions": [
                { "id": "ADR-1", "title": "No HTTP in the domain", "why": "it is published",
                  "alternatives": [{ "option": "axios", "whyNot": "consumers inherit it", "refusedBy": "no-http" }],
                  "enforcement": "none", "whyNotEnforceable": "a review keeps it", "scope": ["domain/**"],
                  "supersedes": "ADR-0", "status": "accepted", "link": "docs/1.md", "notYet": "later" },
                { "id": "ADR-2", "title": "Two" }
            ] }"#,
        );
        let decisions = load(dir.path()).unwrap();
        assert_eq!(decisions.len(), 2);
        assert_eq!(
            decisions[0].alternatives[0].refused_by.as_deref(),
            Some("no-http")
        );
        assert_eq!(
            decisions[0].why_not_enforceable.as_deref(),
            Some("a review keeps it")
        );
        assert_eq!(decisions[1].why, None);
    }

    #[test]
    fn without_the_file_or_the_section_there_are_none() {
        assert_eq!(load(tempfile::tempdir().unwrap().path()), Ok(Vec::new()));
        assert_eq!(load(project("{}").path()), Ok(Vec::new()));
    }

    #[test]
    fn a_wrong_decision_is_an_error() {
        let error = load(project(r#"{ "decisions": [{ "id": "A" }] }"#).path()).unwrap_err();
        assert!(
            error.starts_with("invalid sugomi.json: decisions: missing field `title`"),
            "{error}"
        );
        let twice =
            r#"{ "decisions": [{ "id": "A", "title": "a" }, { "id": "A", "title": "b" }] }"#;
        assert_eq!(
            load(project(twice).path()),
            Err("invalid sugomi.json: decisions: `A` is declared twice".into())
        );
        assert!(
            load(project("[]").path())
                .unwrap_err()
                .contains("expected an object")
        );
    }

    #[test]
    fn a_rule_may_only_keep_a_declared_decision() {
        let decisions =
            load(project(r#"{ "decisions": [{ "id": "A", "title": "a" }] }"#).path()).unwrap();
        assert_eq!(check(&decisions, [("r1", "A")].into_iter()), Ok(()));
        assert_eq!(
            check(&decisions, [("r1", "A"), ("r2", "B")].into_iter()),
            Err("invalid sugomi.json: the rule `r2` keeps the decision `B`, which decisions does not declare".into())
        );
    }
}
