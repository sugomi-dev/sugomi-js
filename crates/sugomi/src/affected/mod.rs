//! `sugomi affected`: the files and tests of a project that a change reaches through its imports.

pub mod changes;
pub mod impact;

use std::collections::BTreeSet;
use std::io::Write;
use std::path::Path;

use sugomi_core::graph::Graph;
use sugomi_core::source::is_test;

pub const USAGE: &str = "usage: sugomi affected [<file>...] [--since <ref>] [--tests] [--json] | \
sugomi affected --help";

const HELP: &str =
    "sugomi affected lists the files of a JavaScript or TypeScript project that a change \
reaches: the files changed, and every file that imports one of them, directly or through others. \
It reads every require() and import, CommonJS and ESM alike, with tsconfig paths and the packages \
of a monorepo, installed or not.

  <file>...      the files changed, from this folder
  --since <ref>  the files the branch changed since it left <ref> (git): committed, staged,
                 unstaged and untracked
  --tests        only the tests: test/, tests/, __tests__/, __mocks__/, *.test.*, *.spec.*
  --json         {\"changed\": [...], \"unknown\": [...], \"affected\": [...]}, where unknown are
                 the changed files that are no source, whose dependents are not followed

Exit code: 0 when it lists what the change affects, 2 on an error.";

/// What `args` ask for.
struct Request<'a> {
    files: Vec<String>,
    since: Option<&'a str>,
    tests: bool,
    json: bool,
}

/// The request `args` make, or `None` when they are not valid.
fn request(args: &[String]) -> Option<Request<'_>> {
    let mut request = Request {
        files: Vec::new(),
        since: None,
        tests: false,
        json: false,
    };
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--since" => request.since = Some(args.next()?),
            "--tests" => request.tests = true,
            "--json" => request.json = true,
            flag if flag.starts_with("--") => return None,
            // As a shell completes it: `./src/a.js`, or `src\a.js` on Windows.
            file => {
                let file = file.replace('\\', "/");
                request
                    .files
                    .push(file.trim_start_matches("./").to_string());
            }
        }
    }
    (!request.files.is_empty() || request.since.is_some()).then_some(request)
}

/// Runs `sugomi affected <args>` in `root`; its exit code: 0 when it lists what a change affects,
/// 2 on an error.
pub fn run(args: &[String], root: &Path, out: &mut impl Write, err: &mut impl Write) -> u8 {
    match args {
        [arg] if arg == "--help" => {
            let _ = writeln!(out, "{HELP}\n\n{USAGE}");
            0
        }
        _ => {
            let Some(request) = request(args) else {
                let _ = writeln!(err, "{USAGE}");
                return 2;
            };
            let mut changed: BTreeSet<String> = request.files.into_iter().collect();
            if let Some(reference) = request.since {
                match changes::since(root, reference) {
                    Ok(files) => changed.extend(files),
                    Err(message) => {
                        let _ = writeln!(err, "sugomi affected: {message}");
                        return 2;
                    }
                }
            }
            let graph = Graph::load(root);
            let (sources, unknown): (BTreeSet<String>, BTreeSet<String>) = changed
                .into_iter()
                .partition(|file| graph.modules.contains_key(file));
            let affected: Vec<String> = impact::affected(&graph, &sources)
                .into_iter()
                .filter(|file| !request.tests || is_test(file))
                .collect();
            if request.json {
                let json = serde_json::json!({
                    "changed": sources,
                    "unknown": unknown,
                    "affected": affected,
                });
                let _ = writeln!(out, "{json}");
            } else {
                for file in &unknown {
                    let _ = writeln!(
                        err,
                        "sugomi affected: {file} is no JavaScript or TypeScript source: what depends on \
                         it is not followed"
                    );
                }
                for file in &affected {
                    let _ = writeln!(out, "{file}");
                }
            }
            0
        }
    }
}
