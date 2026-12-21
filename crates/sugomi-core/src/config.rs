//! `sugomi.json`: the project's configuration file, with a section for each command that has
//! one. Each command reads and validates its own section.

use std::path::{Path, PathBuf};

pub const FILE_NAME: &str = "sugomi.json";

/// Where the JSON Schema of `sugomi.json` is published.
pub const SCHEMA_URL: &str = "https://unpkg.com/sugomi/schema.json";

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// There is no `sugomi.json` at the root: its path.
    Missing(PathBuf),
    /// The file is unreadable or not a JSON object: why.
    Invalid(String),
    /// The file has no section of this name.
    NoSection(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing(path) => write!(f, "{} not found", path.display()),
            Self::Invalid(reason) => write!(f, "invalid {FILE_NAME}: {reason}"),
            Self::NoSection(name) => write!(f, "{FILE_NAME} has no `{name}` section"),
        }
    }
}

/// The section `name` of the `sugomi.json` at `root`, as written.
pub fn section(root: &Path, name: &str) -> Result<serde_json::Value, Error> {
    let path = root.join(FILE_NAME);
    if !path.exists() {
        return Err(Error::Missing(path));
    }
    let text = std::fs::read_to_string(&path).map_err(|e| Error::Invalid(e.to_string()))?;
    let file: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| Error::Invalid(e.to_string()))?;
    let serde_json::Value::Object(mut sections) = file else {
        return Err(Error::Invalid("expected an object".into()));
    };
    sections
        .remove(name)
        .ok_or_else(|| Error::NoSection(name.into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn project(text: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(FILE_NAME), text).unwrap();
        dir
    }

    #[test]
    fn a_section_is_read_by_its_name_and_the_others_are_left_to_their_command() {
        let dir = project(r#"{ "$schema": "x", "dead": { "a": 1 }, "other": [] }"#);
        assert_eq!(section(dir.path(), "dead"), Ok(json!({ "a": 1 })));
        assert_eq!(section(dir.path(), "other"), Ok(json!([])));
    }

    #[test]
    fn a_missing_section_is_an_error() {
        let dir = project(r#"{ "entries": {} }"#);
        let error = section(dir.path(), "dead").unwrap_err();
        assert_eq!(error, Error::NoSection("dead".into()));
        assert_eq!(error.to_string(), "sugomi.json has no `dead` section");
    }

    #[test]
    fn a_missing_file_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let error = section(dir.path(), "dead").unwrap_err();
        assert_eq!(error, Error::Missing(dir.path().join(FILE_NAME)));
        let path = dir.path().join(FILE_NAME);
        assert_eq!(error.to_string(), format!("{} not found", path.display()));
    }

    #[test]
    fn a_file_that_is_no_json_object_is_an_error() {
        let error = section(project("{ nope").path(), "dead").unwrap_err();
        assert!(
            error
                .to_string()
                .starts_with("invalid sugomi.json: key must be a string"),
            "{error}"
        );
        assert_eq!(
            section(project("[]").path(), "dead"),
            Err(Error::Invalid("expected an object".into()))
        );
    }

    #[test]
    fn an_unreadable_file_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join(FILE_NAME)).unwrap();
        let error = section(dir.path(), "dead").unwrap_err();
        assert!(matches!(error, Error::Invalid(_)), "{error:?}");
    }
}
