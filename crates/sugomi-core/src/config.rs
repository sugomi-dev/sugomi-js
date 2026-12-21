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

/// The section `name` of the `sugomi.json` at `root`, with the presets it `extends` under it.
pub fn section(root: &Path, name: &str) -> Result<serde_json::Value, Error> {
    let path = root.join(FILE_NAME);
    if !path.exists() {
        return Err(Error::Missing(path));
    }
    let path = dunce::canonicalize(&path).unwrap_or(path);
    let mut sections = read(&path, &mut Vec::new())?;
    sections
        .remove(name)
        .ok_or_else(|| Error::NoSection(name.into()))
}

type Object = serde_json::Map<String, serde_json::Value>;

/// The config at `path` over the presets it extends, which `seen` must not hold already.
fn read(path: &Path, seen: &mut Vec<PathBuf>) -> Result<Object, Error> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| Error::Invalid(format!("{}: {e}", path.display())))?;
    let file: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| match seen.is_empty() {
            true => Error::Invalid(e.to_string()),
            false => Error::Invalid(format!("{}: {e}", path.display())),
        })?;
    let serde_json::Value::Object(mut config) = file else {
        return Err(Error::Invalid("expected an object".into()));
    };
    // Closing the architecture is about the files of this tree, which no preset has seen.
    if !seen.is_empty() {
        config.remove("governance");
    }
    let extends = match config.remove("extends") {
        None => Vec::new(),
        Some(serde_json::Value::String(one)) => vec![one],
        Some(serde_json::Value::Array(many)) => (many.into_iter())
            .map(|entry| match entry {
                serde_json::Value::String(entry) => Ok(entry),
                _ => Err(Error::Invalid("extends takes a path or a package".into())),
            })
            .collect::<Result<_, _>>()?,
        Some(_) => return Err(Error::Invalid("extends takes a path or a package".into())),
    };
    seen.push(path.to_path_buf());
    let dir = path.parent().expect("a file is in a folder");
    let mut merged = Object::new();
    for entry in extends {
        let preset = preset(dir, &entry)?;
        if seen.contains(&preset) {
            return Err(Error::Invalid(format!(
                "extends `{entry}` goes round in a circle"
            )));
        }
        merged = merge_objects(merged, read(&preset, seen)?);
    }
    seen.pop();
    Ok(merge_objects(merged, config))
}

/// The file of a preset: a path from the folder of the config that extends it (`./base.json`),
/// or a package of a `node_modules` above it, its `sugomi.json` or a JSON file of it
/// (`@org/sugomi-preset`, `@org/presets/strict.json`).
fn preset(dir: &Path, entry: &str) -> Result<PathBuf, Error> {
    let not_found = || Error::Invalid(format!("extends `{entry}`: not found"));
    if entry.starts_with('.') || Path::new(entry).has_root() {
        let path = dir.join(entry);
        return (path
            .is_file()
            .then(|| dunce::canonicalize(&path).unwrap_or(path)))
        .ok_or_else(not_found);
    }
    let found = (dir.ancestors())
        .map(|folder| folder.join("node_modules").join(entry))
        .find(|path| path.exists())
        .ok_or_else(not_found)?;
    match found.is_dir() {
        true => Some(found.join(FILE_NAME)).filter(|path| path.is_file()),
        false => Some(found),
    }
    .map(|path| dunce::canonicalize(&path).unwrap_or(path))
    .ok_or_else(not_found)
}

/// `over` merged over `base`, key by key.
fn merge_objects(mut base: Object, over: Object) -> Object {
    for (key, value) in over {
        let merged = match base.remove(&key) {
            Some(old) => merge(old, value),
            None => value,
        };
        base.insert(key, merged);
    }
    base
}

