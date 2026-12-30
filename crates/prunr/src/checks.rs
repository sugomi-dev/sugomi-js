//! The checks, all run over the same module graph.
//!
//! Two graphs share the files: production, from the production entries, and test, from the test
//! files. What only tests reach is dead in production. A file neither reaches is reported as
//! unused, and what it requires or exports does not count.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};

use crate::config::{Rules, Severity};
use crate::facts::{Ignore, ReexportKind, Use};
use crate::project::{FileId, Project, as_commonjs};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Finding {
    /// No production entry reaches the file. With `test_only`, tests do: delete it with them.
    UnusedFile {
        file: FileId,
        #[serde(rename = "testOnly", default, skip_serializing_if = "is_false")]
        test_only: bool,
    },
    /// No production file uses the export, and neither does its own file. With `test_only`,
    /// tests do.
    UnusedExport {
        file: FileId,
        symbol: String,
        #[serde(rename = "testOnly", default, skip_serializing_if = "is_false")]
        test_only: bool,
    },
    /// An exported type alias or interface that no production file uses, and neither does its
    /// own file. With `test_only`, tests do.
    UnusedType {
        file: FileId,
        symbol: String,
        #[serde(rename = "testOnly", default, skip_serializing_if = "is_false")]
        test_only: bool,
    },
    /// A member of an exported enum that no production file reads, and neither does its own
    /// file. With `test_only`, tests do.
    UnusedEnumMember {
        file: FileId,
        symbol: String,
        #[serde(rename = "testOnly", default, skip_serializing_if = "is_false")]
        test_only: bool,
    },
    /// A public method of an exported class that no production file calls: no production file
    /// reads a property with its name, on any object. With `test_only`, tests do.
    UnusedClassMember {
        file: FileId,
        symbol: String,
        #[serde(rename = "testOnly", default, skip_serializing_if = "is_false")]
        test_only: bool,
    },
    /// An export no file names, kept alive only by a module used as a whole through a namespace
    /// (`import * as ns` passed along, `Object.keys(ns)`, `ns[key]`). Off unless the `rules` or
    /// `--include` ask for it.
    NamespaceExport { file: FileId, symbol: String },
    /// Two or more exports of a file that are the same local binding (`export { a, a as b }`):
    /// whoever imports it picks one name, and the others are interface for nothing.
    DuplicateExport { file: FileId, exports: Vec<String> },
    /// A binding a require declares that its file never references. The require still runs the
    /// module, so the edge stays until the import is deleted.
    UnusedImport {
        file: FileId,
        name: String,
        specifier: String,
    },
    /// A `sugomi-ignore-next-line` or `sugomi-ignore-file` comment that keeps nothing from being
    /// reported: what it ignored is used now, or it is before no export.
    UnusedIgnore { file: FileId, line: u32 },
    /// Declared in `dependencies` or `devDependencies`, required by no file and run by no script.
    UnusedDependency {
        package: String,
        /// The directory of the package of the repository that declares it, in a monorepo; none
        /// for the root `package.json`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        workspace: Option<String>,
    },
    /// Declared in `dependencies`, but only tests require it (and no script runs it): it belongs
    /// in `devDependencies`.
    MisplacedDependency {
        package: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        workspace: Option<String>,
    },
    /// A binary a script of `package.json` runs that only an undeclared package provides: it is
    /// in `node_modules` as another package's dependency, and may go with it.
    MissingBinary {
        script: String,
        binary: String,
        package: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        workspace: Option<String>,
    },
    /// A package a catalog of `pnpm-workspace.yaml` gives a version that no `package.json`
    /// takes with `catalog:`.
    UnusedCatalogEntry {
        package: String,
        /// The named catalog; none for the default one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        catalog: Option<String>,
    },
    /// Required, but declared in no dependency field of `package.json`.
    MissingDependency { file: FileId, package: String },
    /// Production code requires a package its `package.json` declares only as an optional peer
    /// dependency: whoever installs the package may not have it. A warning.
    OptionalPeerImport { file: FileId, package: String },
    /// A cycle, from its first file back to it.
    CircularImport { cycle: Vec<FileId> },
    /// A require the graph cannot follow. A warning: it does not fail the check.
    UnresolvedRequire { file: FileId, specifier: String },
    /// A file the graph reaches but that does not parse: what it uses is unknown. A warning.
    UnparsedFile { file: FileId, message: String },
}

/// Every kind of finding, as reports and the `rules` of `sugomi.json` name them.
pub const KINDS: &[&str] = &[
    "unused-file",
    "unused-export",
    "unused-type",
    "unused-enum-member",
    "unused-class-member",
    "namespace-export",
    "duplicate-export",
    "unused-import",
    "unused-ignore",
    "unused-dependency",
    "misplaced-dependency",
    "missing-binary",
    "unused-catalog-entry",
    "missing-dependency",
    "optional-peer-import",
    "circular-import",
    "unresolved-require",
    "unparsed-file",
];

/// The kinds of findings that are not reported unless the `rules` or `--include` ask for them.
pub const OFF_BY_DEFAULT: &[&str] = &["namespace-export"];

