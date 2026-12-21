//! `sugomi orphans`: does this folder have a reason to exist? For each source, where its
//! importers come from: the module it is in, outside it, both, or nobody. Aggregated by folder,
//! with a verdict when the folder is all of one kind.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use serde_json::json;
use sugomi_core::graph::Graph;
use sugomi_core::source::is_test;

use crate::rules::Rules;

pub const USAGE: &str =
    "usage: sugomi orphans [<glob>] [--by-file] [--json] | sugomi orphans --help";

const HELP: &str = "sugomi orphans says, for each source, who imports it: files of the module it \
is in, files outside it, both, or nobody, aggregated by folder. A folder used only from outside \
its module belongs to its callers, and its boundary is drawn elsewhere; one used only from inside \
could be private; one nobody imports is dead, or reached only through a dynamic import. A module \
is the deepest folder the roots of a conventions rule hold, else the layer of layers.order that \
holds the file, else the whole project. A spec is no row: a file's own spec never counts, and \
another file's spec is counted apart.

  <glob>     only the files it matches, or whose folder it matches
  --by-file  a row for each file
  --json     {\"folders\": [...], \"files\": [...]}

Exit code: 0, or 2 on an error.";

/// Where the importers of a file come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    InsideOnly,
    OutsideOnly,
    Both,
    Nobody,
    /// Only specs of other files.
    SpecsOnly,
}

impl Class {
    fn name(self) -> &'static str {
        match self {
            Self::InsideOnly => "inside-only",
            Self::OutsideOnly => "outside-only",
            Self::Both => "both",
            Self::Nobody => "nobody",
            Self::SpecsOnly => "specs-only",
        }
    }
}

struct Row {
    file: String,
    module: String,
    class: Class,
    /// Whether a spec of another file of its module imports it.
    spec_inside: bool,
}

fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or(".", |(parent, _)| parent)
}

fn stem(path: &str) -> &str {
    let name = path.rsplit_once('/').map_or(path, |(_, name)| name);
    name.split_once('.').map_or(name, |(stem, _)| stem)
}

/// The module of `file`: the deepest folder the roots of a conventions rule hold, else its layer.
fn module(rules: &Rules, file: &str) -> String {
    let declared = (crate::check::ancestors(file).into_iter())
        .filter(|dir| *dir != ".")
        .find(|dir| {
            (rules.conventions.iter().flat_map(|c| &c.rules)).any(|rule| rule.roots.holds(dir))
        });
    if let Some(dir) = declared {
        return dir.to_string();
    }
    (rules.layers.as_ref())
        .and_then(|layers| layers::check::layer(layers, file))
        .map_or_else(|| ".".to_string(), |(_, layer)| layer.to_string())
}

fn rows(rules: &Rules, graph: &Graph) -> Vec<Row> {
    let mut importers: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (file, module) in &graph.modules {
        for target in module.imports.keys() {
            importers.entry(target).or_default().push(file);
        }
    }
    let mut rows = Vec::new();
    for file in graph.modules.keys().filter(|file| !is_test(file)) {
        let home = module(rules, file);
        let (mut inside, mut outside, mut specs, mut spec_inside) = (false, false, false, false);
        for importer in importers.get(file.as_str()).into_iter().flatten() {
            let same = module(rules, importer) == home;
            if !is_test(importer) {
                inside |= same;
                outside |= !same;
            } else if !(parent(importer) == parent(file) && stem(importer) == stem(file)) {
                // A file's own spec exists because the file does: it never counts.
                specs = true;
                spec_inside |= same;
            }
        }
        let class = match (inside, outside, specs) {
            (true, true, _) => Class::Both,
            (true, false, _) => Class::InsideOnly,
            (false, true, _) => Class::OutsideOnly,
            (false, false, true) => Class::SpecsOnly,
            (false, false, false) => Class::Nobody,
        };
        rows.push(Row {
            file: file.clone(),
            module: home,
            class,
            spec_inside,
        });
    }
    rows
}

