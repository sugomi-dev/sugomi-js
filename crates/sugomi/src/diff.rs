//! `sugomi diff --since <ref>`: what a branch changed in the module graph, for a pull request.
//! The project at the ref is written to a temporary folder, and both graphs are read the same
//! way, with the rules of now.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::Path;

use serde_json::json;
use sugomi_core::findings::Finding;
use sugomi_core::graph::Graph;

use crate::metrics::{Row, module, rows};
use crate::rules::Rules;

pub const USAGE: &str = "usage: sugomi diff --since <ref> [--depth <n>] [--json | --markdown] [--fail-on <list>] | sugomi diff --help";

const HELP: &str = "sugomi diff says what the working tree changed in the module graph since a \
git ref: the imports between files added and removed, the import loops that are new, the \
findings of the rules that are new, and the modules that became more unstable (see sugomi \
metrics). Both sides are checked with the rules of sugomi.json as it is now. Run it in a pull \
request against the branch it merges into, and post its --markdown as a comment.

  --since <ref>  the git ref to compare with: a branch, a tag or a commit
  --depth <n>    a module per folder, <n> levels down, as sugomi map --depth (default: a file)
  --json         {\"since\", \"imports\": {\"added\", \"removed\"}, \"loops\", \"findings\", \
\"unstable\"}
  --markdown     the report as Markdown, for a comment on a pull request
  --fail-on <list>
                 exit 1 when the branch gained any of these, separated by commas: imports
                 (imports added), loops (new import loops), findings (new findings), unstable
                 (more unstable modules). The report still prints in full, and ends with what
                 blocks it; --json gains \"blocks\", the ones that do. Make the check that runs
                 it required, and a pull request that gains one cannot merge.

Exit code: 0 when it reports, 1 when a section of --fail-on gained something, 2 on an error.";

/// The sections `--fail-on` can name, in the order of the report.
const BLOCKERS: [&str; 4] = ["imports", "loops", "findings", "unstable"];

/// What the arguments ask for.
struct Asked {
    since: String,
    depth: Option<usize>,
    /// `text`, `json` or `markdown`.
    format: &'static str,
    /// The sections of `--fail-on`, when it is given.
    fail_on: Option<BTreeSet<&'static str>>,
}

/// The sections a `--fail-on` value names, or `None` when one is not a section.
fn blockers(value: &str) -> Option<BTreeSet<&'static str>> {
    (value.split(','))
        .map(|name| BLOCKERS.into_iter().find(|blocker| *blocker == name.trim()))
        .collect()
}

enum Parsed {
    Asked(Asked),
    Help,
    Usage,
    Error(String),
}

fn parse(args: &[String]) -> Parsed {
    let (mut since, mut depth, mut format, mut fail_on) = (None, None, "text", None);
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" => return Parsed::Help,
            "--since" => match args.next() {
                Some(reference) => since = Some(reference.clone()),
                None => return Parsed::Usage,
            },
            "--depth" => {
                let value = args.next().map_or("", String::as_str);
                match value.parse::<usize>().ok().filter(|depth| *depth > 0) {
                    Some(value) => depth = Some(value),
                    None => {
                        return Parsed::Error(format!(
                            "--depth must be a whole number from 1: {value}"
                        ));
                    }
                }
            }
            "--fail-on" => {
                let value = args.next().map_or("", String::as_str);
                match blockers(value) {
                    Some(names) => fail_on = Some(names),
                    None => {
                        return Parsed::Error(format!(
                            "--fail-on takes imports, loops, findings and unstable, separated \
                             by commas: {value}"
                        ));
                    }
                }
            }
            flag @ ("--json" | "--markdown") if format == "text" => {
                format = if flag == "--json" { "json" } else { "markdown" };
            }
            _ => return Parsed::Usage,
        }
    }
    match since {
        Some(since) => Parsed::Asked(Asked {
            since,
            depth,
            format,
            fail_on,
        }),
        None => Parsed::Usage,
    }
}

/// The imports between the modules of `graph`, each module at `level` folders at most.
fn edges(graph: &Graph, level: Option<usize>) -> BTreeMap<String, BTreeSet<String>> {
    let mut edges: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (file, imported) in &graph.modules {
        let from = module(file, level);
        let targets = edges.entry(from.clone()).or_default();
        for target in imported.imports.keys() {
            let to = module(target, level);
            if to != from {
                targets.insert(to);
            }
        }
    }
    edges
}

