//! `sugomi hotspots`: the files that change most and are the most complex. A file that changes
//! often is where the next change will be; a complex one is where it is hard to make. Their
//! product ranks the files where a change is both likely and risky.

use std::io::Write;
use std::path::Path;

use serde_json::json;
use sugomi_core::graph::Graph;

pub const USAGE: &str = "usage: sugomi hotspots [<folder>] [--since <date>] [--top <n>] [--json] \
                         | sugomi hotspots --help";

const HELP: &str = "sugomi hotspots ranks the source files by how often they change and how \
complex they are: commits, the commits since <date> that touch the file (from git log); \
complexity, 1 and a branch for each if, loop, case, catch, ternary and &&, || or ??; and score, \
their product. A file that changes often and branches much is where a change is both likely and \
risky: read it with care, and split it before it grows.

  <folder>        only the files under it
  --since <date>  the commits since a date git reads (default: 6 months ago)
  --top <n>       only the first <n> files (default: 10)
  --json          {\"hotspots\": [{\"file\", \"commits\", \"complexity\", \"score\"}]}

Exit code: 0, or 2 on an error (git is needed).";

/// The default window of commits.
pub const SINCE: &str = "6 months ago";

/// A file, how many commits touch it and how complex it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hotspot {
    pub file: String,
    pub commits: usize,
    pub complexity: usize,
}

impl Hotspot {
    pub fn score(&self) -> usize {
        self.commits * self.complexity
    }
}

/// The source files under `folder` (`.` for all) that commits since `since` touch, by score and
/// then by name; git's message when it cannot tell.
pub fn hotspots(root: &Path, folder: &str, since: &str) -> Result<Vec<Hotspot>, String> {
    let churn = sugomi_core::changes::churn(root, since)?;
    let graph = Graph::load(root);
    let inside = |file: &str| folder == "." || file.starts_with(&format!("{folder}/"));
    let mut hotspots: Vec<Hotspot> = (churn.into_iter())
        .filter(|(file, _)| inside(file) && graph.modules.contains_key(file))
        .filter_map(|(file, commits)| {
            let text = std::fs::read_to_string(root.join(&file)).ok()?;
            let complexity = sugomi_core::parse::parse(&text, &root.join(&file), |_, semantic| {
                sugomi_core::complexity::complexity(semantic)
            })
            .ok()?;
            Some(Hotspot {
                file,
                commits,
                complexity,
            })
        })
        .collect();
    hotspots.sort_by(|a, b| b.score().cmp(&a.score()).then(a.file.cmp(&b.file)));
    Ok(hotspots)
}

/// Runs `sugomi hotspots <args>` in `root`; its exit code.
pub fn run(args: &[String], root: &Path, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    if args == ["--help"] {
        let _ = writeln!(out, "{HELP}\n\n{USAGE}");
        return 0;
    }
    let (mut folder, mut since, mut top, mut as_json) = (None, SINCE.to_string(), 10, false);
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--json" => as_json = true,
            "--since" => match args.next() {
                Some(value) => since = value.clone(),
                None => {
                    let _ = writeln!(err, "error: --since takes a date");
                    return 2;
                }
            },
            "--top" => {
                let value = args.next().map_or("", String::as_str);
                match value.parse::<usize>().ok().filter(|top| *top > 0) {
                    Some(value) => top = value,
                    None => {
                        let _ =
                            writeln!(err, "error: --top must be a whole number from 1: {value}");
                        return 2;
                    }
                }
            }
            flag if flag.starts_with("--") || folder.is_some() => {
                let _ = writeln!(err, "{USAGE}");
                return 2;
            }
            _ => folder = Some(arg.trim_end_matches('/').to_string()),
        }
    }
    let folder = folder.unwrap_or_else(|| ".".to_string());
    let mut rows = match hotspots(root, &folder, &since) {
        Ok(rows) => rows,
        Err(error) => {
            let _ = writeln!(err, "error: {error}");
            return 2;
        }
    };
    rows.truncate(top);
    if as_json {
        let rows: Vec<_> = (rows.iter())
            .map(|row| {
                json!({"file": row.file, "commits": row.commits, "complexity": row.complexity,
                       "score": row.score()})
            })
            .collect();
        let _ = writeln!(out, "{}", json!({ "hotspots": rows }));
        return 0;
    }
    if rows.is_empty() {
        let _ = writeln!(out, "No file under {folder} changed since {since}.");
        return 0;
    }
    let file = (rows.iter().map(|row| row.file.len()))
        .chain(["file".len()])
        .max()
        .unwrap_or_default();
    let _ = writeln!(out, "{:<file$}  commits  complexity  score", "file");
    for row in &rows {
        let _ = writeln!(
            out,
            "{:<file$}  {:>7}  {:>10}  {:>5}",
            row.file,
            row.commits,
            row.complexity,
            row.score()
        );
    }
    0
}