/// Whether `kind` names a kind of finding.
pub fn is_kind(kind: &str) -> bool {
    KINDS.contains(&kind)
}

impl Finding {
    /// Whether the finding is a warning by itself: one that does not fail the check.
    pub fn is_warning(&self) -> bool {
        matches!(
            self,
            Self::UnresolvedRequire { .. }
                | Self::UnparsedFile { .. }
                | Self::OptionalPeerImport { .. }
        )
    }

    /// Whether the finding is a warning under the `rules` of `sugomi.json`.
    pub fn is_warning_under(&self, rules: &Rules) -> bool {
        match rules.get(self.kind()) {
            Some(Severity::Warn) => true,
            Some(Severity::Error) => false,
            _ => self.is_warning(),
        }
    }

    /// The kind of the finding, as `KINDS` names it.
    pub fn kind(&self) -> &'static str {
        let index = match self {
            Self::UnusedFile { .. } => 0,
            Self::UnusedExport { .. } => 1,
            Self::UnusedType { .. } => 2,
            Self::UnusedEnumMember { .. } => 3,
            Self::UnusedClassMember { .. } => 4,
            Self::NamespaceExport { .. } => 5,
            Self::DuplicateExport { .. } => 6,
            Self::UnusedImport { .. } => 7,
            Self::UnusedIgnore { .. } => 8,
            Self::UnusedDependency { .. } => 9,
            Self::MisplacedDependency { .. } => 10,
            Self::MissingBinary { .. } => 11,
            Self::UnusedCatalogEntry { .. } => 12,
            Self::MissingDependency { .. } => 13,
            Self::OptionalPeerImport { .. } => 14,
            Self::CircularImport { .. } => 15,
            Self::UnresolvedRequire { .. } => 16,
            Self::UnparsedFile { .. } => 17,
        };
        KINDS[index]
    }

    /// The files the finding is about: none for a dependency, every file of a cycle.
    pub fn files(&self) -> Vec<&FileId> {
        match self {
            Self::CircularImport { cycle } => cycle.iter().collect(),
            Self::UnusedFile { file, .. }
            | Self::UnusedExport { file, .. }
            | Self::UnusedType { file, .. }
            | Self::UnusedEnumMember { file, .. }
            | Self::UnusedClassMember { file, .. }
            | Self::NamespaceExport { file, .. }
            | Self::DuplicateExport { file, .. }
            | Self::UnusedImport { file, .. }
            | Self::UnusedIgnore { file, .. }
            | Self::MissingDependency { file, .. }
            | Self::OptionalPeerImport { file, .. }
            | Self::UnresolvedRequire { file, .. }
            | Self::UnparsedFile { file, .. } => vec![file],
            Self::UnusedDependency { .. }
            | Self::MisplacedDependency { .. }
            | Self::MissingBinary { .. }
            | Self::UnusedCatalogEntry { .. } => vec![],
        }
    }

    /// The directory of the package of the repository the finding is in: empty for the root
    /// one. A cycle is in the package of its first file; a catalog entry, in the root.
    pub fn workspace<'a>(&'a self, project: &'a Project) -> &'a str {
        let dir = |file: &FileId| project.workspaces[project.workspace_of(file)].dir.as_str();
        match self {
            Self::UnusedDependency { workspace, .. }
            | Self::MisplacedDependency { workspace, .. }
            | Self::MissingBinary { workspace, .. } => workspace.as_deref().unwrap_or_default(),
            Self::UnusedCatalogEntry { .. } => "",
            Self::CircularImport { cycle } => dir(&cycle[0]),
            finding => dir(finding.files()[0]),
        }
    }
}

fn is_false(value: &bool) -> bool {
    !value
}

/// Every finding, sorted. `production` are the production entries; `tests` are the test files,
/// which are entries of the test graph and are never reported.
pub fn check(
    project: &Project,
    production: &BTreeSet<FileId>,
    tests: &BTreeSet<FileId>,
) -> Vec<Finding> {
    check_with(project, production, tests, false)
}

