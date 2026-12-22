//! `sugomi metrics`: the coupling of each module, as dependency-cruiser's `--metrics` reports it.
//! Afferent coupling (Ca): the files outside a module that import one of its files. Efferent
//! coupling (Ce): the files outside it that its files import. Instability: Ce / (Ca + Ce).

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::Path;

use serde_json::json;
use sugomi_core::graph::Graph;

pub const USAGE: &str = "usage: sugomi metrics [<folder>] [--depth <n>] [--sort ca|ce|i] [--json] \
                         | sugomi metrics --help";

const HELP: &str = "sugomi metrics says how coupled each module is: Ca (afferent coupling), \
the files outside it that import one of its files; Ce (efferent coupling), the files outside it \
that its files import; and I (instability), Ce / (Ca + Ce), 0 when both are 0. A module with I \
near 0 is depended on and depends on little: it is hard to change. One near 1 depends on others \
and nothing depends on it: it is easy to change. Every import between files of the project \
counts, type-only ones included. Packages are not modules: an import of a package counts for \
nothing.

  <folder>       only the modules under it
  --depth <n>    a module per folder, <n> levels below <folder> (default: a module per file)
  --sort ca|ce|i the column to sort by, largest first (default i), then the name
  --json         {\"modules\": [{\"module\", \"ca\", \"ce\", \"instability\"}]}, I to 2 decimals

Exit code: 0, or 2 on an error.";

struct Row {
    module: String,
    ca: usize,
    ce: usize,
    instability: f64,
}

/// The module of `file`: itself, or with a depth its folder `base + depth` levels down at most.
fn module(file: &str, level: Option<usize>) -> String {
    let Some(level) = level else {
        return file.to_string();
    };
    let folders: Vec<&str> = file.split('/').collect();
    let folders = &folders[..folders.len() - 1];
    match folders[..folders.len().min(level)].join("/") {
        name if name.is_empty() => ".".to_string(),
        name => name,
    }
}

fn rows(graph: &Graph, folder: &str, level: Option<usize>) -> Vec<Row> {
    let inside = |file: &str| folder == "." || file.starts_with(&format!("{folder}/"));
    let modules: BTreeSet<String> = (graph.modules.keys())
        .filter(|file| inside(file))
        .map(|file| module(file, level))
        .collect();
    let mut afferent: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
    let mut efferent: BTreeMap<String, BTreeSet<&str>> = BTreeMap::new();
    for (from, imports) in &graph.modules {
        for to in imports.imports.keys() {
            let (source, target) = (module(from, level), module(to, level));
            if source != target {
                afferent.entry(target).or_default().insert(from);
                efferent.entry(source).or_default().insert(to);
            }
        }
    }
    let count = |files: &BTreeMap<String, BTreeSet<&str>>, name: &str| {
        files.get(name).map_or(0, BTreeSet::len)
    };
    let mut rows: Vec<Row> = (modules.into_iter())
        .map(|name| {
            let (ca, ce) = (count(&afferent, &name), count(&efferent, &name));
            let instability = match ca + ce {
                0 => 0.0,
                all => ce as f64 / all as f64,
            };
            Row {
                module: name,
                ca,
                ce,
                instability,
            }
        })
        .collect();
    rows.sort_by(|a, b| {
        b.instability
            .total_cmp(&a.instability)
            .then(a.module.cmp(&b.module))
    });
    rows
}

/// Runs `sugomi metrics <args>` in `root`; its exit code.
pub fn run(args: &[String], root: &Path, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    if args == ["--help"] {
        let _ = writeln!(out, "{HELP}\n\n{USAGE}");
        return 0;
    }
    let (mut folder, mut depth, mut sort, mut as_json) = (None, None, "i", false);
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--json" => as_json = true,
            "--depth" => {
                let value = args.next().map_or("", String::as_str);
                match value.parse::<usize>().ok().filter(|depth| *depth > 0) {
                    Some(value) => depth = Some(value),
                    None => {
                        let _ =
                            writeln!(err, "error: --depth must be a whole number from 1: {value}");
                        return 2;
                    }
                }
            }
            "--sort" => match args.next().map_or("", String::as_str) {
                value @ ("ca" | "ce" | "i") => sort = value,
                value => {
                    let _ = writeln!(err, "error: --sort takes ca, ce or i: {value}");
                    return 2;
                }
            },
            flag if flag.starts_with("--") || folder.is_some() => {
                let _ = writeln!(err, "{USAGE}");
                return 2;
            }
            _ => folder = Some(arg.trim_end_matches('/').to_string()),
        }
    }
    let folder = folder.unwrap_or_else(|| ".".to_string());
    let base = folder.split('/').filter(|part| *part != ".").count();
    let mut rows = rows(&Graph::load(root), &folder, depth.map(|depth| base + depth));
    match sort {
        "ca" => rows.sort_by(|a, b| b.ca.cmp(&a.ca).then(a.module.cmp(&b.module))),
        "ce" => rows.sort_by(|a, b| b.ce.cmp(&a.ce).then(a.module.cmp(&b.module))),
        _ => {}
    }
    if as_json {
        let modules: Vec<_> = (rows.iter())
            .map(|row| {
                let instability = (row.instability * 100.0).round() / 100.0;
                json!({"module": row.module, "ca": row.ca, "ce": row.ce, "instability": instability})
            })
            .collect();
        let _ = writeln!(out, "{}", json!({ "modules": modules }));
        return 0;
    }
    if rows.is_empty() {
        let _ = writeln!(out, "No module under {folder}.");
        return 0;
    }
    let width = |column: &str, cell: &dyn Fn(&Row) -> usize| {
        (rows.iter().map(cell))
            .chain([column.len()])
            .max()
            .unwrap_or_default()
    };
    let name = width("module", &|row| row.module.len());
    let ca = width("Ca", &|row| row.ca.to_string().len());
    let ce = width("Ce", &|row| row.ce.to_string().len());
    let _ = writeln!(out, "{:<name$}  {:>ca$}  {:>ce$}  I", "module", "Ca", "Ce");
    for row in &rows {
        let _ = writeln!(
            out,
            "{:<name$}  {:>ca$}  {:>ce$}  {:.2}",
            row.module, row.ca, row.ce, row.instability
        );
    }
    0
}
