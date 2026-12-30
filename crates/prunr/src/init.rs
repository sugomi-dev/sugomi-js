//! `prunr init`: a first `sugomi.json`, guessed from `package.json` and translated from a Knip
//! config when there is one. From then on the file is edited by hand; nothing is guessed when
//! the check runs.

use std::collections::BTreeSet;
use std::path::Path;

use serde::Deserialize;

use crate::config::{FILE_NAME, SCHEMA_URL};
use crate::project::Project;

/// Test globs `init` proposes when they match a file.
const TEST_GLOBS: &[&str] = &[
    "__tests__/**",
    "__mocks__/**",
    "test/**",
    "tests/**",
    "**/*.test.*",
    "**/*.spec.*",
];

/// Globs of code that nothing in the project imports and is not a test either: `init` proposes
/// them as test entries, with or without a test runner, when they match a file.
const SUPPORT_GLOBS: &[&str] = &[
    "example/**",
    "examples/**",
    "bench/**",
    "benchmark/**",
    "benchmarks/**",
    "**/*.bench.*",
    "test-d/**",
    "type-tests/**",
    "**/*.test-d.*",
];

/// Entries of a TypeScript project, whose `main` usually points to the compiled output.
const TYPESCRIPT_ENTRIES: &[&str] = &["index.ts", "src/index.ts", "src/main.ts"];

#[derive(Default, Deserialize)]
struct Manifest {
    main: Option<String>,
}

/// Knip's config files, in the order it looks for them; then the `knip` key of `package.json`.
const KNIP_CONFIGS: &[&str] = &[
    "knip.json",
    "knip.jsonc",
    ".knip.json",
    ".knip.jsonc",
    "knip.ts",
    "knip.js",
    "knip.config.ts",
    "knip.config.js",
];

/// What a Knip config translates to.
#[derive(Default)]
struct Knip {
    production: BTreeSet<String>,
    test: BTreeSet<String>,
    ignore: Vec<String>,
    /// Its `ignore`: the files whose findings are not reported.
    ignore_files: Vec<String>,
    rules: serde_json::Map<String, serde_json::Value>,
    /// Its plugins turned off or on, or given configuration files and entries.
    plugins: serde_json::Map<String, serde_json::Value>,
    left_out: Vec<String>,
}

/// The kind of finding each Knip issue type is, for its `rules`.
const KNIP_ISSUES: &[(&str, &str)] = &[
    ("files", "unused-file"),
    ("dependencies", "unused-dependency"),
    ("devDependencies", "unused-dependency"),
    ("unlisted", "missing-dependency"),
    ("binaries", "missing-binary"),
    ("unresolved", "unresolved-require"),
    ("exports", "unused-export"),
    ("nsExports", "namespace-export"),
    ("types", "unused-type"),
    ("nsTypes", "namespace-export"),
    ("enumMembers", "unused-enum-member"),
    ("classMembers", "unused-class-member"),
    ("duplicates", "duplicate-export"),
    ("catalog", "unused-catalog-entry"),
    ("optionalPeerDependencies", "optional-peer-import"),
];

/// The Knip config of the project and the file it is in, read without running it.
fn knip_config(root: &Path) -> Result<Option<(String, serde_json::Value)>, String> {
    for name in KNIP_CONFIGS {
        let Ok(text) = std::fs::read_to_string(root.join(name)) else {
            continue;
        };
        let config = match name.ends_with(".json") || name.ends_with(".jsonc") {
            true => {
                let text = sugomi_core::workspaces::without_comments(&text);
                let trailing = regex::Regex::new(r",(\s*[}\]])").expect("the pattern compiles");
                serde_json::from_str(&trailing.replace_all(&text, "$1")).ok()
            }
            false => crate::plugins::static_config(&text, Path::new(name)),
        };
        return match config {
            Some(config) => Ok(Some((name.to_string(), config))),
            None => Err(format!("invalid {name}")),
        };
    }
    let manifest: serde_json::Value = std::fs::read_to_string(root.join("package.json"))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    Ok(manifest
        .get("knip")
        .map(|config| ("package.json".to_string(), config.clone())))
}

/// Whether a Knip entry pattern names test code.
fn is_test(pattern: &str) -> bool {
    let folders = ["test", "tests", "__tests__", "spec", "e2e"];
    pattern.split('/').any(|segment| folders.contains(&segment))
        || [".test.", ".spec.", ".test-d."]
            .iter()
            .any(|infix| pattern.contains(infix))
}