/// `check`, and with `strict` each package of the repository is held to what it has once
/// installed alone: its own `dependencies` and peers ([`dependencies`]).
pub fn check_with(
    project: &Project,
    production: &BTreeSet<FileId>,
    tests: &BTreeSet<FileId>,
    strict: bool,
) -> Vec<Finding> {
    let live = reachable(project, production);
    let tested = reachable(project, tests);
    let all: BTreeSet<FileId> = live.union(&tested).cloned().collect();
    let support = test_support(project, &live, &tested, tests);
    let mut findings = Vec::new();
    for (file, facts) in project.files.iter().map(|(id, file)| (id, &file.facts)) {
        if !live.contains(file)
            && !tests.contains(file)
            && !support.contains(file)
            && facts.ignore_file.is_none()
        {
            findings.push(Finding::UnusedFile {
                file: file.clone(),
                test_only: tested.contains(file),
            });
        }
    }
    unused_exports(project, production, &live, &tested, &support, &mut findings);
    dependencies(project, &live, &tested, strict, &mut findings);
    for id in &live {
        let workspace = &project.workspaces[project.workspace_of(id)];
        let file = &project.files[id];
        // The packages loading the file needs: an import of types, one loaded on demand or one
        // in a `try` does not need its package.
        let loaded: BTreeSet<&str> = file
            .facts
            .requires
            .iter()
            .filter(|require| !require.type_only && !require.guarded)
            .map(|require| sugomi_core::resolve::package_name(&require.specifier))
            .chain(
                file.facts
                    .reexports
                    .iter()
                    .filter(|reexport| !reexport.type_only)
                    .map(|reexport| sugomi_core::resolve::package_name(&reexport.specifier)),
            )
            .collect();
        for package in &file.packages {
            if workspace.optional_peers.contains(package)
                && !workspace.dependencies.contains(package)
                && loaded.contains(package.as_str())
            {
                findings.push(Finding::OptionalPeerImport {
                    file: id.clone(),
                    package: package.clone(),
                });
            }
        }
    }
    findings.extend(
        project
            .unused_catalog
            .iter()
            .map(|entry| Finding::UnusedCatalogEntry {
                package: entry.package.clone(),
                catalog: entry.catalog.clone(),
            }),
    );
    for cycle in cycles(project, &all) {
        findings.push(Finding::CircularImport { cycle });
    }
    for id in &all {
        for require in &project.files[id].facts.requires {
            for name in &require.unused {
                findings.push(Finding::UnusedImport {
                    file: id.clone(),
                    name: name.clone(),
                    specifier: require.specifier.clone(),
                });
            }
        }
        if let Some(message) = &project.files[id].parse_error {
            findings.push(Finding::UnparsedFile {
                file: id.clone(),
                message: message.clone(),
            });
        }
        for specifier in &project.files[id].unresolved {
            findings.push(Finding::UnresolvedRequire {
                file: id.clone(),
                specifier: specifier.clone(),
            });
        }
    }
    // Test fixtures are data the tests read: what is in them is not a finding.
    findings.retain(|finding| match finding {
        Finding::CircularImport { cycle } => !cycle.iter().all(|file| in_test_fixture(file)),
        Finding::UnusedFile { file, .. }
        | Finding::UnusedExport { file, .. }
        | Finding::UnusedType { file, .. }
        | Finding::UnusedEnumMember { file, .. }
        | Finding::UnusedClassMember { file, .. }
        | Finding::NamespaceExport { file, .. }
        | Finding::DuplicateExport { file, .. }
        | Finding::UnusedImport { file, .. }
        | Finding::UnusedIgnore { file, .. }
        | Finding::MissingDependency { file, .. }
        | Finding::OptionalPeerImport { file, .. }
        | Finding::UnresolvedRequire { file, .. }
        | Finding::UnparsedFile { file, .. } => !in_test_fixture(file),
        Finding::UnusedDependency { .. }
        | Finding::MisplacedDependency { .. }
        | Finding::MissingBinary { .. }
        | Finding::UnusedCatalogEntry { .. } => true,
    });
    findings.sort();
    findings
}

/// The folders that hold tests, and the ones inside them that hold the data tests read.
pub(crate) const TEST_FOLDERS: &[&str] = &["test", "tests", "__tests__", "spec", "e2e"];
const FIXTURE_FOLDERS: &[&str] = &["fixtures", "__fixtures__", "fixture", "samples"];

/// Whether `file` is in a fixtures folder of a test folder (`test/fixtures/a.js`).
fn in_test_fixture(file: &str) -> bool {
    let folders: Vec<&str> = file.split('/').collect();
    let folders = &folders[..folders.len() - 1];
    folders
        .iter()
        .position(|folder| TEST_FOLDERS.contains(folder))
        .is_some_and(|at| {
            folders[at + 1..]
                .iter()
                .any(|f| FIXTURE_FOLDERS.contains(f))
        })
}

/// Whether a finding is about what goes to production (`prunr check --production`): unused
/// files and exports, misplaced dependencies, the rest only in files production reaches, and
/// unused dependencies only among `dependencies`.
pub fn in_production(
    project: &Project,
    production: &BTreeSet<FileId>,
) -> impl Fn(&Finding) -> bool {
    let live = reachable(project, production);
    move |finding| match finding {
        Finding::UnusedFile { .. }
        | Finding::UnusedExport { .. }
        | Finding::UnusedType { .. }
        | Finding::UnusedEnumMember { .. }
        | Finding::UnusedClassMember { .. }
        | Finding::NamespaceExport { .. }
        | Finding::DuplicateExport { .. }
        | Finding::MisplacedDependency { .. } => true,
        Finding::UnusedImport { file, .. }
        | Finding::UnusedIgnore { file, .. }
        | Finding::MissingDependency { file, .. }
        | Finding::OptionalPeerImport { file, .. }
        | Finding::UnresolvedRequire { file, .. }
        | Finding::UnparsedFile { file, .. } => live.contains(file),
        Finding::CircularImport { cycle } => cycle.iter().all(|file| live.contains(file)),
        // Scripts are tooling: production does not run them, nor does it read the catalogs.
        Finding::MissingBinary { .. } | Finding::UnusedCatalogEntry { .. } => false,
        Finding::UnusedDependency { package, workspace } => {
            let dir = workspace.as_deref().unwrap_or_default();
            project.workspaces.iter().any(|w| {
                w.dir == dir
                    && (w.dependencies.contains(package) || w.required_peers.contains(package))
            })
        }
    }
}

