//! `sugomi metrics`: the coupling of each module, as dependency-cruiser's `--metrics` reports it.
//! Afferent coupling (Ca): the files outside a module that import one of its files. Efferent
//! coupling (Ce): the files outside it that its files import. Instability: Ce / (Ca + Ce).

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::Path;

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;
use sugomi_core::findings::{Finding, Level};
use sugomi_core::graph::Graph;

pub const USAGE: &str = "usage: sugomi metrics [<folder>] [--depth <n>] [--sort ca|ce|i] [--json] \
                         | sugomi metrics --help";

const HELP: &str = "sugomi metrics says how coupled each module is: Ca (afferent coupling), \
the files outside it that import one of its files; Ce (efferent coupling), the files outside it \
that its files import; and I (instability), Ce / (Ca + Ce), 0 when both are 0. A module with I \
near 0 is depended on and depends on little: it is hard to change. One near 1 depends on others \
and nothing depends on it: it is easy to change. Every import between files of the project \
counts, type-only ones included. Packages are not modules: an import of a package counts for \
nothing. The budgets of the \"metrics\" section of sugomi.json make a module over them a finding \
of sugomi check.

  <folder>       only the modules under it
  --depth <n>    a module per folder, <n> levels below <folder> (default: a module per file)
  --sort ca|ce|i the column to sort by, largest first (default i), then the name
  --json         {\"modules\": [{\"module\", \"ca\", \"ce\", \"instability\"}]}, I to 2 decimals

Exit code: 0, or 2 on an error.";

/// The `metrics` section of `sugomi.json`.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[schemars(rename = "Metrics")]
pub struct Config {
    /// The most coupling each module may have: a module over its budget is a finding of
    /// `sugomi check`.
    #[serde(default)]
    pub budgets: Vec<Budget>,
}

/// The most coupling the modules of a folder may have.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Budget {
    /// The rule's name in the report; `budgets[0]` and so on by default.
    pub id: Option<String>,
    /// The folder whose modules it bounds: `src/domain`.
    pub modules: String,
    /// Without it the folder is one module; with it, each folder this many levels below it is.
    pub depth: Option<usize>,
    /// The most files outside a module that may import one of its files.
    pub max_ca: Option<usize>,
    /// The most files outside a module that its files may import.
    pub max_ce: Option<usize>,
    /// The most instability, Ce / (Ca + Ce), from 0 to 1, a module may have.
    pub max_instability: Option<f64>,
    #[serde(default)]
    pub level: Level,
    /// The reason the report shows.
    pub why: Option<String>,
    /// The decision of `decisions` the budget keeps.
    pub decision: Option<String>,
}

/// A budget, read.
#[derive(Debug, Clone)]
pub struct Rule {
    pub id: String,
    pub level: Level,
    pub why: Option<String>,
    pub decision: Option<String>,
    /// As written, without a trailing `/`.
    pub modules: String,
    pub depth: usize,
    pub max_ca: Option<usize>,
    pub max_ce: Option<usize>,
    pub max_instability: Option<f64>,
}

impl Rule {
    /// The number of folders in the path of each of its modules.
    pub(crate) fn level_of_modules(&self) -> usize {
        self.modules.split('/').filter(|part| *part != ".").count() + self.depth
    }
}

