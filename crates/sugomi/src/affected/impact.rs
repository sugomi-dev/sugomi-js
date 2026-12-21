//! What a change reaches: the files changed, and every file that imports one of them, directly
//! or through others.

use std::collections::{BTreeMap, BTreeSet};

use sugomi_core::graph::Graph;

/// The sources of `graph` that `changed` reaches: those changed, and those that import one of
/// them, directly or not. A changed file that is no source of the graph reaches nothing.
pub fn affected(graph: &Graph, changed: &BTreeSet<String>) -> BTreeSet<String> {
    let mut importers: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (file, module) in &graph.modules {
        for import in module.imports.keys() {
            importers.entry(import).or_default().push(file);
        }
    }
    let mut reached: BTreeSet<String> = BTreeSet::new();
    let mut pending: Vec<&str> = changed
        .iter()
        .filter(|file| graph.modules.contains_key(*file))
        .map(String::as_str)
        .collect();
    while let Some(file) = pending.pop() {
        if reached.insert(file.to_string()) {
            pending.extend(importers.get(file).into_iter().flatten());
        }
    }
    reached
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use sugomi_core::graph::Module;

    use super::*;

    /// A graph from each file and the files it imports.
    fn graph(edges: &[(&str, &[&str])]) -> Graph {
        let modules = edges
            .iter()
            .map(|(file, imports)| {
                let module = Module {
                    imports: imports.iter().map(|i| (i.to_string(), false)).collect(),
                    ..Module::default()
                };
                (file.to_string(), module)
            })
            .collect::<BTreeMap<_, _>>();
        Graph {
            modules,
            broken: Vec::new(),
        }
    }

    fn set(files: &[&str]) -> BTreeSet<String> {
        files.iter().map(|file| file.to_string()).collect()
    }

    #[test]
    fn a_change_reaches_every_file_that_imports_it_directly_or_not() {
        let graph = graph(&[
            ("index.js", &["routes.js", "config.js"]),
            ("routes.js", &["db.js"]),
            ("db.js", &["config.js"]),
            ("config.js", &[]),
            ("mailer.js", &[]),
            ("routes.test.js", &["routes.js"]),
        ]);
        assert_eq!(
            affected(&graph, &set(&["db.js"])),
            set(&["db.js", "index.js", "routes.js", "routes.test.js"])
        );
        assert_eq!(
            affected(&graph, &set(&["config.js", "mailer.js"])),
            set(&[
                "config.js",
                "db.js",
                "index.js",
                "mailer.js",
                "routes.js",
                "routes.test.js"
            ])
        );
    }

    #[test]
    fn a_cycle_is_followed_once() {
        let graph = graph(&[
            ("a.js", &["b.js"]),
            ("b.js", &["a.js"]),
            ("c.js", &["b.js"]),
        ]);
        assert_eq!(
            affected(&graph, &set(&["a.js"])),
            set(&["a.js", "b.js", "c.js"])
        );
    }

    #[test]
    fn a_file_that_is_no_source_reaches_nothing() {
        let graph = graph(&[("a.js", &[])]);
        assert_eq!(affected(&graph, &set(&["README.md", "gone.js"])), set(&[]));
    }
}