/// The files the entries reach, the entries included.
pub(crate) fn reachable(project: &Project, entries: &BTreeSet<FileId>) -> BTreeSet<FileId> {
    let mut seen = entries.clone();
    let mut queue: VecDeque<&FileId> = entries.iter().collect();
    while let Some(id) = queue.pop_front() {
        for edge in &project.files[id].edges {
            if seen.insert(edge.target.clone()) {
                queue.push_back(&edge.target);
            }
        }
    }
    seen
}

pub(crate) type Uses<'p> = BTreeMap<&'p FileId, BTreeSet<Use>>;

/// What `files` use of each file they require. An entry is used whole: its exports are its
/// interface. Uses of a file that reexports others are forwarded to them.
fn uses<'p>(
    project: &'p Project,
    files: &BTreeSet<FileId>,
    entries: &'p BTreeSet<FileId>,
) -> Uses<'p> {
    let mut uses: Uses = BTreeMap::new();
    for id in files {
        for edge in &project.files[id].edges {
            uses.entry(&edge.target)
                .or_default()
                .extend(edge.uses.iter().cloned());
        }
    }
    for id in entries {
        uses.entry(id).or_default().insert(Use {
            path: vec![],
            whole: true,
        });
    }
    forwarded(project, uses)
}

/// `uses` with the uses of each file that reexports others forwarded to them.
pub(crate) fn forwarded<'p>(project: &'p Project, mut uses: Uses<'p>) -> Uses<'p> {
    let mut queue: Vec<&FileId> = uses.keys().copied().collect();
    while let Some(id) = queue.pop() {
        let file = &project.files[id];
        let mut shadowed: BTreeSet<&str> = file
            .facts
            .exports
            .iter()
            .map(|export| export.path[0].as_str())
            .collect();
        shadowed.insert("default");
        for (_, kind) in &file.reexports {
            if let ReexportKind::Named { exported, .. } = kind {
                shadowed.insert(exported);
            }
        }
        let incoming = uses[id].clone();
        for (target, kind) in &file.reexports {
            let commonjs = !project.files[target].facts.esm;
            let forwarded: Vec<Use> = incoming
                .iter()
                .filter_map(|used| forward(used, kind, &shadowed))
                .map(|used| if commonjs { as_commonjs(&used) } else { used })
                .collect();
            let known = uses.entry(target).or_default();
            let before = known.len();
            known.extend(forwarded);
            if known.len() > before {
                queue.push(target);
            }
        }
    }
    uses
}

/// The use of a reexported module that a use of the reexporting one makes. `shadowed` are the
/// names `export *` does not cover: the module's own exports, its named reexports and `default`.
fn forward(used: &Use, kind: &ReexportKind, shadowed: &BTreeSet<&str>) -> Option<Use> {
    let whole = |path: Vec<String>| Some(Use { path, whole: true });
    let Some((first, rest)) = used.path.split_first() else {
        return match kind {
            _ if !used.whole => None,
            ReexportKind::Named { imported, .. } => whole(vec![imported.clone()]),
            ReexportKind::All | ReexportKind::Namespace(_) => whole(vec![]),
        };
    };
    let path = match kind {
        ReexportKind::Named { imported, exported } if first == exported => {
            [vec![imported.clone()], rest.to_vec()].concat()
        }
        ReexportKind::Namespace(name) if first == name => rest.to_vec(),
        ReexportKind::All if !shadowed.contains(first.as_str()) => used.path.clone(),
        _ => return None,
    };
    Some(Use {
        path,
        whole: used.whole,
    })
}

/// The test support files only tests reach: those `testSupport` names, and those whose users,
/// other than the test files, are all test support (a helper of a mock).
fn test_support(
    project: &Project,
    live: &BTreeSet<FileId>,
    tested: &BTreeSet<FileId>,
    tests: &BTreeSet<FileId>,
) -> BTreeSet<FileId> {
    let mut users: BTreeMap<&FileId, BTreeSet<&FileId>> = BTreeMap::new();
    for (id, file) in &project.files {
        for edge in &file.edges {
            users.entry(&edge.target).or_default().insert(id);
        }
    }
    let candidates: Vec<&FileId> = tested
        .difference(live)
        .filter(|id| !tests.contains(*id))
        .collect();
    let mut support: BTreeSet<FileId> = candidates
        .iter()
        .filter(|id| project.test_support.contains(**id))
        .map(|id| (*id).clone())
        .collect();
    let mut grown = true;
    while grown {
        grown = false;
        for id in &candidates {
            let mut others = users[*id].iter().filter(|user| !tests.contains(**user));
            let first = others.next();
            if !support.contains(*id)
                && first.is_some_and(|user| support.contains(*user))
                && others.all(|user| support.contains(*user))
            {
                support.insert((*id).clone());
                grown = true;
            }
        }
    }
    support
}