/// `over` merged over `base`: objects key by key, lists of objects with an `id` (rules,
/// decisions) by id, and anything else replaced.
fn merge(base: serde_json::Value, over: serde_json::Value) -> serde_json::Value {
    use serde_json::Value;
    let id = |value: &Value| value.get("id").and_then(Value::as_str).map(str::to_string);
    match (base, over) {
        (Value::Object(base), Value::Object(over)) => Value::Object(merge_objects(base, over)),
        (Value::Array(mut base), Value::Array(over))
            if base.iter().chain(&over).all(|item| id(item).is_some()) =>
        {
            for item in over {
                match base.iter().position(|old| id(old) == id(&item)) {
                    Some(index) => {
                        let old = std::mem::take(&mut base[index]);
                        base[index] = merge(old, item);
                    }
                    None => base.push(item),
                }
            }
            Value::Array(base)
        }
        (_, over) => over,
    }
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

    fn write(root: &Path, path: &str, text: &str) {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn a_config_extends_presets_and_overrides_them() {
        let dir = project(
            r#"{ "extends": ["./presets/base.json", "@org/sugomi-preset"],
                 "layers": { "forbid": [{ "id": "pure", "level": "off" }, { "id": "own" }],
                             "ignore": ["mine/**"] } }"#,
        );
        write(
            dir.path(),
            "presets/base.json",
            r#"{ "extends": "./more/deep.json",
                 "layers": { "forbid": [{ "id": "pure", "from": "domain", "to": "service" }],
                             "ignore": ["base/**"], "order": ["a"] } }"#,
        );
        write(
            dir.path(),
            "presets/more/deep.json",
            r#"{ "decisions": [{ "id": "D", "title": "Deep" }] }"#,
        );
        write(
            dir.path(),
            "node_modules/@org/sugomi-preset/sugomi.json",
            r#"{ "layers": { "forbid": [{ "id": "org", "from": "a", "to": "b" }], "order": ["b"] } }"#,
        );
        assert_eq!(
            section(dir.path(), "layers"),
            Ok(json!({
                "forbid": [
                    { "id": "pure", "from": "domain", "to": "service", "level": "off" },
                    { "id": "org", "from": "a", "to": "b" },
                    { "id": "own" }
                ],
                "ignore": ["mine/**"],
                "order": ["b"]
            }))
        );
        assert_eq!(
            section(dir.path(), "decisions"),
            Ok(json!([{ "id": "D", "title": "Deep" }]))
        );
    }

    #[test]
    fn a_preset_may_be_a_json_file_of_a_package_above() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "node_modules/presets/strict.json",
            r#"{ "dead": { "a": 1 } }"#,
        );
        write(
            dir.path(),
            "app/sugomi.json",
            r#"{ "extends": "presets/strict.json" }"#,
        );
        assert_eq!(
            section(&dir.path().join("app"), "dead"),
            Ok(json!({ "a": 1 }))
        );
    }

    #[test]
    fn a_preset_that_is_wrong_is_an_error() {
        let error = |config: &str, files: &[(&str, &str)]| {
            let dir = project(config);
            for (path, text) in files {
                write(dir.path(), path, text);
            }
            section(dir.path(), "dead").unwrap_err().to_string()
        };
        assert_eq!(
            error(r#"{ "extends": "./none.json" }"#, &[]),
            "invalid sugomi.json: extends `./none.json`: not found"
        );
        assert_eq!(
            error(r#"{ "extends": "missing" }"#, &[]),
            "invalid sugomi.json: extends `missing`: not found"
        );
        assert_eq!(
            error(
                r#"{ "extends": "empty" }"#,
                &[("node_modules/empty/package.json", "{}")]
            ),
            "invalid sugomi.json: extends `empty`: not found"
        );
        for wrong in [r#"{ "extends": 1 }"#, r#"{ "extends": [1] }"#] {
            assert_eq!(
                error(wrong, &[]),
                "invalid sugomi.json: extends takes a path or a package"
            );
        }
        assert_eq!(
            error(
                r#"{ "extends": "./a.json" }"#,
                &[("a.json", r#"{ "extends": "./sugomi.json" }"#)]
            ),
            "invalid sugomi.json: extends `./sugomi.json` goes round in a circle"
        );
        let broken = error(r#"{ "extends": "./a.json" }"#, &[("a.json", "{")]);
        assert!(
            broken.starts_with("invalid sugomi.json: ") && broken.contains("a.json: "),
            "{broken}"
        );
        assert_eq!(
            error(r#"{ "extends": "./a.json" }"#, &[("a.json", "[]")]),
            "invalid sugomi.json: expected an object"
        );
    }

    #[test]
    fn a_circle_through_a_parent_folder_is_an_error() {
        let dir = project(r#"{ "extends": "./sub/a.json" }"#);
        write(
            dir.path(),
            "sub/a.json",
            r#"{ "extends": "../sugomi.json" }"#,
        );
        assert_eq!(
            section(dir.path(), "dead").unwrap_err().to_string(),
            "invalid sugomi.json: extends `../sugomi.json` goes round in a circle"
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