fn pairs(edges: &BTreeMap<String, BTreeSet<String>>) -> BTreeSet<(String, String)> {
    (edges.iter())
        .flat_map(|(from, targets)| targets.iter().map(|to| (from.clone(), to.clone())))
        .collect()
}

fn loops(edges: &BTreeMap<String, BTreeSet<String>>) -> BTreeSet<Vec<String>> {
    (sugomi_core::cycles::cyclic(edges).into_iter())
        .filter(|group| group.len() > 1)
        .map(|group| group.into_iter().collect())
        .collect()
}

/// What changed since the ref.
struct Diff {
    added: Vec<(String, String)>,
    removed: Vec<(String, String)>,
    loops: Vec<Vec<String>>,
    findings: Vec<Finding>,
    /// The modules that were already there and became more unstable, before and after.
    unstable: Vec<(Row, Row)>,
}

impl Diff {
    /// The sections of `fail_on` that gained something, in the order of the report, each with
    /// its title and how many it gained.
    fn blocking(&self, fail_on: &BTreeSet<&str>) -> Vec<(&'static str, &'static str, usize)> {
        let gained = [
            ("imports", "imports added", self.added.len()),
            ("loops", "new import loops", self.loops.len()),
            ("findings", "new findings", self.findings.len()),
            ("unstable", "more unstable modules", self.unstable.len()),
        ];
        (gained.into_iter())
            .filter(|(name, _, count)| *count > 0 && fail_on.contains(name))
            .collect()
    }

    fn is_empty(&self) -> bool {
        self.added.is_empty()
            && self.removed.is_empty()
            && self.loops.is_empty()
            && self.findings.is_empty()
            && self.unstable.is_empty()
    }
}

fn diff(root: &Path, asked: &Asked) -> Result<Diff, String> {
    let rules = Rules::load(root)?;
    let then = std::env::temp_dir().join(format!(
        "sugomi-diff-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |time| time.as_nanos())
    ));
    let checked_out = sugomi_core::changes::checkout(root, &asked.since, &then);
    let sides = checked_out.and_then(|()| {
        let before = (Graph::load(&then), rules.findings(&then)?);
        Ok((before, (Graph::load(root), rules.findings(root)?)))
    });
    let _ = std::fs::remove_dir_all(&then);
    let ((before, found_before), (after, found_after)) = sides?;
    let level = asked.depth;
    let (edges_before, edges_after) = (edges(&before, level), edges(&after, level));
    let (pairs_before, pairs_after) = (pairs(&edges_before), pairs(&edges_after));
    let loops_before = loops(&edges_before);
    let key = |f: &Finding| (f.rule.clone(), f.file.clone(), f.message.clone());
    let known: BTreeSet<_> = found_before.iter().map(key).collect();
    let mut rows_before: BTreeMap<String, Row> = (rows(&before, ".", level).into_iter())
        .map(|row| (row.module.clone(), row))
        .collect();
    let mut unstable: Vec<(Row, Row)> = (rows(&after, ".", level).into_iter())
        .filter_map(|row| {
            let then = rows_before.remove(&row.module)?;
            let rounded = |row: &Row| (row.instability * 100.0).round() as i64;
            (rounded(&row) > rounded(&then)).then_some((then, row))
        })
        .collect();
    unstable.sort_by(|a, b| a.1.module.cmp(&b.1.module));
    Ok(Diff {
        added: pairs_after.difference(&pairs_before).cloned().collect(),
        removed: pairs_before.difference(&pairs_after).cloned().collect(),
        loops: (loops(&edges_after).into_iter())
            .filter(|group| !loops_before.contains(group))
            .collect(),
        findings: (found_after.into_iter())
            .filter(|f| !known.contains(&key(f)))
            .collect(),
        unstable,
    })
}

fn at(finding: &Finding) -> String {
    match finding.line {
        Some(line) => format!("{}:{line}", finding.file),
        None => finding.file.clone(),
    }
}