/// Exports of live files that no live file uses, and of test support files that no test uses. A
/// production entry's exports are its interface to whoever runs it, so they are not checked.
fn unused_exports(
    project: &Project,
    production: &BTreeSet<FileId>,
    live: &BTreeSet<FileId>,
    tested: &BTreeSet<FileId>,
    support: &BTreeSet<FileId>,
    findings: &mut Vec<Finding>,
) {
    let live_uses = uses(project, live, production);
    let none = BTreeSet::new();
    let test_uses = uses(project, &tested.difference(live).cloned().collect(), &none);
    let properties = |files: &BTreeSet<FileId>| -> BTreeSet<&String> {
        files
            .iter()
            .flat_map(|id| &project.files[id].facts.properties)
            .collect()
    };
    let (live_properties, test_properties) = (properties(live), properties(tested));
    // Test support files are checked against what tests use.
    for id in live.iter().chain(support) {
        let (uses, read_properties) = match live.contains(id) {
            true => (&live_uses, &live_properties),
            false => (&test_uses, &test_properties),
        };
        let file = &project.files[id];
        let facts = &file.facts;
        let used_by = |uses: &Uses, path: &[String]| {
            uses.get(id).is_some_and(|incoming| {
                incoming
                    .iter()
                    .any(|u| covers(u, path, facts.default_export))
            })
        };
        // Used by name: by a use other than the module as a whole. A default export is the
        // module itself, so using it whole names it.
        let named_by = |uses: &Uses, path: &[String]| {
            uses.get(id).is_some_and(|incoming| {
                incoming.iter().any(|u| {
                    (facts.default_export || !u.path.is_empty() || !u.whole)
                        && covers(u, path, facts.default_export)
                })
            })
        };
        let unused_ignore = |line: u32| Finding::UnusedIgnore {
            file: id.clone(),
            line,
        };
        // An entry's exports are its interface: they are never reported, so nothing is ignored.
        let entry = production.contains(id);
        let mut file_ignored = false;
        let mut alive_exports = BTreeSet::new();
        // A comment that keeps a duplicate (an old name callers still use) is used even when
        // the export it is before is alive.
        let duplicated: BTreeSet<Vec<String>> = facts
            .duplicate_exports
            .iter()
            .flatten()
            .map(|name| vec![name.clone()])
            .collect();
        for export in &facts.exports {
            let internal = export.used_internally && !project.report_used_in_file;
            let registered = file.registered.contains(&export.path);
            let alive = entry || internal || registered || used_by(uses, &export.path);
            let ignore = facts.ignores.get(&export.path);
            if alive {
                alive_exports.insert(&export.path);
                // An export the module's namespace keeps alive, and nothing names.
                let by_namespace = !(entry || internal || registered)
                    && export.path.len() == 1
                    && !named_by(uses, &export.path);
                if by_namespace && ignore.is_none() && facts.ignore_file.is_none() {
                    findings.push(Finding::NamespaceExport {
                        file: id.clone(),
                        symbol: export.path.join("."),
                    });
                }
                if let Some(Ignore::NextLine(line)) = ignore
                    && !duplicated.contains(&export.path)
                {
                    findings.push(unused_ignore(*line));
                }
            } else if facts.ignore_file.is_some() {
                file_ignored = true;
            } else if ignore.is_none() {
                let (file, symbol) = (id.clone(), export.path.join("."));
                let test_only = used_by(&test_uses, &export.path);
                findings.push(if facts.enum_members.contains(&export.path) {
                    Finding::UnusedEnumMember {
                        file,
                        symbol,
                        test_only,
                    }
                } else if facts.types.contains(&export.path) {
                    Finding::UnusedType {
                        file,
                        symbol,
                        test_only,
                    }
                } else {
                    Finding::UnusedExport {
                        file,
                        symbol,
                        test_only,
                    }
                });
            }
        }
        // An entry's aliases are interface too (a route's `GET` and `POST`, a renamed option).
        for names in facts.duplicate_exports.iter().filter(|_| !entry) {
            if names
                .iter()
                .any(|name| facts.ignores.contains_key(&vec![name.clone()]))
            {
                continue;
            }
            match facts.ignore_file {
                Some(_) => file_ignored = true,
                None => findings.push(Finding::DuplicateExport {
                    file: id.clone(),
                    exports: names.clone(),
                }),
            }
        }
        // The methods of a used class (an unused class is already reported whole), in a package
        // nobody installs: in a published one, a class the code reaches may be handed to
        // whoever installs it, and its methods are an interface like an entry's exports.
        let published = project.workspaces[project.workspace_of(id)].published;
        for member in &facts.class_members {
            let (name, class) = member.split_last().expect("a member has a class");
            if entry || published || !alive_exports.contains(&class.to_vec()) {
                continue;
            }
            let ignore = facts.ignores.get(member);
            if read_properties.contains(name) {
                if let Some(Ignore::NextLine(line)) = ignore {
                    findings.push(unused_ignore(*line));
                }
            } else if facts.ignore_file.is_some() {
                file_ignored = true;
            } else if ignore.is_none() {
                findings.push(Finding::UnusedClassMember {
                    file: id.clone(),
                    symbol: member.join("."),
                    test_only: test_properties.contains(name),
                });
            }
        }
        if let Some(line) = facts.ignore_file
            && !file_ignored
        {
            findings.push(unused_ignore(line));
        }
        findings.extend(facts.stray_ignores.iter().map(|line| unused_ignore(*line)));
    }
}