/// The extensions of the files the plugins compile into modules (Vue, Svelte, Astro, MDX and
/// VitePress pages).
const COMPILED: &[&str] = &["vue", "svelte", "astro", "mdx", "md"];

/// Whether an entry pattern can name a file prunr reads: Knip compiles stylesheets and other
/// files to find their imports, and an entry of those matches no source in prunr.
fn reads(pattern: &str) -> bool {
    let name = pattern
        .trim_end_matches('!')
        .rsplit('/')
        .next()
        .unwrap_or_default();
    match name.rsplit_once('.') {
        Some((_, extension)) if extension.chars().all(|c| c.is_ascii_alphanumeric()) => {
            sugomi_core::source::EXTENSIONS.contains(&extension) || COMPILED.contains(&extension)
        }
        _ => true,
    }
}

/// Translates one level of a Knip config: the root, or a workspace at `prefix`. `at` names
/// where its keys are, for what is left out.
fn translate(config: &serde_json::Value, prefix: &str, at: &str, knip: &mut Knip) {
    let empty = serde_json::Map::new();
    for (key, value) in config.as_object().unwrap_or(&empty) {
        match key.as_str() {
            "$schema" => {}
            "entry" => {
                for pattern in crate::plugins::names(value) {
                    if !reads(pattern) {
                        knip.left_out.push(format!("{at}entry {pattern}"));
                        continue;
                    }
                    // A trailing `!` marks a production entry in Knip; a leading one, files that
                    // are not entries.
                    let production = pattern.ends_with('!');
                    let negated = if pattern.starts_with('!') { "!" } else { "" };
                    let pattern = pattern.trim_matches('!').trim_start_matches("./");
                    let pattern = format!("{negated}{prefix}{pattern}");
                    match production || !is_test(&pattern) {
                        true => knip.production.insert(pattern),
                        false => knip.test.insert(pattern),
                    };
                }
            }
            "ignoreDependencies" => knip
                .ignore
                .extend(crate::plugins::names(value).into_iter().map(str::to_string)),
            "ignore" => knip.ignore_files.extend(
                crate::plugins::names(value)
                    .into_iter()
                    .map(|pattern| format!("{prefix}{}", pattern.trim_start_matches("./"))),
            ),
            "rules" if at.is_empty() => {
                for (issue, severity) in value.as_object().unwrap_or(&empty) {
                    let kind = KNIP_ISSUES.iter().find(|(name, _)| name == issue);
                    let severity = severity
                        .as_str()
                        .filter(|s| ["error", "warn", "off"].contains(s));
                    match (kind, severity) {
                        // Two issue types of one kind (`nsExports` and `nsTypes`): the first wins.
                        (Some((_, kind)), Some(severity)) => {
                            knip.rules.entry(*kind).or_insert(severity.into());
                        }
                        _ => knip.left_out.push(format!("rules.{issue}")),
                    }
                }
            }
            "workspaces" if prefix.is_empty() && at.is_empty() => {
                for (dir, workspace) in value.as_object().unwrap_or(&empty) {
                    let prefix = match dir.as_str() {
                        "." => String::new(),
                        dir => format!("{}/", dir.trim_end_matches('/')),
                    };
                    translate(workspace, &prefix, &format!("workspaces.{dir}."), knip);
                }
            }
            key if at.is_empty() && crate::plugins::PLUGINS.iter().any(|p| p.name() == key) => {
                let plugin = plugin(key, value, knip);
                knip.plugins.insert(key.to_string(), plugin);
            }
            _ => knip.left_out.push(format!("{at}{key}")),
        }
    }
}

/// A Knip plugin's setting: `true`, `false`, or its `config` and `entry`, paths or arrays of
/// them. Any other option, or a value of another type, is left out.
fn plugin(name: &str, value: &serde_json::Value, knip: &mut Knip) -> serde_json::Value {
    let empty = serde_json::Map::new();
    if value.is_boolean() {
        return value.clone();
    }
    let mut options = serde_json::Map::new();
    for (option, paths) in value.as_object().unwrap_or(&empty) {
        let paths = crate::plugins::names(paths);
        match option.as_str() {
            "config" | "entry" if !paths.is_empty() => {
                let paths: Vec<&str> = paths.iter().map(|p| p.trim_start_matches("./")).collect();
                options.insert(option.clone(), serde_json::json!(paths));
            }
            _ => knip.left_out.push(format!("{name}.{option}")),
        }
    }
    serde_json::Value::Object(options)
}

