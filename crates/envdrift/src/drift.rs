//! The drift itself: the variables the code reads that the example does not document (missing),
//! those it documents that nothing reads (orphans), and the reads whose name is only known at
//! runtime (unresolvable).

use std::collections::{BTreeMap, BTreeSet};

use crate::detect::{Name, Origin, Use};
use crate::example::Documented;

/// Where something is: a file relative to the project, with `/` separators, and a position in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    pub file: String,
    /// From 1.
    pub line: u32,
    /// From 1.
    pub column: u32,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Drift {
    /// Each variable the code reads and the example does not document, with where it is read.
    pub missing: BTreeMap<String, Vec<Location>>,
    /// The variables the example documents that nothing reads.
    pub orphans: Vec<Documented>,
    /// The reads of a name only known at runtime, with their source text.
    pub unresolved: Vec<(Location, String)>,
    /// How many variables the code reads by name.
    pub used: usize,
    /// How many variables the example documents.
    pub documented: usize,
}

/// The variables a runtime sets itself, which no example has to document.
fn is_builtin(name: &str, origin: Origin) -> bool {
    match origin {
        // Node.js tools (and every bundler) set NODE_ENV; the operating system, a shell or a CI
        // runner set the others.
        Origin::Process => matches!(
            name,
            "NODE_ENV"
                | "PATH"
                | "HOME"
                | "USER"
                | "USERNAME"
                | "USERPROFILE"
                | "SHELL"
                | "PWD"
                | "TMPDIR"
                | "TEMP"
                | "TMP"
                | "HOSTNAME"
                | "LANG"
                | "TERM"
                | "CI"
        ),
        // https://vite.dev/guide/env-and-mode#built-in-constants
        Origin::ImportMeta => matches!(name, "MODE" | "DEV" | "PROD" | "SSR" | "BASE_URL"),
    }
}

/// The drift between the `documented` variables and the `uses` of each file, in the order of the
/// files. A variable that only `mentioned` finds outside the code (a `docker-compose.yml`, a CI
/// workflow) is used too: it is no orphan. The variables of `ignore` are neither missing nor
/// orphans.
pub fn drift(
    documented: &[Documented],
    uses: &[(String, Vec<Use>)],
    mentioned: &dyn Fn(&str) -> bool,
    ignore: &[String],
) -> Drift {
    let mut drift = Drift {
        documented: documented.len(),
        ..Drift::default()
    };
    let mut read = BTreeSet::new();
    for (file, uses) in uses {
        for found in uses {
            let location = Location {
                file: file.clone(),
                line: found.line,
                column: found.column,
            };
            match &found.name {
                Name::Static(name) => {
                    read.insert(name.as_str());
                    let undocumented = !documented.iter().any(|known| &known.name == name);
                    if undocumented && !is_builtin(name, found.origin) && !ignore.contains(name) {
                        drift
                            .missing
                            .entry(name.clone())
                            .or_default()
                            .push(location);
                    }
                }
                Name::Dynamic(source) => drift.unresolved.push((location, source.clone())),
            }
        }
    }
    drift.used = read.len();
    drift.orphans = documented
        .iter()
        .filter(|known| {
            !read.contains(known.name.as_str())
                && !mentioned(&known.name)
                && !ignore.contains(&known.name)
        })
        .cloned()
        .collect();
    drift
}

#[cfg(test)]
mod tests {
    use super::*;

    fn documented(names: &[&str]) -> Vec<Documented> {
        names
            .iter()
            .enumerate()
            .map(|(index, name)| Documented {
                name: name.to_string(),
                line: index as u32 + 1,
            })
            .collect()
    }

    fn read(name: &str, origin: Origin, line: u32) -> Use {
        Use {
            name: Name::Static(name.to_string()),
            origin,
            line,
            column: 1,
        }
    }

    fn at(file: &str, line: u32) -> Location {
        Location {
            file: file.to_string(),
            line,
            column: 1,
        }
    }

    fn nowhere(_: &str) -> bool {
        false
    }

    #[test]
    fn variables_read_and_documented_are_no_drift() {
        let uses = vec![("a.js".to_string(), vec![read("A", Origin::Process, 1)])];
        let found = drift(&documented(&["A"]), &uses, &nowhere, &[]);
        assert_eq!(
            found,
            Drift {
                used: 1,
                documented: 1,
                ..Drift::default()
            }
        );
    }

    #[test]
    fn a_variable_read_but_not_documented_is_missing_with_every_read() {
        let uses = vec![
            (
                "a.js".to_string(),
                vec![read("B", Origin::Process, 3), read("A", Origin::Process, 4)],
            ),
            ("b.js".to_string(), vec![read("B", Origin::ImportMeta, 9)]),
        ];
        let found = drift(&documented(&["A"]), &uses, &nowhere, &[]);
        assert_eq!(
            found.missing,
            BTreeMap::from([("B".to_string(), vec![at("a.js", 3), at("b.js", 9)])])
        );
        assert_eq!(found.used, 2);
    }

    #[test]
    fn a_documented_variable_nothing_reads_is_an_orphan_unless_mentioned_outside_the_code() {
        assert_eq!(
            drift(&documented(&["A", "B", "C"]), &[], &nowhere, &[])
                .orphans
                .len(),
            3
        );
        let found = drift(&documented(&["A", "B", "C"]), &[], &|name| name == "B", &[]);
        assert_eq!(
            found.orphans,
            [
                Documented {
                    name: "A".into(),
                    line: 1
                },
                Documented {
                    name: "C".into(),
                    line: 3
                }
            ]
        );
        assert_eq!(found.documented, 3);
    }

    #[test]
    fn what_the_runtime_sets_needs_no_documentation() {
        let uses = vec![(
            "a.js".to_string(),
            vec![
                read("NODE_ENV", Origin::Process, 1),
                read("MODE", Origin::ImportMeta, 2),
                read("DEV", Origin::ImportMeta, 3),
                read("PROD", Origin::ImportMeta, 4),
                read("SSR", Origin::ImportMeta, 5),
                read("BASE_URL", Origin::ImportMeta, 6),
                read("MODE", Origin::Process, 7),
            ],
        )];
        let found = drift(&[], &uses, &nowhere, &[]);
        assert_eq!(
            found.missing,
            BTreeMap::from([("MODE".to_string(), vec![at("a.js", 7)])])
        );
    }

    #[test]
    fn a_name_only_known_at_runtime_is_unresolvable() {
        let dynamic = Use {
            name: Name::Dynamic("process.env[name]".into()),
            origin: Origin::Process,
            line: 2,
            column: 5,
        };
        let uses = vec![("a.js".to_string(), vec![dynamic])];
        let found = drift(&[], &uses, &nowhere, &[]);
        let location = Location {
            file: "a.js".into(),
            line: 2,
            column: 5,
        };
        assert_eq!(
            found.unresolved,
            [(location, "process.env[name]".to_string())]
        );
        assert_eq!(found.used, 0);
    }
}