/// Whether `used` keeps `export` alive. Reading a member uses its parent too, and a whole use
/// covers every member below it. A default export's uses are relative to `default`.
pub(crate) fn covers(used: &Use, export: &[String], default_export: bool) -> bool {
    let mut path = Vec::new();
    if default_export {
        path.push("default".to_string());
    }
    path.extend(used.path.iter().cloned());
    path.starts_with(export) || (used.whole && export.starts_with(&path))
}

/// The dependency checks, per package of the repository. The root package is the whole
/// repository's: what it declares is available to every package, and every file, script and
/// tool counts as using it, unless the package that uses it declares it too. Any other package
/// only counts its own.
/// The dependency findings. With `strict`, each package is checked as it is once installed
/// alone: its production code has what the package declares, not what the root does, and what a
/// published package ships has only its `dependencies` and peers, not its `devDependencies` (an
/// import of types only is gone once compiled, unless a published declaration file has it); the
/// root's dependencies serve only the root; and a required peer nothing uses is unused.
fn dependencies(
    project: &Project,
    live: &BTreeSet<FileId>,
    tested: &BTreeSet<FileId>,
    strict: bool,
    findings: &mut Vec<Finding>,
) {
    // What the published packages ship: what whoever installs one runs.
    let shipped = match strict {
        true => reachable(project, &project.published_entries),
        false => BTreeSet::new(),
    };
    let typescript = project
        .files
        .keys()
        .any(|id| id.ends_with("ts") || id.ends_with("tsx"));
    let builtins = live.union(tested).any(|id| project.files[id].builtins);
    let types_of = |package: &String| {
        format!(
            "@types/{}",
            package.trim_start_matches('@').replace('/', "__")
        )
    };
    let root = &project.workspaces[0];
    for id in live.union(tested) {
        let workspace = &project.workspaces[project.workspace_of(id)];
        // The root of a monorepo is not published, and package managers link the packages of
        // the repository into it: its files can import them without declaring them.
        let at_root = workspace.dir.is_empty();
        let linked = |package: &String| {
            workspace.name.as_ref() == Some(package)
                || (at_root
                    && project.workspaces[1..]
                        .iter()
                        .any(|other| other.name.as_ref() == Some(package)))
        };
        // What the file's own package declares, without what the root does for all.
        let own = |package: &String| {
            linked(package)
                || workspace.declared_packages.contains(package)
                || project.nested_declared.iter().any(|(dir, declared)| {
                    id.strip_prefix(dir.as_str())
                        .is_some_and(|rest| rest.starts_with('/'))
                        && declared.contains(package)
                })
        };
        let declared = |package: &String| own(package) || root.declared_packages.contains(package);
        // What a published package has once installed: its own `dependencies` and peers.
        let installed = |package: &String| {
            linked(package)
                || workspace.dependencies.contains(package)
                || workspace.required_peers.contains(package)
                || workspace.optional_peers.contains(package)
                || (workspace.declared_packages.contains(package)
                    && !workspace.dev_dependencies.contains(package))
        };
        let file = &project.files[id];
        let declaration = [".d.ts", ".d.cts", ".d.mts"]
            .iter()
            .any(|suffix| id.ends_with(suffix));
        for package in &file.packages {
            let runtime = declaration || !file.type_only_packages.contains(package);
            let missing = if !strict || !live.contains(id) {
                !declared(package) && !declared(&types_of(package))
            } else if runtime && shipped.contains(id) {
                !installed(package)
            } else {
                !own(package) && !own(&types_of(package))
            };
            if missing && !project.vendored.contains(package) {
                findings.push(Finding::MissingDependency {
                    file: id.clone(),
                    package: package.clone(),
                });
            }
        }
    }
    for (index, workspace) in project.workspaces.iter().enumerate() {
        // Strict, the root serves only itself, as any other package.
        let whole = index == 0 && !strict;
        let scope: Vec<&crate::project::Workspace> = if whole {
            project.workspaces.iter().collect()
        } else {
            vec![workspace]
        };
        // The root's dependencies serve the packages of the repository too, but not one a
        // package declares itself: its own declaration is the one that installs it.
        let serves = |member: usize, package: &String| {
            let declares = |at: usize| {
                let other = &project.workspaces[at];
                other.dependencies.contains(package) || other.dev_dependencies.contains(package)
            };
            member == index || !declares(member)
        };
        // What production, tests and scripts use; `served` leaves out what a package uses but
        // declares itself, for the root.
        let collect = |served: bool| {
            let keep = |member: usize, package: &String| !served || serves(member, package);
            let required = |files: &BTreeSet<FileId>| -> BTreeSet<&String> {
                files
                    .iter()
                    .filter(|id| whole || project.workspace_of(id) == index)
                    .flat_map(|id| {
                        let member = project.workspace_of(id);
                        project.files[id]
                            .packages
                            .iter()
                            .filter(move |package| keep(member, package))
                    })
                    .collect()
            };
            let mut used = [required(live), required(tested), BTreeSet::new()];
            // The scope of the root is every package, in order; another package's is itself.
            for (at, member) in scope.iter().enumerate() {
                let at = if whole { at } else { index };
                let packages = [
                    &member.production_packages,
                    &member.test_packages,
                    &member.script_packages,
                ];
                for (set, packages) in used.iter_mut().zip(packages) {
                    set.extend(packages.iter().filter(|p| keep(at, p)));
                }
            }
            // A package needs its peers: whoever uses it uses them, the same way.
            for set in &mut used {
                with_peers(set, &scope);
            }
            used
        };
        let [in_production, in_tests, in_scripts] = collect(true);
        let used = |package: &String| {
            in_production.contains(package)
                || in_tests.contains(package)
                || in_scripts.contains(package)
        };
        // `@types/x` at the root gives types to an `x` a package declares itself.
        let anywhere = collect(false);
        let used_anywhere = |package: &String| anywhere.iter().any(|set| set.contains(package));
        let types_used = |package: &String| match package.strip_prefix("@types/") {
            Some("node") => typescript || builtins,
            Some(typed) => used_anywhere(&typed_package(typed)),
            None => false,
        };
        let at = (index > 0).then(|| workspace.dir.clone());
        for (script, binary, package) in &workspace.undeclared_binaries {
            findings.push(Finding::MissingBinary {
                script: script.clone(),
                binary: binary.clone(),
                package: package.clone(),
                workspace: at.clone(),
            });
        }
        let peers = workspace
            .required_peers
            .iter()
            .filter(|_| strict)
            .filter(|peer| !workspace.dev_dependencies.contains(*peer));
        let declared: BTreeSet<&String> = workspace
            .dependencies
            .union(&workspace.dev_dependencies)
            .chain(peers)
            .collect();
        for package in declared {
            if !used(package) && !types_used(package) {
                findings.push(Finding::UnusedDependency {
                    package: package.clone(),
                    workspace: at.clone(),
                });
            }
        }
        for package in &workspace.dependencies {
            if !in_production.contains(package)
                && in_tests.contains(package)
                && !in_scripts.contains(package)
            {
                findings.push(Finding::MisplacedDependency {
                    package: package.clone(),
                    workspace: at.clone(),
                });
            }
        }
    }
}