/// Knip's `ignoreDependencies` as package names. Like Knip, a string with a special character is
/// a regular expression: it becomes the packages of the project it matches now, and is left out
/// when there are none.
fn ignored_packages(
    project: &Project,
    ignored: Vec<String>,
    left_out: &mut Vec<String>,
) -> Vec<String> {
    let packages: BTreeSet<&String> = project
        .workspaces
        .iter()
        .flat_map(|workspace| &workspace.declared_packages)
        .chain(project.files.values().flat_map(|file| &file.packages))
        .collect();
    let mut names = Vec::new();
    for name in ignored {
        if !name.contains(['*', '+', '\\', '(', '|', '{', '^', '$']) {
            names.push(name);
            continue;
        }
        let pattern = regex::Regex::new(&name).ok();
        let matched: Vec<String> = packages
            .iter()
            .filter(|package| pattern.as_ref().is_some_and(|p| p.is_match(package)))
            .map(|package| package.to_string())
            .collect();
        if matched.is_empty() {
            left_out.push(format!("ignoreDependencies {name}"));
        }
        names.extend(matched);
    }
    let mut seen = BTreeSet::new();
    names.retain(|name| seen.insert(name.clone()));
    names
}

/// What `init` wrote.
#[derive(Debug, PartialEq, Eq)]
pub struct Created {
    pub contents: String,
    /// The Knip config it was translated from.
    pub from: Option<String>,
    /// What of that config has no equivalent in prunr.
    pub left_out: Vec<String>,
}