/// What the files of a folder say together, when they say one thing.
fn verdict(rows: &[&Row]) -> Option<&'static str> {
    let all = |class: Class| rows.iter().all(|row| row.class == class);
    if all(Class::OutsideOnly) && !rows.iter().any(|row| row.spec_inside) {
        Some("only used from outside its module: the boundary is drawn elsewhere")
    } else if all(Class::InsideOnly) {
        Some("only used from inside its module: it could be private")
    } else if all(Class::Nobody) {
        Some("nothing imports any of it")
    } else {
        None
    }
}

/// Runs `sugomi orphans <args>` in `root`; its exit code.
pub fn run(args: &[String], root: &Path, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    if args == ["--help"] {
        let _ = writeln!(out, "{HELP}\n\n{USAGE}");
        return 0;
    }
    let (mut glob, mut by_file, mut as_json) = (None, false, false);
    for arg in args {
        match arg.as_str() {
            "--by-file" => by_file = true,
            "--json" => as_json = true,
            flag if flag.starts_with("--") || glob.is_some() => {
                let _ = writeln!(err, "{USAGE}");
                return 2;
            }
            _ => glob = Some(arg.clone()),
        }
    }
    let matcher = glob
        .as_deref()
        .map(conventions::config::matcher)
        .transpose();
    let loaded = matcher.and_then(|matcher| Ok((matcher, Rules::load(root)?)));
    let (matcher, rules) = match loaded {
        Ok(loaded) => loaded,
        Err(error) => {
            let _ = writeln!(err, "error: {error}");
            return 2;
        }
    };
    let all = rows(&rules, &Graph::load(root));
    let rows: Vec<&Row> = (all.iter())
        .filter(|row| {
            (matcher.as_ref())
                .is_none_or(|m| m.is_match(&row.file) || m.is_match(parent(&row.file)))
        })
        .collect();
    let mut folders: BTreeMap<&str, Vec<&Row>> = BTreeMap::new();
    for row in &rows {
        folders.entry(parent(&row.file)).or_default().push(row);
    }
    let count = |rows: &[&Row], class: Class| rows.iter().filter(|r| r.class == class).count();
    if as_json {
        let folders: Vec<_> = (folders.iter())
            .map(|(folder, rows)| {
                json!({
                    "folder": folder,
                    "files": rows.len(),
                    "insideOnly": count(rows, Class::InsideOnly),
                    "outsideOnly": count(rows, Class::OutsideOnly),
                    "both": count(rows, Class::Both),
                    "specsOnly": count(rows, Class::SpecsOnly),
                    "nobody": count(rows, Class::Nobody),
                    "verdict": verdict(rows),
                })
            })
            .collect();
        let files: Vec<_> = (rows.iter())
            .map(|r| json!({ "file": r.file, "module": r.module, "importedBy": r.class.name() }))
            .collect();
        let _ = writeln!(out, "{}", json!({ "folders": folders, "files": files }));
        return 0;
    }
    if by_file {
        for row in &rows {
            let _ = writeln!(
                out,
                "{}  {}  (module {})",
                row.file,
                row.class.name(),
                row.module
            );
        }
        return 0;
    }
    for (folder, rows) in &folders {
        let _ = writeln!(
            out,
            "{folder}  {} files  inside-only {}  outside-only {}  both {}  specs-only {}  nobody {}",
            rows.len(),
            count(rows, Class::InsideOnly),
            count(rows, Class::OutsideOnly),
            count(rows, Class::Both),
            count(rows, Class::SpecsOnly),
            count(rows, Class::Nobody),
        );
        if let Some(verdict) = verdict(rows) {
            let _ = writeln!(out, "  → {verdict}");
        }
    }
    let nobody: Vec<&&Row> = rows.iter().filter(|r| r.class == Class::Nobody).collect();
    if !nobody.is_empty() {
        let _ = writeln!(
            out,
            "\nImported by nobody, or only through a dynamic import:"
        );
        for row in nobody {
            let _ = writeln!(out, "  {}", row.file);
        }
    }
    0
}