/// `used` with the peers of each package in it, and theirs, as the packages of `scope` see them.
fn with_peers<'p>(used: &mut BTreeSet<&'p String>, scope: &[&'p crate::project::Workspace]) {
    let mut pending: Vec<&String> = used.iter().copied().collect();
    while let Some(package) = pending.pop() {
        for member in scope {
            for peer in member.peers.get(package).into_iter().flatten() {
                if used.insert(peer) {
                    pending.push(peer);
                }
            }
        }
    }
}

/// The files `id` requires at runtime: imports of types only are gone once TypeScript compiles,
/// so they cannot form a cycle.
fn runtime_edges<'p>(project: &'p Project, id: &FileId) -> impl Iterator<Item = &'p FileId> {
    project.files[id]
        .edges
        .iter()
        .filter(|edge| !edge.type_only)
        .map(|edge| &edge.target)
}

/// The package `@types/<typed>` gives types to: `scope__name` → `@scope/name`.
pub(crate) fn typed_package(typed: &str) -> String {
    match typed.split_once("__") {
        Some((scope, name)) => format!("@{scope}/{name}"),
        None => typed.to_string(),
    }
}

/// One cycle per strongly connected component: the shortest one through its first file.
fn cycles(project: &Project, reachable: &BTreeSet<FileId>) -> Vec<Vec<FileId>> {
    let mut tarjan = Tarjan {
        project,
        index: BTreeMap::new(),
        low: BTreeMap::new(),
        stack: Vec::new(),
        on_stack: BTreeSet::new(),
        components: Vec::new(),
    };
    for id in reachable {
        if !tarjan.index.contains_key(id) {
            tarjan.visit(id);
        }
    }
    tarjan
        .components
        .into_iter()
        .filter(|component| {
            component.len() > 1
                || runtime_edges(project, component[0]).any(|target| target == component[0])
        })
        .map(|component| {
            let members: BTreeSet<&FileId> = component.into_iter().collect();
            shortest_cycle(project, &members)
        })
        .collect()
}

