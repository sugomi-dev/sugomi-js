//! `sugomi env [--example <file>] [--json | --github]` and `sugomi env --help`.

use std::cell::OnceCell;
use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};

use rayon::prelude::*;
use sugomi_core::source::{EXTENSIONS, is_declaration};

use crate::detect::{Scan, Use, scan};
use crate::drift::{Drift, drift};
use crate::example;
use crate::report;

pub const USAGE: &str =
    "usage: sugomi env [--example <file>] [--json | --github] | sugomi env --help";

const HELP: &str = "sugomi env finds the drift between the environment variables a project's code \
reads and the ones its .env.example documents.

  --example <file>  the file that documents them (default: .env.example, .env.sample or
                    .env.template)
  --json            print the drift as JSON
  --github          print GitHub Actions annotations

Exit code: 0 without drift, 1 with missing or orphan variables, 2 on an error.";

/// The files that document the environment, in the order they are looked for.
const EXAMPLES: &[&str] = &[".env.example", ".env.sample", ".env.template"];

/// Files that name variables without using them: lockfiles list package names.
const LOCKFILES: &[&str] = &[
    "package-lock.json",
    "npm-shrinkwrap.json",
    "yarn.lock",
    "pnpm-lock.yaml",
    "bun.lock",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Format {
    Human,
    Json,
    Github,
}

struct Options<'a> {
    example: Option<&'a str>,
    format: Format,
}

/// The options in `args`, or `None` when they are not valid.
fn options(args: &[String]) -> Option<Options<'_>> {
    let mut options = Options {
        example: None,
        format: Format::Human,
    };
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let format = match arg.as_str() {
            "--example" => {
                options.example = Some(args.next()?);
                continue;
            }
            "--json" => Format::Json,
            "--github" => Format::Github,
            _ => return None,
        };
        if options.format != Format::Human {
            return None;
        }
        options.format = format;
    }
    Some(options)
}

/// Runs envdrift in `root` with `args`; its exit code: 0 without drift, 1 with drift, 2 on an
/// error. `color` paints the output for a terminal.
pub fn run(
    args: &[String],
    root: &Path,
    color: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    match args {
        [arg] if arg == "--help" => {
            let _ = writeln!(out, "{HELP}\n\n{USAGE}");
            0
        }
        _ => {
            let Some(options) = options(args) else {
                let _ = writeln!(err, "{USAGE}");
                return 2;
            };
            match check(root, &options, color, err) {
                Ok((text, drifted)) => {
                    let _ = out.write_all(text.as_bytes());
                    u8::from(drifted)
                }
                Err(message) => {
                    let _ = writeln!(err, "sugomi env: {message}");
                    2
                }
            }
        }
    }
}

/// An example of the environment, and the folder whose files it documents.
struct Example {
    /// Relative to the root, with `/` separators: empty for the root.
    dir: String,
    /// The example itself, relative to the root.
    path: String,
    text: String,
}

/// The report of the drift in `root`, and whether there is any: a variable missing or orphan.
fn check(
    root: &Path,
    options: &Options,
    color: bool,
    err: &mut dyn Write,
) -> Result<(String, bool), String> {
    let relative = |path: &Path| {
        path.strip_prefix(root)
            .expect("walked files are under the root")
            .to_string_lossy()
            .replace('\\', "/")
    };
    let config = crate::config::load(root)?;
    let walked = files(root);
    let examples = match options.example {
        Some(name) => vec![read_example(root, name)?],
        None => find_examples(root, &walked, &relative)?,
    };
    // Each file is held to the closest example above it; one under none is not checked.
    let owner = |file: &str| {
        examples
            .iter()
            .enumerate()
            .filter(|(_, example)| {
                example.dir.is_empty() || file.starts_with(&format!("{}/", example.dir))
            })
            .max_by_key(|(_, example)| example.dir.len())
            .map(|(index, _)| index)
    };
    let (sources, others): (Vec<&PathBuf>, Vec<&PathBuf>) =
        walked.iter().partition(|path| is_source(path));
    let owned: Vec<(String, usize, &PathBuf)> = sources
        .into_iter()
        .filter_map(|path| {
            let file = relative(path);
            let index = owner(&file)?;
            Some((file, index, path))
        })
        .collect();
    let scanned: Vec<(String, usize, Result<Scan, String>)> = owned
        .into_par_iter()
        .map(|(file, index, path)| {
            let source = std::fs::read_to_string(path).unwrap_or_default();
            (file, index, scan(&source, path))
        })
        .collect();
    let mut named = BTreeSet::new();
    let mut read: Vec<Vec<(String, Vec<Use>)>> = examples.iter().map(|_| Vec::new()).collect();
    for (file, index, found) in scanned {
        match found {
            Ok(found) => {
                named.extend(found.named);
                read[index].push((file, found.uses));
            }
            Err(message) => {
                let _ = writeln!(
                    err,
                    "sugomi env: skipped {file}, which does not parse: {message}"
                );
            }
        }
    }
    // The other files are read only when a documented variable is read by no code.
    let texts = OnceCell::new();
    let mentioned = |name: &str| {
        named.contains(name)
            || texts
                .get_or_init(|| {
                    others
                        .iter()
                        .filter(|path| {
                            let file = relative(path);
                            !examples.iter().any(|example| example.path == file)
                                && names_variables(path)
                        })
                        .filter_map(|path| std::fs::read_to_string(path).ok())
                        .collect::<Vec<String>>()
                })
                .iter()
                .any(|text| mentions(text, name))
    };
    let drifts: Vec<(String, Drift)> = examples
        .iter()
        .zip(&read)
        .map(|(example, read)| {
            let documented = example::parse(&example.text);
            (
                example.path.clone(),
                drift(&documented, read, &mentioned, &config.ignore),
            )
        })
        .collect();
    let drifted = drifts
        .iter()
        .any(|(_, drift)| !drift.missing.is_empty() || !drift.orphans.is_empty());
    let text = match options.format {
        Format::Human => report::human(&drifts, color),
        Format::Json => report::json(&drifts),
        Format::Github => report::github(&drifts),
    };
    Ok((text, drifted))
}

