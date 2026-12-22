//! `sugomi map [<file.md>...] [--check [--github]]`, `sugomi map --print [<folder>] [options]`
//! and `sugomi map --help`.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use sugomi_core::github::{data, property};
use sugomi_core::graph::Graph;

use crate::diagram::diagram;
use crate::docs::redraw;
use crate::options::{Format, Options};
use sugomi_core::config::Error;

pub const USAGE: &str = "usage: sugomi map [<file.md>...] [--check [--github]] | sugomi map \
--print [<folder>] [--depth <n>] [--files] [--include <glob>] [--exclude <glob>] [--packages] \
[--tests] [--focus <path>] [--reaches <path>] [--format mermaid|dot|html] | sugomi map --help";

const HELP: &str = "sugomi map draws the module graph of a JavaScript or TypeScript project as a \
Mermaid diagram, and keeps it in the project's Markdown files, between <!-- sugomi:map:start --> and \
<!-- sugomi:map:end -->.

  <file.md>...        only these files (default: every Markdown file of the project)
  --check             write nothing, and exit 1 when a diagram is stale
  --github            with --check, print GitHub Actions annotations
  --print [<folder>]  print the diagram of a folder (default: this one)

What a diagram shows, in its marker (<!-- sugomi:map:start src --depth 2 -->) or after --print:

  <folder>          the folder drawn, from the Markdown file's (default: the file's own)
  --depth <n>       a node per folder, <n> levels down (default: a node per file up to 30 of
                    them, else the deepest level of folders that keeps to 30 nodes)
  --include <glob>  only the files that match, from the folder drawn
  --exclude <glob>  not the files that match
  --files           a node per file, however many
  --packages        the packages imported, too
  --tests           the tests too: test/, tests/, __tests__/, __mocks__/, *.test.*, *.spec.*
  --focus <path>    only this file or folder, from the folder drawn, and the files it imports
                    or is imported by
  --reaches <path>  only this file or folder and the files that reach it through imports
  --format <name>   mermaid (default), dot for Graphviz (sugomi map --print --format dot |
                    dot -Tsvg), or html, one page to explore that lists the findings of the
                    layers too (sugomi map --print --format html > map.html); a diagram in
                    Markdown is always Mermaid

--focus and --reaches can be repeated and put together, and --depth groups what they keep.

Exit code: 0 when the diagrams are drawn or up to date, 1 when --check finds one stale, 2 on an
error.";

const START: &str = "<!-- sugomi:map:start -->";

enum Mode<'a> {
    /// The diagrams of the Markdown files.
    Docs {
        files: Vec<&'a str>,
        check: bool,
        github: bool,
    },
    /// One diagram, with its options as flags.
    Print(&'a [String]),
}

/// The mode `args` ask for, or `None` when they are not valid.
fn mode(args: &[String]) -> Option<Mode<'_>> {
    if let Some((first, rest)) = args.split_first()
        && first == "--print"
    {
        return Some(Mode::Print(rest));
    }
    let (mut files, mut check, mut github) = (Vec::new(), false, false);
    for arg in args {
        match arg.as_str() {
            "--check" => check = true,
            "--github" => github = true,
            flag if flag.starts_with("--") => return None,
            file => files.push(file),
        }
    }
    (check || !github).then_some(Mode::Docs {
        files,
        check,
        github,
    })
}

/// Runs modmap in `root` with `args`; its exit code: 0 when the diagrams are drawn or up to
/// date, 1 when `--check` finds one stale, 2 on an error.
pub fn run(args: &[String], root: &Path, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    match args {
        [arg] if arg == "--help" => {
            let _ = writeln!(out, "{HELP}\n\n{USAGE}");
            0
        }
        _ => {
            let Some(mode) = mode(args) else {
                let _ = writeln!(err, "{USAGE}");
                return 2;
            };
            let mut graphs = Graphs {
                root,
                loaded: BTreeMap::new(),
            };
            let done = match mode {
                Mode::Print(args) => print(&mut graphs, args, out, err),
                Mode::Docs {
                    files,
                    check,
                    github,
                } => docs(&mut graphs, &files, check, github, out, err),
            };
            done.unwrap_or_else(|message| {
                let _ = writeln!(err, "sugomi map: {message}");
                2
            })
        }
    }
}

/// The graphs of the folders drawn, each loaded once.
struct Graphs<'r> {
    root: &'r Path,
    loaded: BTreeMap<String, Graph>,
}

impl Graphs<'_> {
    /// The diagram of `folder`, relative to the root, as `options` say. The first time a
    /// folder is drawn, what it cannot read is told on `err`.
    fn draw(
        &mut self,
        folder: &str,
        options: &Options,
        err: &mut dyn Write,
    ) -> Result<String, String> {
        let prefix = match folder {
            "" => String::new(),
            folder => format!("{folder}/"),
        };
        // A page lists what the layers find, over the whole project: a rule sees past a folder.
        let findings = match options.format {
            Format::Html => match layers(self.root)? {
                Some(layers) => layers::check::check(self.graph("", err), &layers)?,
                None => Vec::new(),
            },
            Format::Mermaid | Format::Dot => Vec::new(),
        };
        diagram(self.graph(folder, err), options, &findings, &prefix)
    }

    /// The graph of `folder`, loaded the first time with what it cannot read told on `err`.
    fn graph(&mut self, folder: &str, err: &mut dyn Write) -> &Graph {
        self.loaded.entry(folder.to_string()).or_insert_with(|| {
            let graph = Graph::load(&self.root.join(folder));
            let prefix = match folder {
                "" => String::new(),
                folder => format!("{folder}/"),
            };
            for (file, error) in &graph.broken {
                let _ = writeln!(
                    err,
                    "sugomi map: skipped {prefix}{file}, which does not parse: {error}"
                );
            }
            for (file, module) in &graph.modules {
                for specifier in module.unresolved.keys() {
                    let _ = writeln!(
                        err,
                        "sugomi map: {prefix}{file} imports {specifier}, which is no file"
                    );
                }
            }
            graph
        })
    }
}