/// The shortest cycle from the first member of a strongly connected component back to it.
fn shortest_cycle(project: &Project, members: &BTreeSet<&FileId>) -> Vec<FileId> {
    let start = *members.first().expect("a component has members");
    let mut parent: BTreeMap<&FileId, &FileId> = BTreeMap::new();
    let mut queue = VecDeque::from([start]);
    loop {
        let node = queue.pop_front().expect("a component holds a cycle");
        for next in runtime_edges(project, node) {
            if next == start {
                let mut cycle = vec![node.clone()];
                let mut current = node;
                while let Some(previous) = parent.get(current) {
                    cycle.push((*previous).clone());
                    current = previous;
                }
                cycle.reverse();
                cycle.push(start.clone());
                return cycle;
            }
            if members.contains(next) && !parent.contains_key(next) {
                parent.insert(next, node);
                queue.push_back(next);
            }
        }
    }
}

/// Tarjan's strongly connected components.
struct Tarjan<'p> {
    project: &'p Project,
    index: BTreeMap<&'p FileId, usize>,
    low: BTreeMap<&'p FileId, usize>,
    stack: Vec<&'p FileId>,
    on_stack: BTreeSet<&'p FileId>,
    components: Vec<Vec<&'p FileId>>,
}

impl<'p> Tarjan<'p> {
    fn visit(&mut self, node: &'p FileId) {
        let index = self.index.len();
        self.index.insert(node, index);
        self.low.insert(node, index);
        self.stack.push(node);
        self.on_stack.insert(node);
        for next in runtime_edges(self.project, node) {
            if !self.index.contains_key(next) {
                self.visit(next);
                let low = self.low[node].min(self.low[next]);
                self.low.insert(node, low);
            } else if self.on_stack.contains(next) {
                let low = self.low[node].min(self.index[next]);
                self.low.insert(node, low);
            }
        }
        if self.low[node] == self.index[node] {
            let mut component = Vec::new();
            loop {
                let member = self.stack.pop().expect("the node is on the stack");
                self.on_stack.remove(member);
                component.push(member);
                if member == node {
                    break;
                }
            }
            self.components.push(component);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every_kind() -> Vec<Finding> {
        let file = || "a.js".to_string();
        let symbol = || "x".to_string();
        let package = || "p".to_string();
        vec![
            Finding::UnusedFile {
                file: file(),
                test_only: false,
            },
            Finding::UnusedExport {
                file: file(),
                symbol: symbol(),
                test_only: false,
            },
            Finding::UnusedType {
                file: file(),
                symbol: symbol(),
                test_only: false,
            },
            Finding::UnusedEnumMember {
                file: file(),
                symbol: symbol(),
                test_only: false,
            },
            Finding::UnusedClassMember {
                file: file(),
                symbol: symbol(),
                test_only: false,
            },
            Finding::NamespaceExport {
                file: file(),
                symbol: symbol(),
            },
            Finding::DuplicateExport {
                file: file(),
                exports: vec![],
            },
            Finding::UnusedImport {
                file: file(),
                name: symbol(),
                specifier: package(),
            },
            Finding::UnusedIgnore {
                file: file(),
                line: 1,
            },
            Finding::UnusedDependency {
                package: package(),
                workspace: None,
            },
            Finding::MisplacedDependency {
                package: package(),
                workspace: None,
            },
            Finding::MissingBinary {
                script: symbol(),
                binary: symbol(),
                package: package(),
                workspace: None,
            },
            Finding::UnusedCatalogEntry {
                package: package(),
                catalog: None,
            },
            Finding::MissingDependency {
                file: file(),
                package: package(),
            },
            Finding::OptionalPeerImport {
                file: file(),
                package: package(),
            },
            Finding::CircularImport {
                cycle: vec![file(), "b.js".into(), file()],
            },
            Finding::UnresolvedRequire {
                file: file(),
                specifier: symbol(),
            },
            Finding::UnparsedFile {
                file: file(),
                message: symbol(),
            },
        ]
    }

    #[test]
    fn each_finding_has_its_own_kind_in_order() {
        let kinds: Vec<&str> = every_kind().iter().map(Finding::kind).collect();
        assert_eq!(kinds, KINDS);
        assert!(is_kind("circular-import"));
        assert!(!is_kind("stale-baseline"));
    }

    #[test]
    fn a_finding_is_about_its_file_every_file_of_a_cycle_or_none() {
        let files: Vec<usize> = every_kind().iter().map(|f| f.files().len()).collect();
        assert_eq!(
            files,
            [1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 1, 1, 3, 1, 1]
        );
    }

    #[test]
    fn rules_make_a_kind_a_warning_or_an_error() {
        let findings = every_kind();
        let (cycle, unparsed) = (&findings[15], &findings[17]);
        let none = Rules::new();
        assert!(!cycle.is_warning_under(&none) && unparsed.is_warning_under(&none));
        let rules: Rules = [
            ("circular-import".to_string(), Severity::Warn),
            ("unparsed-file".to_string(), Severity::Error),
        ]
        .into();
        assert!(cycle.is_warning_under(&rules) && !unparsed.is_warning_under(&rules));
        let off: Rules = [("circular-import".to_string(), Severity::Off)].into();
        assert!(!cycle.is_warning_under(&off));
    }
}
