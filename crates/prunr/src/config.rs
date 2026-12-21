//! `sugomi.json`: the project's configuration file, whose `dead` section configures
//! `sugomi dead`.
//!
//! An option only exists here once a feature needs it.

use std::path::{Path, PathBuf};

use schemars::JsonSchema;
use serde::Deserialize;

pub const FILE_NAME: &str = "sugomi.json";

/// Where the JSON Schema of `sugomi.json` is published.
pub const SCHEMA_URL: &str = "https://unpkg.com/sugomi/schema.json";

/// The configuration of sugomi: a section for each command that has one.
#[derive(Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(title = "sugomi.json")]
struct File {
    /// The JSON Schema of this file, for editors.
    #[serde(rename = "$schema", default)]
    _schema: Option<String>,
    dead: Config,
}

/// The configuration of `sugomi dead`, the dead code detector.
#[derive(Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub entries: Entries,
    #[serde(default)]
    pub dependencies: Dependencies,
    #[serde(default)]
    pub exports: Exports,
    /// Plugins turned off (`false`) or on (`true`) by name, whatever `package.json` declares:
    /// each one is turned on by the package it is named after. Options in place of `true` turn
    /// it on too, and name its configuration files and entries.
    #[serde(default)]
    pub plugins: Plugins,
    /// Files whose findings are never reported, as paths or globs (generated code, vendored
    /// files). They are still part of the graph: what they use stays used.
    #[serde(default)]
    pub ignore: Vec<String>,
    /// Test code that is not an entry, as paths or globs: helpers, mocks and fakes kept next to
    /// production code. What tests use is not reported, unlike production code only tests use;
    /// what no test uses either still is.
    #[serde(default, rename = "testSupport")]
    pub test_support: Vec<String>,
    /// The severity of each kind of finding (`unused-export`, `circular-import`...): `error`
    /// fails the check, `warn` is reported without failing it, and `off` is not reported.
    #[serde(default)]
    pub rules: Rules,
    /// The options of a package of the monorepo, by its folder (`packages/api`): its paths and
    /// globs are relative to it, and its ignored dependencies are ignored only in it.
    #[serde(default)]
    pub workspaces: std::collections::BTreeMap<String, Workspace>,
    /// The baseline file, relative to the root: findings the project already had. They do not
    /// fail the check, and `prunr baseline` rewrites the file.
    pub baseline: Option<String>,
}

/// Paths or globs, relative to the project root. In a glob, `*` does not cross `/` and `**` does.
#[derive(Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Entries {
    /// Where the program starts. Everything they reach, directly or not, is alive.
    pub production: Vec<String>,
    /// Test code. It is never reported, and what only it reaches is dead in production. Jest and
    /// Vitest find their own test files; list here what they do not (helpers, mocks).
    #[serde(default)]
    pub test: Vec<String>,
}

/// The options of one package of the monorepo.
#[derive(Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Workspace {
    #[serde(default)]
    pub entries: WorkspaceEntries,
    /// Its files whose findings are never reported.
    #[serde(default)]
    pub ignore: Vec<String>,
    /// Its test code that is not an entry: what tests use is not reported.
    #[serde(default, rename = "testSupport")]
    pub test_support: Vec<String>,
    #[serde(default)]
    pub dependencies: Dependencies,
}

/// The entries of a package of the monorepo, relative to its folder.
#[derive(Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WorkspaceEntries {
    /// Where its program starts.
    #[serde(default)]
    pub production: Vec<String>,
    /// Its test code.
    #[serde(default)]
    pub test: Vec<String>,
}

/// What `sugomi.json` says about each plugin, by name.
pub type Plugins = std::collections::BTreeMap<String, Plugin>;

/// A plugin turned off or on, or on with options.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Plugin {
    Toggle(bool),
    Options(PluginOptions),
}

/// Where a plugin finds what the tool loads, when it is not where the tool looks by default.
#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PluginOptions {
    /// The tool's configuration files, relative to the package, read in place of the ones the
    /// plugin looks for by name (`jest.config.*`).
    #[serde(default)]
    pub config: Vec<String>,
    /// Globs of the files the tool runs, relative to the package: test code, or production
    /// entries with a trailing `!` (`src/worker.ts!`).
    #[serde(default)]
    pub entry: Vec<String>,
}

impl Plugin {
    pub fn enabled(&self) -> bool {
        !matches!(self, Self::Toggle(false))
    }

    pub fn options(&self) -> Option<&PluginOptions> {
        match self {
            Self::Options(options) => Some(options),
            Self::Toggle(_) => None,
        }
    }
}