/// Each section of the report: its title and its lines, `code` wrapping a path as Markdown
/// does or not at all.
fn sections(diff: &Diff, code: &dyn Fn(&str) -> String) -> Vec<(&'static str, Vec<String>)> {
    let imports = |pairs: &[(String, String)]| -> Vec<String> {
        (pairs.iter())
            .map(|(from, to)| format!("{} → {}", code(from), code(to)))
            .collect()
    };
    vec![
        ("imports added", imports(&diff.added)),
        ("imports removed", imports(&diff.removed)),
        (
            "new import loops",
            (diff.loops.iter())
                .map(|group| {
                    (group.iter())
                        .map(|m| code(m))
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .collect(),
        ),
        (
            "new findings",
            (diff.findings.iter())
                .map(|f| format!("{} {} ({})", code(&at(f)), f.message, f.rule))
                .collect(),
        ),
        (
            "more unstable modules",
            (diff.unstable.iter())
                .map(|(then, now)| {
                    format!(
                        "{}: I {:.2} → {:.2} (Ca {} → {}, Ce {} → {})",
                        code(&now.module),
                        then.instability,
                        now.instability,
                        then.ca,
                        now.ca,
                        then.ce,
                        now.ce
                    )
                })
                .collect(),
        ),
    ]
}

fn text(diff: &Diff, since: &str) -> String {
    if diff.is_empty() {
        return format!("Nothing changed in the module graph since {since}.\n");
    }
    let mut text = format!("The module graph since {since}:\n");
    for (title, lines) in sections(diff, &|path| path.to_string()) {
        if !lines.is_empty() {
            text.push_str(&format!("\n{title} ({}):\n", lines.len()));
            for line in lines {
                text.push_str(&format!("  {line}\n"));
            }
        }
    }
    text
}

fn markdown(diff: &Diff, since: &str) -> String {
    let mut text = format!("### The module graph since `{since}`\n");
    if diff.is_empty() {
        text.push_str("\nNothing changed.\n");
        return text;
    }
    for (title, lines) in sections(diff, &|path| format!("`{path}`")) {
        if !lines.is_empty() {
            let title = title[..1].to_uppercase() + &title[1..];
            text.push_str(&format!("\n**{title} ({})**\n\n", lines.len()));
            for line in lines {
                text.push_str(&format!("- {line}\n"));
            }
        }
    }
    text
}

fn as_json(diff: &Diff, since: &str) -> serde_json::Value {
    let imports = |pairs: &[(String, String)]| -> Vec<serde_json::Value> {
        (pairs.iter())
            .map(|(from, to)| json!({"from": from, "to": to}))
            .collect()
    };
    let metrics = |row: &Row| {
        let instability = (row.instability * 100.0).round() / 100.0;
        json!({"ca": row.ca, "ce": row.ce, "instability": instability})
    };
    json!({
        "since": since,
        "imports": {"added": imports(&diff.added), "removed": imports(&diff.removed)},
        "loops": diff.loops,
        "findings": (diff.findings.iter()).map(|f| json!({"rule": f.rule, "level": f.level,
            "file": f.file, "line": f.line, "message": f.message})).collect::<Vec<_>>(),
        "unstable": (diff.unstable.iter()).map(|(then, now)| json!({"module": now.module,
            "before": metrics(then), "after": metrics(now)})).collect::<Vec<_>>(),
    })
}

/// Runs `sugomi diff <args>` in `root`; its exit code.
pub fn run(args: &[String], root: &Path, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let asked = match parse(args) {
        Parsed::Asked(asked) => asked,
        Parsed::Help => {
            let _ = writeln!(out, "{HELP}\n\n{USAGE}");
            return 0;
        }
        Parsed::Usage => {
            let _ = writeln!(err, "{USAGE}");
            return 2;
        }
        Parsed::Error(error) => {
            let _ = writeln!(err, "error: {error}");
            return 2;
        }
    };
    match diff(root, &asked) {
        Ok(diff) => {
            let blocking = (asked.fail_on.as_ref()).map(|fail_on| diff.blocking(fail_on));
            let blocks = blocking.as_deref().unwrap_or_default();
            let said = (blocks.iter())
                .map(|(_, title, count)| format!("{title} ({count})"))
                .collect::<Vec<_>>()
                .join(", ");
            let report = match asked.format {
                "json" => {
                    let mut report = as_json(&diff, &asked.since);
                    if blocking.is_some() {
                        let names: Vec<_> = blocks.iter().map(|(name, _, _)| *name).collect();
                        report["blocks"] = json!(names);
                    }
                    format!("{report}\n")
                }
                "markdown" if !blocks.is_empty() => format!(
                    "{}\n**Blocks (`--fail-on`):** {said}.\n",
                    markdown(&diff, &asked.since)
                ),
                "markdown" => markdown(&diff, &asked.since),
                _ if !blocks.is_empty() => format!(
                    "{}\nBlocks (--fail-on): {said}.\n",
                    text(&diff, &asked.since)
                ),
                _ => text(&diff, &asked.since),
            };
            let _ = write!(out, "{report}");
            u8::from(!blocks.is_empty())
        }
        Err(error) => {
            let _ = writeln!(err, "error: {error}");
            2
        }
    }
}
