//! Nx: the executors of each project's targets (`project.json`, anywhere in the repository, and
//! the `targetDefaults` of `nx.json`) name the packages that run them (`@nx/vite:build` is
//! `@nx/vite`), like Angular's builders, and so do the `plugins` of `nx.json`. The `main` of a
//! target is a production entry, and the commands of `nx:run-commands` are read like scripts.

use std::path::Path;

use serde_json::Value;

use super::{Context, Contribution, Plugin, source_file};

pub struct Nx;

impl Plugin for Nx {
    fn name(&self) -> &'static str {
        "nx"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let workspace = read(&context.root.join("nx.json"));
        let projects = projects(context.root);
        if workspace.is_none() && projects.is_empty() {
            return;
        }
        contribution.packages.insert(self.name().into());
        let workspace = workspace.unwrap_or_default();
        if let Value::Array(plugins) = &workspace["plugins"] {
            for plugin in plugins {
                let name = plugin.as_str().or_else(|| plugin["plugin"].as_str());
                package(name, contribution);
            }
        }
        if let Value::Object(defaults) = &workspace["targetDefaults"] {
            for (name, target) in defaults {
                // A default can be keyed by its executor (`"@nx/jest:jest": { ... }`).
                package(name.contains(':').then_some(name.as_str()), contribution);
                package(target["executor"].as_str(), contribution);
            }
        }
        for (folder, project) in &projects {
            let Value::Object(targets) = &project["targets"] else {
                continue;
            };
            for target in targets.values() {
                let executor = target["executor"].as_str();
                package(executor, contribution);
                let options = &target["options"];
                if let Some(main) = options["main"].as_str() {
                    let main = main.replace("{projectRoot}", folder);
                    let main = main.replace("{workspaceRoot}/", "");
                    if let Some(file) = source_file(context.root, &main)
                        && !contribution.production.contains(&file)
                    {
                        contribution.production.push(file);
                    }
                }
                if executor == Some("nx:run-commands") {
                    let mut commands = vec![&options["command"]];
                    if let Value::Array(more) = &options["commands"] {
                        commands.extend(more.iter().map(|c| match c {
                            Value::Object(_) => &c["command"],
                            command => command,
                        }));
                    }
                    let commands = commands.into_iter().filter_map(Value::as_str);
                    contribution.scripts.extend(commands.map(String::from));
                }
            }
        }
    }
}

/// The package an executor or a plugin names: `@nx/vite:build` and `@nx/vite/plugin` are
/// `@nx/vite`.
fn package(name: Option<&str>, contribution: &mut Contribution) {
    if let Some(name) = name {
        let name = name.split(':').next().unwrap_or_default();
        let package = sugomi_core::resolve::package_name(name).to_string();
        contribution.packages.insert(package);
    }
}

/// A JSON file, comments allowed; `None` when there is none or it does not parse.
fn read(path: &Path) -> Option<Value> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&sugomi_core::workspaces::without_comments(&text)).ok()
}

/// Each `project.json` of the repository outside `node_modules`, with its folder relative to the
/// root.
fn projects(root: &Path) -> Vec<(String, Value)> {
    let walker = ignore::WalkBuilder::new(root)
        .require_git(false)
        .filter_entry(|entry| entry.file_name() != "node_modules")
        .build();
    let mut found: Vec<(String, Value)> = walker
        .flatten()
        .filter(|entry| entry.file_name() == "project.json")
        .filter_map(|entry| {
            let project = read(entry.path())?;
            let folder = entry.path().parent()?.strip_prefix(root).ok()?;
            Some((super::normalize(folder), project))
        })
        .collect();
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn executors_plugins_entries_and_commands_of_every_project_are_read() {
        let dir = project(&[
            (
                "nx.json",
                r#"{
                    // the workspace
                    "plugins": ["@nx/eslint/plugin", { "plugin": "@nx/vite/plugin", "options": {} }, 1],
                    "targetDefaults": {
                        "@nx/jest:jest": { "cache": true },
                        "build": { "executor": "@nx/js:tsc" },
                        "lint": {}
                    }
                }"#,
            ),
            (
                "apps/api/project.json",
                r#"{ "targets": {
                    "build": { "executor": "@nx/esbuild:esbuild", "options": { "main": "apps/api/src/main.ts" } },
                    "serve": { "executor": "@nx/js:node", "options": { "main": "{projectRoot}/src/main.ts" } },
                    "seed": { "executor": "nx:run-commands", "options": { "command": "node tools/seed.js" } },
                    "both": { "executor": "nx:run-commands", "options": { "commands": ["tsc -p x", { "command": "eslint ." }, 1] } },
                    "gone": { "options": { "main": "apps/api/src/gone.ts" } },
                    "plain": {}
                } }"#,
            ),
            ("apps/api/src/main.ts", ""),
            ("libs/ui/project.json", "not json"),
            ("libs/data/project.json", r#"{ "name": "data" }"#),
            (
                "node_modules/x/project.json",
                r#"{ "targets": { "a": { "executor": "@hidden/x:y" } } }"#,
            ),
        ]);
        let found = setup(dir.path(), &declared(&["nx"]), &json!({}));
        assert_eq!(
            found.packages,
            declared(&[
                "@nx/esbuild",
                "@nx/eslint",
                "@nx/jest",
                "@nx/js",
                "@nx/vite",
                "nx"
            ])
        );
        assert_eq!(found.production, strings(&["apps/api/src/main.ts"]));
        assert_eq!(
            found.scripts,
            strings(&["node tools/seed.js", "tsc -p x", "eslint ."])
        );
    }

    #[test]
    fn a_standalone_project_without_nx_json_and_nothing_without_either() {
        let dir = project(&[(
            "project.json",
            r#"{ "targets": { "build": { "executor": "@nx/vite:build" } } }"#,
        )]);
        let found = setup(dir.path(), &declared(&["nx"]), &json!({}));
        assert_eq!(found.packages, declared(&["@nx/vite", "nx"]));
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["nx"]), &json!({}));
        assert_eq!(found, Default::default());
    }
}