/// The severity of each kind of finding the configuration sets; the others keep their own.
pub type Rules = std::collections::BTreeMap<String, Severity>;

/// How a kind of finding is reported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    /// Reported, and fails the check.
    Error,
    /// Reported, without failing the check.
    Warn,
    /// Not reported.
    Off,
}

/// How the dependency checks treat packages.
#[derive(Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Dependencies {
    /// Packages to leave out of the dependency checks: those loaded in ways neither the graph nor
    /// the `scripts` of `package.json` show (a plugin named in another tool's config file).
    #[serde(default)]
    pub ignore: Vec<String>,
}

/// How the export checks treat exports.
#[derive(Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Exports {
    /// Report an export that only its own file uses (`export const a = 1; f(a)`): the value is
    /// used, but the `export` is not. Off by default. `prunr fix` leaves these alone.
    #[serde(default)]
    pub report_used_in_file: bool,
}

/// The JSON Schema of `sugomi.json`.
pub fn json_schema() -> String {
    let schema = schemars::schema_for!(File);
    serde_json::to_string_pretty(&schema).expect("the schema serializes") + "\n"
}

#[derive(Debug, PartialEq, Eq)]
pub enum ConfigError {
    Missing(PathBuf),
    Invalid(String),
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing(path) => {
                write!(
                    f,
                    "{} not found (`sugomi dead init` creates one)",
                    path.display()
                )
            }
            Self::Invalid(reason) => write!(f, "invalid {FILE_NAME}: {reason}"),
        }
    }
}

impl Config {
    /// The patterns of the root and of each workspace, those of a workspace under its folder.
    fn patterns(&self, root: &[String], of: impl Fn(&Workspace) -> &Vec<String>) -> Vec<String> {
        let mut patterns = root.to_vec();
        for (dir, workspace) in &self.workspaces {
            let dir = dir.trim_end_matches('/');
            patterns.extend(
                of(workspace)
                    .iter()
                    .map(|p| format!("{dir}/{}", p.trim_start_matches("./"))),
            );
        }
        patterns
    }

    /// The production entries, the workspaces' included.
    pub fn production_entries(&self) -> Vec<String> {
        self.patterns(&self.entries.production, |w| &w.entries.production)
    }

    /// The test entries, the workspaces' included.
    pub fn test_entries(&self) -> Vec<String> {
        self.patterns(&self.entries.test, |w| &w.entries.test)
    }

    /// The files whose findings are not reported, the workspaces' included.
    pub fn ignored_files(&self) -> Vec<String> {
        self.patterns(&self.ignore, |w| &w.ignore)
    }

    /// The test support files, the workspaces' included.
    pub fn test_support_files(&self) -> Vec<String> {
        self.patterns(&self.test_support, |w| &w.test_support)
    }

