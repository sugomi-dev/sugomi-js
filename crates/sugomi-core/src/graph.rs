//! The module graph of a project: each source, and the sources and packages it imports.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use rayon::prelude::*;

use crate::resolve::{Resolver, Target, canonical};
use crate::source::{EXTENSIONS, is_declaration};

/// What one source imports.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Module {
    /// The sources it imports, and whether only for types: an import of the same source that
    /// also brings values makes it `false`.
    pub imports: BTreeMap<String, bool>,
    /// The first line that imports each of those sources.
    pub lines: BTreeMap<String, u32>,
    /// The packages it imports, by name.
    pub packages: BTreeSet<String>,
    /// The first line that imports each of those packages, and of each builtin module (as
    /// `node:fs`, however it is written), and whether only for types.
    pub package_imports: BTreeMap<String, (u32, bool)>,
    /// The specifiers of the files it imports that do not exist, as written, with the first
    /// line that imports each.
    pub unresolved: BTreeMap<String, u32>,
    /// The sources and packages it imports only with `import()`: an import that loads one
    /// at once too leaves it out.
    pub dynamic: BTreeSet<String>,
    /// The directives it opens with: `use client`, `use strict`.
    pub directives: BTreeSet<String>,
    /// Whether it imports a module named only at runtime: `import(name)`, `require(name)`.
    pub opaque: bool,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Graph {
    /// Every source under the root, by its path relative to it with `/` separators.
    pub modules: BTreeMap<String, Module>,
    /// The sources that do not parse, with the parser's error: they import nothing.
    pub broken: Vec<(String, String)>,
}

impl Graph {
    /// The graph of the sources under `root`: every JavaScript and TypeScript file but the
    /// declaration files, `node_modules` and what the ignore files leave out. An import of a
    /// file that is no source under `root` (JSON, a file above it) and of a builtin is left out.
    pub fn load(root: &Path) -> Self {
        Self::load_with(root, &[])
    }

    /// The graph of the sources under `root`, as it would be with each of `planted` (a path
    /// relative to the root, and its text) written: what a hook asks before the write lands.
    pub fn load_with(root: &Path, planted: &[(String, String)]) -> Self {
        let root = canonical(root);
        let mut walked = crate::walk::files(&root);
        for (name, _) in planted {
            let path = root.join(name);
            if !walked.contains(&path) {
                walked.push(path);
            }
        }
        let sources: BTreeMap<PathBuf, String> = walked
            .iter()
            .filter(|path| is_source(path))
            .map(|path| {
                // A planted file need not exist yet, and its folder neither.
                let path = match path.exists() {
                    true => canonical(path),
                    false => path.clone(),
                };
                let name = path
                    .strip_prefix(&root)
                    .expect("walked files are under the root")
                    .to_string_lossy()
                    .replace('\\', "/");
                (path, name)
            })
            .collect();
        let resolver =
            Resolver::default().with_workspaces(crate::workspaces::packages(&root, &walked));
        let read: Vec<(String, Result<Module, String>)> = sources
            .par_iter()
            .map(|(path, name)| {
                let source = match planted.iter().find(|(planted, _)| planted == name) {
                    Some((_, text)) => text.clone(),
                    None => std::fs::read_to_string(path).unwrap_or_default(),
                };
                let imports = crate::parse::parse(&source, path, |program, semantic| {
                    let directives = (program.directives.iter())
                        .map(|directive| directive.directive.to_string())
                        .collect();
                    let opaque = crate::imports::opaque(semantic);
                    (crate::imports::imports(semantic), directives, opaque)
                });
                let module = imports.map(|(imports, directives, opaque)| {
                    let mut module = Module {
                        directives,
                        opaque,
                        ..Module::default()
                    };
                    // The sources and packages it imports at once, which `import()` too leaves at once.
                    let mut at_once = BTreeSet::new();
                    for import in imports {
                        let name = match resolver.resolve(path, &import.specifier) {
                            Target::File(file) => {
                                let target = sources.get(&file);
                                if let Some(target) = target {
                                    module.lines.entry(target.clone()).or_insert(import.line);
                                    let type_only = module
                                        .imports
                                        .entry(target.clone())
                                        .or_insert(import.type_only);
                                    *type_only &= import.type_only;
                                }
                                target.cloned()
                            }
                            Target::Package(package) => {
                                let (_, type_only) = module
                                    .package_imports
                                    .entry(package.clone())
                                    .or_insert((import.line, import.type_only));
                                *type_only &= import.type_only;
                                module.packages.insert(package.clone());
                                Some(package)
                            }
                            Target::Builtin => {
                                let name = crate::resolve::builtin_name(&import.specifier);
                                module
                                    .package_imports
                                    .entry(name.clone())
                                    .or_insert((import.line, false));
                                Some(name)
                            }
                            Target::Unresolved => {
                                (module.unresolved)
                                    .entry(import.specifier)
                                    .or_insert(import.line);
                                None
                            }
                        };
                        if let Some(name) = name {
                            match import.dynamic {
                                true => module.dynamic.insert(name),
                                false => at_once.insert(name),
                            };
                        }
                    }
                    module.dynamic.retain(|name| !at_once.contains(name));
                    module
                });
                (name.clone(), module)
            })
            .collect();
        let mut graph = Self::default();
        for (name, module) in read {
            let module = module.unwrap_or_else(|error| {
                graph.broken.push((name.clone(), error));
                Module::default()
            });
            graph.modules.insert(name, module);
        }
        graph
    }
}