/// Every file under `root`, hidden ones included (a CI workflow can use a variable), but
/// `node_modules`, `.git` and what the ignore files leave out; sorted.
fn files(root: &Path) -> Vec<PathBuf> {
    let walker = ignore::WalkBuilder::new(root)
        .hidden(false)
        .require_git(false)
        .filter_entry(|entry| !matches!(entry.file_name().to_str(), Some("node_modules" | ".git")))
        .build();
    let mut found: Vec<PathBuf> = walker
        .flatten()
        .filter(|entry| entry.file_type().is_some_and(|kind| kind.is_file()))
        .map(|entry| entry.into_path())
        .collect();
    found.sort_unstable();
    found
}

/// The example `--example` names, which documents every file.
fn read_example(root: &Path, name: &str) -> Result<Example, String> {
    let text = std::fs::read_to_string(root.join(name))
        .map_err(|error| format!("cannot read {name}: {error}"))?;
    Ok(Example {
        dir: String::new(),
        path: name.to_string(),
        text,
    })
}

/// The examples of the project: in the root and in each folder with files, the first of
/// `EXAMPLES` there is. They are looked for by name, so one an ignore file leaves out
/// (`.env*` with no exception) is found too.
fn find_examples(
    root: &Path,
    walked: &[PathBuf],
    relative: &dyn Fn(&Path) -> String,
) -> Result<Vec<Example>, String> {
    let mut dirs = BTreeSet::from([String::new()]);
    for path in walked {
        let file = relative(path);
        let mut dir = file.as_str();
        while let Some((parent, _)) = dir.rsplit_once('/') {
            dirs.insert(parent.to_string());
            dir = parent;
        }
    }
    let examples: Vec<Example> = dirs
        .into_iter()
        .filter_map(|dir| {
            EXAMPLES.iter().find_map(|name| {
                let path = match dir.as_str() {
                    "" => name.to_string(),
                    dir => format!("{dir}/{name}"),
                };
                let text = std::fs::read_to_string(root.join(&path)).ok()?;
                Some(Example {
                    dir: dir.clone(),
                    path,
                    text,
                })
            })
        })
        .collect();
    match examples.is_empty() {
        true => Err(
            "no example of the environment here: looked for .env.example, \
                     .env.sample and .env.template; name another with --example <file>"
                .to_string(),
        ),
        false => Ok(examples),
    }
}

/// A JavaScript or TypeScript source, not a declaration file.
fn is_source(path: &Path) -> bool {
    let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    EXTENSIONS.contains(&extension) && !is_declaration(path)
}

/// Whether a file that is not code can use a variable by its name: a `docker-compose.yml`, a CI
/// workflow, a shell script. Not the other env files, the docs or a lockfile.
fn names_variables(path: &Path) -> bool {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    !name.starts_with(".env")
        && !matches!(extension, "md" | "mdx")
        && !LOCKFILES.contains(&name.as_ref())
}

/// Whether `text` has `name` as a whole word.
fn mentions(text: &str, name: &str) -> bool {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    text.match_indices(name).any(|(start, _)| {
        let before = text[..start].chars().next_back();
        let after = text[start + name.len()..].chars().next();
        !before.is_some_and(word) && !after.is_some_and(word)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mention_is_a_whole_word() {
        assert!(mentions(
            "POSTGRES_PASSWORD: ${POSTGRES_PASSWORD}",
            "POSTGRES_PASSWORD"
        ));
        assert!(mentions("TOKEN", "TOKEN"));
        assert!(!mentions("API_TOKEN=1 TOKENS", "TOKEN"));
    }

    #[test]
    fn docs_env_files_and_lockfiles_do_not_use_variables() {
        for path in [".env", ".env.local", "README.md", "docs/a.mdx", "yarn.lock"] {
            assert!(!names_variables(Path::new(path)), "{path}");
        }
        for path in [
            "docker-compose.yml",
            "Dockerfile",
            ".github/workflows/ci.yml",
        ] {
            assert!(names_variables(Path::new(path)), "{path}");
        }
    }
}