    /// Reads and validates the `dead` section of `sugomi.json` at `root`.
    pub fn load(root: &Path) -> Result<Self, ConfigError> {
        let path = root.join(FILE_NAME);
        if !path.exists() {
            return Err(ConfigError::Missing(path));
        }
        let text =
            std::fs::read_to_string(&path).map_err(|e| ConfigError::Invalid(e.to_string()))?;
        let file: File =
            serde_json::from_str(&text).map_err(|e| ConfigError::Invalid(e.to_string()))?;
        let config = file.dead;
        let known: Vec<&str> = crate::plugins::PLUGINS.iter().map(|p| p.name()).collect();
        if let Some(name) = config
            .plugins
            .keys()
            .find(|name| !known.contains(&name.as_str()))
        {
            return Err(ConfigError::Invalid(format!("unknown plugin `{name}`")));
        }
        if let Some(kind) = config
            .rules
            .keys()
            .find(|kind| !crate::checks::is_kind(kind))
        {
            return Err(ConfigError::Invalid(format!(
                "unknown kind of finding `{kind}`"
            )));
        }
        Ok(config)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A project whose `sugomi.json` has `dead` as its dead code section.
    fn project(dead: &str) -> tempfile::TempDir {
        file(&format!(r#"{{ "dead": {dead} }}"#))
    }

    /// A project whose `sugomi.json` is `text`.
    fn file(text: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("sugomi.json"), text).unwrap();
        dir
    }

    #[test]
    fn reads_the_production_and_test_entries() {
        let dir =
            project(r#"{ "entries": { "production": ["index.js"], "test": ["**/*.test.js"] } }"#);
        let config = Config::load(dir.path()).unwrap();
        assert_eq!(config.entries.production, ["index.js"]);
        assert_eq!(config.entries.test, ["**/*.test.js"]);
    }

    #[test]
    fn dependencies_to_ignore_are_optional() {
        let dir = project(r#"{ "entries": { "production": [] } }"#);
        assert!(
            Config::load(dir.path())
                .unwrap()
                .dependencies
                .ignore
                .is_empty()
        );
        let dir = project(
            r#"{ "entries": { "production": [] }, "dependencies": { "ignore": ["jest"] } }"#,
        );
        assert_eq!(
            Config::load(dir.path()).unwrap().dependencies.ignore,
            ["jest"]
        );
    }

    #[test]
    fn an_unknown_key_in_dependencies_is_an_error() {
        let dir =
            project(r#"{ "entries": { "production": [] }, "dependencies": { "ignored": [] } }"#);
        let error = Config::load(dir.path()).unwrap_err();
        assert!(
            error.to_string().contains("unknown field `ignored`"),
            "{error}"
        );
    }

    #[test]
    fn plugins_are_turned_off_or_on_by_name() {
        let dir = project(
            r#"{ "entries": { "production": [] }, "plugins": { "jest": false, "@playwright/test": true } }"#,
        );
        let plugins = Config::load(dir.path()).unwrap().plugins;
        assert!(!plugins["jest"].enabled());
        assert!(plugins["@playwright/test"].enabled());
        assert_eq!(plugins["jest"].options(), None);
        let dir = project(r#"{ "entries": { "production": [] }, "plugins": { "jets": false } }"#);
        assert_eq!(
            Config::load(dir.path()).unwrap_err().to_string(),
            "invalid sugomi.json: unknown plugin `jets`"
        );
    }

    #[test]
    fn plugin_options_turn_it_on_and_name_its_config_files_and_entries() {
        let dir = project(
            r#"{ "entries": { "production": [] }, "plugins": { "jest": { "config": ["config/jest.json"], "entry": ["test/**/*.it.js"] }, "vitest": {} } }"#,
        );
        let plugins = Config::load(dir.path()).unwrap().plugins;
        assert!(plugins["jest"].enabled() && plugins["vitest"].enabled());
        let options = plugins["jest"].options().unwrap();
        assert_eq!(options.config, ["config/jest.json"]);
        assert_eq!(options.entry, ["test/**/*.it.js"]);
        assert_eq!(
            plugins["vitest"].options().unwrap(),
            &PluginOptions::default()
        );
        let dir = project(
            r#"{ "entries": { "production": [] }, "plugins": { "jest": { "configs": [] } } }"#,
        );
        assert!(Config::load(dir.path()).is_err());
    }

    #[test]
    fn rules_set_the_severity_of_a_kind_of_finding() {
        let dir = project(
            r#"{ "entries": { "production": [] }, "rules": { "unused-file": "off", "circular-import": "warn", "unparsed-file": "error" } }"#,
        );
        let rules = Config::load(dir.path()).unwrap().rules;
        assert_eq!(rules["unused-file"], Severity::Off);
        assert_eq!(rules["circular-import"], Severity::Warn);
        assert_eq!(rules["unparsed-file"], Severity::Error);
        let dir =
            project(r#"{ "entries": { "production": [] }, "rules": { "unused-files": "off" } }"#);
        assert_eq!(
            Config::load(dir.path()).unwrap_err().to_string(),
            "invalid sugomi.json: unknown kind of finding `unused-files`"
        );
        let dir = project(
            r#"{ "entries": { "production": [] }, "rules": { "unused-file": "warning" } }"#,
        );
        let error = Config::load(dir.path()).unwrap_err().to_string();
        assert!(error.contains("unknown variant `warning`"), "{error}");
    }

    #[test]
    fn exports_used_in_their_file_are_not_reported_unless_asked() {
        let dir = project(r#"{ "entries": { "production": [] } }"#);
        assert!(
            !Config::load(dir.path())
                .unwrap()
                .exports
                .report_used_in_file
        );
        let dir = project(
            r#"{ "entries": { "production": [] }, "exports": { "reportUsedInFile": true } }"#,
        );
        assert!(
            Config::load(dir.path())
                .unwrap()
                .exports
                .report_used_in_file
        );
    }

    #[test]
    fn the_paths_of_a_workspace_are_under_its_folder() {
        let dir = project(
            r#"{ "entries": { "production": ["main.js"], "test": ["t/**"] }, "ignore": ["gen/**"], "testSupport": ["**/mocks/**"],
                 "workspaces": { "packages/a/": { "entries": { "production": ["./cli.js"], "test": ["test/**"] }, "ignore": ["x.js"], "testSupport": ["src/**/*.fake.js"] }, "packages/b": {} } }"#,
        );
        let config = Config::load(dir.path()).unwrap();
        assert_eq!(
            config.production_entries(),
            ["main.js", "packages/a/cli.js"]
        );
        assert_eq!(config.test_entries(), ["t/**", "packages/a/test/**"]);
        assert_eq!(config.ignored_files(), ["gen/**", "packages/a/x.js"]);
        assert_eq!(
            config.test_support_files(),
            ["**/mocks/**", "packages/a/src/**/*.fake.js"]
        );
        assert!(
            config.workspaces["packages/b"]
                .dependencies
                .ignore
                .is_empty()
        );
    }

    #[test]
    fn files_to_ignore_are_optional_globs() {
        let dir = project(r#"{ "entries": { "production": [] } }"#);
        assert!(Config::load(dir.path()).unwrap().ignore.is_empty());
        let dir = project(r#"{ "entries": { "production": [] }, "ignore": ["src/gen/**"] }"#);
        assert_eq!(Config::load(dir.path()).unwrap().ignore, ["src/gen/**"]);
    }

    #[test]
    fn the_schema_key_is_accepted() {
        let dir = file(
            r#"{ "$schema": "https://unpkg.com/sugomi/schema.json", "dead": { "entries": { "production": [] } } }"#,
        );
        assert!(Config::load(dir.path()).is_ok());
    }

    #[test]
    fn the_dead_code_config_is_under_dead() {
        let dir = file(r#"{ "entries": { "production": [] } }"#);
        let error = Config::load(dir.path()).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("unknown field `entries`, expected `$schema` or `dead`"),
            "{error}"
        );
        let dir = file("{}");
        let error = Config::load(dir.path()).unwrap_err();
        assert!(
            error.to_string().contains("missing field `dead`"),
            "{error}"
        );
    }

    #[test]
    fn the_published_schema_matches_the_config() {
        let published = include_str!("../schema.json");
        assert_eq!(
            json_schema(),
            published,
            "run `cargo run -- schema > schema.json`"
        );
    }

    #[test]
    fn the_schema_rejects_unknown_keys() {
        let schema: serde_json::Value = serde_json::from_str(&json_schema()).unwrap();
        assert_eq!(schema["additionalProperties"], false);
        assert_eq!(schema["required"], serde_json::json!(["dead"]));
    }

    #[test]
    fn test_entries_are_optional() {
        let dir = project(r#"{ "entries": { "production": ["index.js"] } }"#);
        let config = Config::load(dir.path()).unwrap();
        assert!(config.entries.test.is_empty());
    }

    #[test]
    fn an_unknown_key_in_entries_is_an_error() {
        let dir = project(r#"{ "entries": { "production": [], "tests": [] } }"#);
        let error = Config::load(dir.path()).unwrap_err();
        assert!(
            error.to_string().contains("unknown field `tests`"),
            "{error}"
        );
    }

    #[test]
    fn a_missing_file_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let error = Config::load(dir.path()).unwrap_err();
        assert_eq!(error, ConfigError::Missing(dir.path().join("sugomi.json")));
        assert_eq!(
            error.to_string(),
            format!(
                "{} not found (`sugomi dead init` creates one)",
                dir.path().join(FILE_NAME).display()
            )
        );
    }

    #[test]
    fn malformed_json_is_an_error() {
        let dir = project("{ nope");
        let error = Config::load(dir.path()).unwrap_err();
        assert!(matches!(error, ConfigError::Invalid(_)), "{error:?}");
        assert!(
            error.to_string().starts_with("invalid sugomi.json: "),
            "{error}"
        );
    }

    #[test]
    fn an_unknown_key_is_an_error() {
        let dir = project(r#"{ "entries": { "production": [] }, "entrys": [] }"#);
        let error = Config::load(dir.path()).unwrap_err();
        assert!(
            error.to_string().contains("unknown field `entrys`"),
            "{error}"
        );
    }

    #[test]
    fn entries_are_required() {
        let dir = project("{}");
        let error = Config::load(dir.path()).unwrap_err();
        assert!(
            error.to_string().contains("missing field `entries`"),
            "{error}"
        );
    }

    #[test]
    fn an_unreadable_file_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join(FILE_NAME)).unwrap();
        let error = Config::load(dir.path()).unwrap_err();
        assert!(
            error.to_string().starts_with("invalid sugomi.json: "),
            "{error}"
        );
    }
}