/// Writes `sugomi.json` at `root` and returns what it wrote.
pub fn init(root: &Path) -> Result<Created, String> {
    if root.join(FILE_NAME).exists() {
        return Err(format!("{FILE_NAME} already exists"));
    }
    let manifest = match std::fs::read_to_string(root.join("package.json")) {
        Ok(text) => {
            serde_json::from_str(&text).map_err(|e| format!("invalid package.json: {e}"))?
        }
        Err(_) => Manifest::default(),
    };
    let knip_config = knip_config(root)?;
    let mut knip = Knip::default();
    if let Some((_, config)) = &knip_config {
        translate(config, "", "", &mut knip);
    }
    let project = Project::load(root).map_err(|e| e.to_string())?;
    let is_file = |path: &String| project.entries(std::slice::from_ref(path)).is_ok();

    let mut candidates = vec![manifest.main.unwrap_or_else(|| "index.js".into())];
    candidates.extend(project.root_entries.iter().cloned());
    candidates.extend(TYPESCRIPT_ENTRIES.iter().map(|entry| entry.to_string()));
    // The files the scripts run, Next.js routes and the NestJS main are entries already.
    let covered = |path: &String| {
        let id = path.trim_start_matches("./");
        project.production_files.iter().any(|file| file == id)
    };
    let mut production: BTreeSet<String> = candidates
        .into_iter()
        .filter(|path| is_file(path) && !covered(path))
        .collect();
    production.extend(knip.production);
    if production.is_empty() && project.production_files.is_empty() {
        return Err(format!(
            "no entry found: create {FILE_NAME} with dead.entries.production by hand"
        ));
    }
    // Jest and Vitest find their own test files.
    let runner = !project.test_files.is_empty();
    let mut test: Vec<String> = TEST_GLOBS
        .iter()
        .map(|glob| glob.to_string())
        .filter(|glob| !runner && is_file(glob))
        .collect();
    test.extend(
        SUPPORT_GLOBS
            .iter()
            .map(|glob| glob.to_string())
            .filter(is_file),
    );
    test.extend(knip.test);
    let ignore = ignored_packages(&project, knip.ignore, &mut knip.left_out);

    let mut entries = serde_json::json!({ "production": production });
    if !test.is_empty() {
        entries["test"] = serde_json::json!(test);
    }
    let mut config = serde_json::json!({ "entries": entries });
    if !ignore.is_empty() {
        config["dependencies"] = serde_json::json!({ "ignore": ignore });
    }
    if !knip.ignore_files.is_empty() {
        config["ignore"] = serde_json::json!(knip.ignore_files);
    }
    if !knip.plugins.is_empty() {
        config["plugins"] = serde_json::Value::Object(knip.plugins);
    }
    if !knip.rules.is_empty() {
        config["rules"] = serde_json::Value::Object(knip.rules);
    }
    let file = serde_json::json!({ "$schema": SCHEMA_URL, "dead": config });
    let contents = serde_json::to_string_pretty(&file).expect("the config serializes") + "\n";
    std::fs::write(root.join(FILE_NAME), &contents).map_err(|e| e.to_string())?;
    Ok(Created {
        contents,
        from: knip_config.map(|(from, _)| from),
        left_out: knip.left_out,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (path, content) in files {
            let path = dir.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, content).unwrap();
        }
        dir
    }

    /// The `sugomi.json` written, which holds only its `$schema` and the `dead` section: the
    /// section, with the `$schema` beside its keys.
    fn written(dir: &tempfile::TempDir) -> serde_json::Value {
        let text = std::fs::read_to_string(dir.path().join("sugomi.json")).unwrap();
        let file: serde_json::Value = serde_json::from_str(&text).unwrap();
        let keys: Vec<&String> = file.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["$schema", "dead"], "{text}");
        let mut section = file["dead"].clone();
        section
            .as_object_mut()
            .unwrap()
            .insert("$schema".into(), file["$schema"].clone());
        section
    }

    #[test]
    fn the_files_the_scripts_run_are_left_to_the_check() {
        let dir = project(&[
            (
                "package.json",
                r#"{
                    "main": "src/index.js",
                    "scripts": {
                        "start": "NODE_ENV=prod node --env-file-if-exists=.env --max-old-space-size=8192 src/index.js",
                        "worker": "node --watch workers/index.js",
                        "cli": "node scripts/cli.js",
                        "gone": "node scripts/gone.js",
                        "lint": "biome check ."
                    }
                }"#,
            ),
            ("src/index.js", ""),
            ("workers/index.js", ""),
            ("scripts/cli.js", ""),
            ("__tests__/index.test.js", ""),
            ("lib/util.spec.js", ""),
        ]);
        let created = init(dir.path()).unwrap();
        assert_eq!(created.from, None);
        assert_eq!(
            created.contents,
            std::fs::read_to_string(dir.path().join("sugomi.json")).unwrap()
        );
        assert_eq!(
            written(&dir),
            serde_json::json!({
                "$schema": "https://unpkg.com/sugomi/schema.json",
                "entries": {
                    "production": [],
                    "test": ["__tests__/**", "**/*.test.*", "**/*.spec.*"]
                }
            })
        );
    }

    #[test]
    fn the_entry_exports_names_is_found_in_the_source_a_build_compiles() {
        let dir = project(&[
            (
                "package.json",
                r#"{ "private": true, "exports": { "types": "./dist/source/index.d.ts", "default": "./dist/source/index.js" } }"#,
            ),
            ("source/index.ts", ""),
        ]);
        init(dir.path()).unwrap();
        assert_eq!(
            written(&dir)["entries"]["production"],
            serde_json::json!(["source/index.ts"])
        );
    }

    #[test]
    fn a_typescript_project_gets_its_sources_and_tests() {
        let dir = project(&[
            (
                "package.json",
                r#"{
                    "private": true,
                    "main": "dist/index.js",
                    "scripts": {
                        "dev": "tsx watch src/server.ts",
                        "seed": "ts-node --transpile-only scripts/seed.ts"
                    }
                }"#,
            ),
            ("src/index.ts", ""),
            ("src/server.ts", ""),
            ("scripts/seed.ts", ""),
            ("src/a.test.ts", ""),
            ("src/b.spec.tsx", ""),
        ]);
        init(dir.path()).unwrap();
        assert_eq!(
            written(&dir)["entries"],
            serde_json::json!({
                "production": ["src/index.ts"],
                "test": ["**/*.test.*", "**/*.spec.*"]
            })
        );
    }

    #[test]
    fn with_a_test_runner_no_test_entries_are_proposed() {
        let dir = project(&[
            (
                "package.json",
                r#"{ "private": true, "devDependencies": { "jest": "29" } }"#,
            ),
            ("index.js", ""),
            ("index.test.js", ""),
        ]);
        init(dir.path()).unwrap();
        assert_eq!(
            written(&dir)["entries"],
            serde_json::json!({ "production": ["index.js"] })
        );
    }

    #[test]
    fn examples_benchmarks_and_type_tests_are_proposed_even_with_a_runner() {
        let dir = project(&[
            (
                "package.json",
                r#"{ "private": true, "devDependencies": { "vitest": "3" } }"#,
            ),
            ("index.js", ""),
            ("examples/a/main.js", ""),
            ("benchmarks/run.js", ""),
            ("src/types.test-d.ts", ""),
        ]);
        init(dir.path()).unwrap();
        assert_eq!(
            written(&dir)["entries"],
            serde_json::json!({
                "production": ["index.js"],
                "test": ["examples/**", "benchmarks/**", "**/*.test-d.*"]
            })
        );
    }

    #[test]
    fn a_pattern_in_ignore_dependencies_becomes_the_packages_it_matches() {
        let dir = project(&[
            (
                "package.json",
                r#"{ "private": true, "dependencies": { "@x/a": "1", "@x/b": "1", "y": "1" } }"#,
            ),
            (
                "knip.json",
                r#"{ "ignoreDependencies": ["z.js", "@x/b", "^@x/", "^used$", "^gone$", "("] }"#,
            ),
            ("index.js", "require('used');"),
        ]);
        let created = init(dir.path()).unwrap();
        assert_eq!(
            written(&dir)["dependencies"]["ignore"],
            serde_json::json!(["z.js", "@x/b", "@x/a", "used"])
        );
        assert_eq!(
            created.left_out,
            ["ignoreDependencies ^gone$", "ignoreDependencies ("]
        );
    }

    #[test]
    fn a_framework_project_needs_no_entries_of_its_own() {
        let dir = project(&[
            (
                "package.json",
                r#"{ "dependencies": { "@nestjs/core": "11" } }"#,
            ),
            ("src/main.ts", ""),
        ]);
        init(dir.path()).unwrap();
        assert_eq!(
            written(&dir)["entries"],
            serde_json::json!({ "production": [] })
        );
    }

    #[test]
    fn without_main_index_js_is_the_entry() {
        let dir = project(&[("package.json", r#"{ "private": true }"#), ("index.js", "")]);
        init(dir.path()).unwrap();
        assert_eq!(
            written(&dir),
            serde_json::json!({
                "$schema": "https://unpkg.com/sugomi/schema.json",
                "entries": { "production": ["index.js"] }
            })
        );
    }

    #[test]
    fn without_package_json_index_js_is_the_entry() {
        let dir = project(&[("index.js", "")]);
        init(dir.path()).unwrap();
        assert_eq!(
            written(&dir)["entries"]["production"],
            serde_json::json!(["index.js"])
        );
    }

    #[test]
    fn a_knip_config_gives_its_entries_and_ignored_dependencies() {
        let dir = project(&[
            ("package.json", r#"{ "main": "index.js" }"#),
            ("index.js", ""),
            (
                "knip.jsonc",
                r#"{
                    // Knip's config, with comments and trailing commas
                    "$schema": "https://unpkg.com/knip@5/schema.json",
                    "entry": ["src/server.ts!", "./scripts/*.ts", "test/**/*.test.ts", "!src/gen/**", "docs/{styles,print}.scss", "pages/**/*.vue", "*.{js,cjs}"],
                    "ignoreDependencies": ["left-pad", 1],
                    "ignore": ["dist/**"],
                    "rules": { "types": "off", "dependencies": "warn", "nsTypes": "warn", "files": 1, "optionalPeerDependencies": "off" },
                    "jest": { "config": "config/jest.config.js", "entry": ["test/**/*.it.js"], "project": ["src/**"] },
                    "vitest": false,
                    "mocha": true,
                    "webpack": { "config": 1 },
                    "unknown-plugin": false,
                }"#,
            ),
        ]);
        let created = init(dir.path()).unwrap();
        assert_eq!(
            written(&dir),
            serde_json::json!({
                "$schema": "https://unpkg.com/sugomi/schema.json",
                "entries": {
                    "production": ["!src/gen/**", "*.{js,cjs}", "pages/**/*.vue", "scripts/*.ts", "src/server.ts"],
                    "test": ["test/**/*.test.ts"]
                },
                "dependencies": { "ignore": ["left-pad"] },
                "ignore": ["dist/**"],
                "plugins": {
                    "jest": { "config": ["config/jest.config.js"], "entry": ["test/**/*.it.js"] },
                    "mocha": true,
                    "vitest": false,
                    "webpack": {}
                },
                "rules": {
                    "namespace-export": "warn",
                    "optional-peer-import": "off",
                    "unused-dependency": "warn",
                    "unused-type": "off"
                }
            })
        );
        assert_eq!(created.from.as_deref(), Some("knip.jsonc"));
        assert_eq!(
            created.left_out,
            [
                "entry docs/{styles,print}.scss",
                "rules.files",
                "jest.project",
                "webpack.config",
                "unknown-plugin"
            ]
            .map(String::from)
        );
    }

    #[test]
    fn the_knip_key_of_package_json_and_its_workspaces_are_read() {
        let dir = project(&[
            (
                "package.json",
                r#"{ "knip": { "workspaces": { ".": { "entry": "main.js" }, "packages/a": { "entry": ["cli.js"], "project": ["**"], "ignore": "gen/**", "rules": {} }, "packages/b": 1 } } }"#,
            ),
            ("main.js", ""),
        ]);
        let created = init(dir.path()).unwrap();
        assert_eq!(
            written(&dir)["entries"],
            serde_json::json!({ "production": ["main.js", "packages/a/cli.js"] })
        );
        assert_eq!(
            written(&dir)["ignore"],
            serde_json::json!(["packages/a/gen/**"])
        );
        assert_eq!(created.from.as_deref(), Some("package.json"));
        assert_eq!(
            created.left_out,
            [
                "workspaces.packages/a.project",
                "workspaces.packages/a.rules"
            ]
            .map(String::from)
        );
    }

    #[test]
    fn a_knip_config_in_typescript_is_read_without_running_it() {
        let dir = project(&[("knip.ts", "export default { entry: ['src/app.ts'] };")]);
        let created = init(dir.path()).unwrap();
        assert_eq!(
            written(&dir)["entries"],
            serde_json::json!({ "production": ["src/app.ts"] })
        );
        assert_eq!(created.from.as_deref(), Some("knip.ts"));
        let dir = project(&[("knip.json", "{ nope")]);
        assert_eq!(init(dir.path()), Err("invalid knip.json".into()));
    }

    #[test]
    fn it_does_not_overwrite_an_existing_config() {
        let dir = project(&[("index.js", ""), ("sugomi.json", "{}")]);
        assert_eq!(init(dir.path()), Err("sugomi.json already exists".into()));
        assert_eq!(
            std::fs::read_to_string(dir.path().join("sugomi.json")).unwrap(),
            "{}"
        );
    }

    #[test]
    fn without_any_entry_it_asks_for_one() {
        let dir = project(&[("package.json", r#"{ "main": "dist/gone.js" }"#)]);
        assert_eq!(
            init(dir.path()),
            Err("no entry found: create sugomi.json with dead.entries.production by hand".into())
        );
        assert!(!dir.path().join("sugomi.json").exists());
    }

    #[test]
    fn an_invalid_package_json_is_an_error() {
        let dir = project(&[("package.json", "{ nope")]);
        let error = init(dir.path()).unwrap_err();
        assert!(error.starts_with("invalid package.json: "), "{error}");
    }

    #[test]
    fn an_invalid_package_json_of_a_workspace_is_an_error() {
        let dir = project(&[
            ("package.json", r#"{ "workspaces": ["packages/*"] }"#),
            ("packages/a/package.json", "{ nope"),
        ]);
        let error = init(dir.path()).unwrap_err();
        assert!(error.starts_with("invalid package.json: "), "{error}");
    }

    #[test]
    fn a_file_that_does_not_parse_does_not_stop_it() {
        let dir = project(&[
            ("index.js", "const = ;"),
            ("fixtures/broken.js", "const = ;"),
        ]);
        init(dir.path()).unwrap();
        assert_eq!(
            written(&dir)["entries"]["production"],
            serde_json::json!(["index.js"])
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_directory_it_cannot_write_to_is_an_error() {
        use std::os::unix::fs::PermissionsExt;
        let dir = project(&[("index.js", "")]);
        let readonly = std::fs::Permissions::from_mode(0o555);
        std::fs::set_permissions(dir.path(), readonly).unwrap();
        let result = init(dir.path());
        std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(result.unwrap_err().contains("ermission denied"));
    }
}