/// The layers of the `sugomi.json` at `root`; none without the file or the section.
fn layers(root: &Path) -> Result<Option<layers::config::Layers>, String> {
    match sugomi_core::config::section(root, "layers") {
        Err(Error::Missing(_) | Error::NoSection(_)) => Ok(None),
        _ => layers::config::Layers::load(root).map(Some),
    }
}

/// The folder `path` names from `base`, both relative to the root with `/` separators.
fn folder(root: &Path, base: &str, path: &str) -> Result<String, String> {
    let mut parts: Vec<&str> = base.split('/').filter(|part| !part.is_empty()).collect();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts
                    .pop()
                    .ok_or_else(|| format!("{path} is outside the project"))?;
            }
            part => parts.push(part),
        }
    }
    let folder = parts.join("/");
    match root.join(&folder).is_dir() {
        true => Ok(folder),
        false => Err(format!("{folder} is no folder")),
    }
}

/// `modmap --print`: the diagram of one folder.
fn print(
    graphs: &mut Graphs,
    args: &[String],
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<u8, String> {
    let options = Options::from_args(args.iter().map(String::as_str))?;
    let folder = folder(graphs.root, "", &options.path)?;
    let text = graphs.draw(&folder, &options, err)?;
    let _ = out.write_all(text.as_bytes());
    Ok(0)
}

/// `modmap [<file.md>...] [--check]`: the diagrams of the Markdown files, drawn anew or checked.
fn docs(
    graphs: &mut Graphs,
    named: &[&str],
    check: bool,
    github: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<u8, String> {
    let root = graphs.root;
    let files: Vec<String> = match named.is_empty() {
        true => sugomi_core::walk::files(root)
            .iter()
            .filter(|path| path.extension().is_some_and(|extension| extension == "md"))
            .map(|path| {
                path.strip_prefix(root)
                    .expect("walked files are under the root")
                    .to_string_lossy()
                    .replace('\\', "/")
            })
            .collect(),
        false => named.iter().map(|file| file.to_string()).collect(),
    };
    // Each file drawn anew, with its diagrams: nothing is written before all are drawn.
    let mut drawn = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(root.join(&file))
            .map_err(|error| format!("cannot read {file}: {error}"))?;
        let base = file.rsplit_once('/').map_or("", |(dir, _)| dir).to_string();
        let (new, blocks) = redraw(&text, |options| {
            let folder = folder(root, &base, &options.path)?;
            graphs.draw(&folder, options, err)
        })
        .map_err(|error| format!("{file}: {error}"))?;
        if blocks.is_empty() && !named.is_empty() {
            return Err(format!("no diagram to draw: {file} has no {START}"));
        }
        drawn.push((file, new, blocks));
    }
    let total: usize = drawn.iter().map(|(.., blocks)| blocks.len()).sum();
    if total == 0 {
        if check {
            return Err(format!(
                "no diagram to check: no Markdown file here has {START}"
            ));
        }
        let text = graphs.draw("", &Options::default(), err)?;
        let _ = out.write_all(text.as_bytes());
        let _ = writeln!(
            err,
            "sugomi map: no diagram in the Markdown files here, so this is the one of the project. \
             To keep it in a file, write {START} and <!-- sugomi:map:end --> in it, on lines of \
             their own, and run sugomi map again."
        );
        return Ok(0);
    }
    let stale: Vec<(&str, usize)> = drawn
        .iter()
        .flat_map(|(file, _, blocks)| {
            blocks
                .iter()
                .filter(|block| !block.current)
                .map(move |block| (file.as_str(), block.line))
        })
        .collect();
    if stale.is_empty() {
        let _ = match total {
            1 => writeln!(out, "The diagram is up to date."),
            total => writeln!(out, "The {total} diagrams are up to date."),
        };
        return Ok(0);
    }
    if check {
        for (file, line) in &stale {
            let _ = match github {
                true => writeln!(
                    out,
                    "::error file={},line={line},title=stale diagram::{}",
                    property(file),
                    data(
                        "This diagram is not the module graph of the code: run npx sugomi \
                         map to redraw it"
                    )
                ),
                false => writeln!(out, "Stale: {file}:{line}"),
            };
        }
        let verb = match stale.len() {
            1 => "is",
            _ => "are",
        };
        let noun = match total {
            1 => "diagram",
            _ => "diagrams",
        };
        let blank = match github {
            true => "",
            false => "\n",
        };
        let _ = writeln!(
            out,
            "{blank}{} of {total} {noun} {verb} stale: run sugomi map to redraw it",
            stale.len()
        );
        return Ok(1);
    }
    for (file, new, blocks) in &drawn {
        if blocks.iter().any(|block| !block.current) {
            std::fs::write(root.join(file), new)
                .map_err(|error| format!("cannot write {file}: {error}"))?;
        }
    }
    for (file, line) in stale {
        let _ = writeln!(out, "Updated {file}:{line}");
    }
    Ok(0)
}