/// A JavaScript or TypeScript source, not a declaration file.
fn is_source(path: &Path) -> bool {
    let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    EXTENSIONS.contains(&extension) && !is_declaration(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (path, source) in files {
            let path = dir.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, source).unwrap();
        }
        dir
    }

    #[test]
    fn a_planted_text_stands_for_the_file_new_or_not() {
        let dir = project(&[
            ("src/a.ts", "import './b';"),
            ("src/b.ts", ""),
            ("src/c.ts", ""),
        ]);
        let planted = [
            ("src/a.ts".to_string(), "import './c';".to_string()),
            (
                "src/new/d.ts".to_string(),
                "import '../b';\nimport 'axios';".to_string(),
            ),
        ];
        let graph = Graph::load_with(dir.path(), &planted);
        let imports = |file: &str| {
            graph.modules[file]
                .imports
                .keys()
                .cloned()
                .collect::<Vec<_>>()
        };
        assert_eq!(imports("src/a.ts"), ["src/c.ts"]);
        assert_eq!(imports("src/new/d.ts"), ["src/b.ts"]);
        assert_eq!(
            graph.modules["src/new/d.ts"].package_imports["axios"],
            (2, false)
        );
        assert!(!dir.path().join("src/new").exists());
    }

    #[test]
    fn each_source_with_the_sources_and_packages_it_imports() {
        let dir = project(&[
            (
                "src/index.js",
                "const db = require('./db');\nconst fs = require('node:fs');\n\
                 require('express/lib/router');\nrequire('./config.json');\nrequire('./missing');",
            ),
            (
                "src/db.ts",
                "import type { Row } from './types';\nimport pg from 'pg';",
            ),
            ("src/types.ts", "export type Row = {};"),
            ("src/env.d.ts", "declare const a: number;"),
            ("src/config.json", "{}"),
            ("node_modules/pg/index.js", "module.exports = {};"),
        ]);
        let graph = Graph::load(dir.path());
        let names: Vec<&str> = graph.modules.keys().map(String::as_str).collect();
        assert_eq!(names, ["src/db.ts", "src/index.js", "src/types.ts"]);
        let index = &graph.modules["src/index.js"];
        assert_eq!(
            index.imports,
            BTreeMap::from([("src/db.ts".to_string(), false)])
        );
        assert_eq!(index.packages, BTreeSet::from(["express".to_string()]));
        assert_eq!(
            index.unresolved,
            BTreeMap::from([("./missing".to_string(), 5)])
        );
        assert!(index.dynamic.is_empty());
        let db = &graph.modules["src/db.ts"];
        assert_eq!(
            db.imports,
            BTreeMap::from([("src/types.ts".to_string(), true)])
        );
        assert_eq!(db.packages, BTreeSet::from(["pg".to_string()]));
        assert!(graph.broken.is_empty());
    }

    #[test]
    fn each_imported_source_has_the_first_line_that_imports_it() {
        let dir = project(&[
            (
                "a.js",
                "// a\nconst b = require('./b');\n/** @type {import('./c').C} */\nlet c;\nrequire('./b');",
            ),
            ("b.js", ""),
            ("c.js", ""),
        ]);
        let graph = Graph::load(dir.path());
        let a = &graph.modules["a.js"];
        assert_eq!(
            a.lines,
            BTreeMap::from([("b.js".to_string(), 2), ("c.js".to_string(), 3)])
        );
        assert!(a.imports["c.js"], "a JSDoc import only brings types");
    }

    #[test]
    fn each_package_has_the_first_line_that_imports_it_and_whether_only_for_types() {
        let dir = project(&[(
            "a.ts",
            "import type { A } from 'axios';\nimport pg from 'pg';\nimport type { B } from 'pg';\n\
             import { type C } from 'zod';\nimport { d } from 'zod';\nimport fs from 'fs';\n\
             import 'node:path';",
        )]);
        let graph = Graph::load(dir.path());
        assert_eq!(
            graph.modules["a.ts"].package_imports,
            BTreeMap::from([
                ("axios".to_string(), (1, true)),
                ("node:fs".to_string(), (6, false)),
                ("node:path".to_string(), (7, false)),
                ("pg".to_string(), (2, false)),
                ("zod".to_string(), (4, false)),
            ])
        );
    }

    #[test]
    fn a_package_of_the_repository_imported_by_its_name_is_a_source_though_not_installed() {
        // A pnpm monorepo checked out without `pnpm install`: no `node_modules` links its packages.
        let dir = project(&[
            (
                "pnpm-workspace.yaml",
                "packages:\n  - apps/*\n  - packages/*\n",
            ),
            ("apps/api/package.json", r#"{ "name": "@acme/api" }"#),
            (
                "apps/api/src/index.ts",
                "import { pay } from '@acme/billing/src/pay';\nimport { ui } from '@acme/ui';",
            ),
            (
                "packages/billing/package.json",
                r#"{ "name": "@acme/billing" }"#,
            ),
            ("packages/billing/src/pay.ts", "export const pay = 1;"),
        ]);
        let graph = Graph::load(dir.path());
        let api = &graph.modules["apps/api/src/index.ts"];
        assert_eq!(
            api.imports,
            BTreeMap::from([("packages/billing/src/pay.ts".to_string(), false)])
        );
        assert_eq!(api.packages, BTreeSet::from(["@acme/ui".to_string()]));
    }

    #[test]
    fn a_source_imported_for_types_and_values_is_a_value_import() {
        let dir = project(&[
            (
                "a.ts",
                "import type { B } from './b';\nimport { b } from './b';",
            ),
            ("b.ts", "export type B = 1; export const b = 1;"),
        ]);
        let graph = Graph::load(dir.path());
        assert_eq!(
            graph.modules["a.ts"].imports,
            BTreeMap::from([("b.ts".to_string(), false)])
        );
    }

    #[test]
    fn a_source_that_does_not_parse_is_broken_and_imports_nothing() {
        let dir = project(&[("a.js", "require('./b');"), ("b.js", "const = 1;")]);
        let graph = Graph::load(dir.path());
        assert_eq!(graph.modules["b.js"], Module::default());
        assert_eq!(graph.broken.len(), 1);
        assert_eq!(graph.broken[0].0, "b.js");
        assert!(!graph.broken[0].1.is_empty());
    }
}