/// The budgets of the `metrics` section at `root`; none without the section.
pub fn load(root: &Path) -> Result<Option<Vec<Rule>>, String> {
    // A sugomi.json that cannot be read is the error of the decisions, read first.
    let Ok(value) = sugomi_core::config::section(root, "metrics") else {
        return Ok(None);
    };
    let config: Config =
        serde_json::from_value(value).map_err(|e| format!("invalid sugomi.json: metrics: {e}"))?;
    let mut rules: Vec<Rule> = Vec::new();
    for (index, budget) in config.budgets.into_iter().enumerate() {
        let id = budget.id.unwrap_or_else(|| format!("budgets[{index}]"));
        let invalid = |e: String| format!("invalid sugomi.json: metrics: {id}: {e}");
        if let Some(max) = budget
            .max_instability
            .filter(|max| !(0.0..=1.0).contains(max))
        {
            return Err(invalid(format!("maxInstability is from 0 to 1: {max}")));
        }
        if (budget.max_ca, budget.max_ce, budget.max_instability) == (None, None, None) {
            return Err(invalid(
                "it sets no maximum: give maxCa, maxCe or maxInstability".into(),
            ));
        }
        if rules.iter().any(|rule| rule.id == id) {
            return Err(format!(
                "invalid sugomi.json: metrics: the id `{id}` names two budgets"
            ));
        }
        rules.push(Rule {
            id,
            level: budget.level,
            why: budget.why,
            decision: budget.decision,
            modules: budget.modules.trim_end_matches('/').to_string(),
            depth: budget.depth.unwrap_or(0),
            max_ca: budget.max_ca,
            max_ce: budget.max_ce,
            max_instability: budget.max_instability,
        });
    }
    Ok(Some(rules))
}

/// The findings of the modules over their budgets, a finding for each maximum a module passes.
pub fn check(graph: &Graph, budgets: &[Rule]) -> Vec<Finding> {
    overs(graph, budgets)
        .into_iter()
        .map(|over| over.finding)
        .collect()
}

/// The findings of `after` that `before` did not have, or had with a lower value: the coupling
/// a change adds over a budget. A module over its budget already is judged only when it grows.
pub fn grown(before: &Graph, after: &Graph, budgets: &[Rule]) -> Vec<Finding> {
    let was = overs(before, budgets);
    let new = |over: &Over| {
        !was.iter().any(|old| {
            (&old.finding.rule, &old.finding.file, old.metric)
                == (&over.finding.rule, &over.finding.file, over.metric)
                && old.value >= over.value
        })
    };
    (overs(after, budgets).into_iter())
        .filter(new)
        .map(|over| over.finding)
        .collect()
}

/// A maximum a module passes: its finding, and the metric and its value.
struct Over {
    finding: Finding,
    metric: &'static str,
    value: f64,
}

fn overs(graph: &Graph, budgets: &[Rule]) -> Vec<Over> {
    let mut overs = Vec::new();
    for rule in budgets.iter().filter(|rule| rule.level != Level::Off) {
        for row in rows(graph, &rule.modules, Some(rule.level_of_modules())) {
            let counts = [(rule.max_ca, row.ca, "Ca"), (rule.max_ce, row.ce, "Ce")]
                .into_iter()
                .filter_map(|(max, value, name)| {
                    let max = max.filter(|max| value > *max)?;
                    let message = format!("has {name} {value}, over its budget of {max}");
                    Some((name, value as f64, message))
                });
            let instability = (rule.max_instability)
                .filter(|max| row.instability > *max)
                .map(|max| {
                    let message = format!(
                        "has instability {:.2}, over its budget of {max}",
                        row.instability
                    );
                    ("instability", row.instability, message)
                });
            for (metric, value, message) in counts.chain(instability) {
                let finding = Finding {
                    rule: rule.id.clone(),
                    level: rule.level,
                    file: row.module.clone(),
                    line: None,
                    message,
                    why: rule.why.clone(),
                    decision: rule.decision.clone(),
                    import: None,
                };
                overs.push(Over {
                    finding,
                    metric,
                    value,
                });
            }
        }
    }
    overs
}

pub(crate) struct Row {
    pub(crate) module: String,
    pub(crate) ca: usize,
    pub(crate) ce: usize,
    pub(crate) instability: f64,
}

/// The module of `file`: itself, or with a depth its folder `base + depth` levels down at most.
pub(crate) fn module(file: &str, level: Option<usize>) -> String {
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

pub(crate) fn rows(graph: &Graph, folder: &str, level: Option<usize>) -> Vec<Row> {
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
