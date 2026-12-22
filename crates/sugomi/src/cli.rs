//! `sugomi <command> [<args>...]`, `sugomi --help` and `sugomi --version`.

use std::io::Write;
use std::path::Path;

pub const USAGE: &str = "usage: sugomi <command> [<args>...] | sugomi --help | sugomi --version";

const HELP: &str = "sugomi reads the module graph of a JavaScript or TypeScript project: every \
require() and import, CommonJS and ESM alike, resolved as Node.js and TypeScript do.

Commands:
  affected  the files and tests a change reaches through the imports
  agent-guide  every rule, as a digest for an agent's context
  baseline  accept the findings of now, so that the checks fail only on what is new
  check     every rule of layers and conventions, over the project or one file
  conventions  the structure, names, specs and calls the project's conventions ask for
  dead      the files, exports, types and dependencies nothing uses (prunr)
  decisions the architecture decisions of sugomi.json, and the rules that keep them
  describe  the rules that apply to a path, and what each asks of it
  diff      what a branch changed in the module graph: imports, loops, findings, instability
  doctor    whether the config of sugomi.json means what you think, and whether its rules bite
  env       the environment variables the code reads and .env.example does not document
  explain   what a rule or a decision is for, what it governs and what it finds
  hook      what an agent's hooks run (claude-code, gemini, codex, cursor)
  hooks     install the hooks of an agent that keep the rules (--claude-code, --gemini, ...)
  hotspots  the files that change most and are the most complex, from git
  impact    what moving a file or a folder would change, and the move itself (--apply)
  init      sugomi.json from the config of another tool (--from archwarden)
  layers    the imports that go against the layers the project declares
  licenses  the licenses of the dependencies that the project forbids, or does not allow
  map       the module graph, as a Mermaid diagram kept in the docs
  mcp       these commands as tools for an agent, an MCP server on stdio
  metrics   the coupling of each module: who imports it, what it imports, how unstable it is
  orphans   where the importers of each folder come from: its module, outside it, or nobody
  scaffold  the shape a new file at a path must have
  schema    the JSON Schema of sugomi.json, the config of the commands

Run sugomi <command> --help for the options of a command.";

/// Runs `sugomi <args>` in `root`; the exit code of the command, or 2 when there is none.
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
        [arg] if arg == "--version" => {
            let _ = writeln!(out, "sugomi {}", env!("CARGO_PKG_VERSION"));
            0
        }
        [command, args @ ..] if command == "affected" => crate::affected::run(args, root, out, err),
        [command, args @ ..] if command == "conventions" => {
            conventions::cli::run(args, root, out, err)
        }
        [command, args @ ..] if command == "dead" => prunr::cli::run(&dead(args), root, out, err),
        [command, args @ ..] if command == "decisions" => {
            crate::decisions::run(args, root, out, err)
        }
        [command, args @ ..] if command == "doctor" => crate::doctor::run(args, root, out, err),
        [command, args @ ..] if command == "explain" => crate::explain::run(args, root, out, err),
        [command, args @ ..] if command == "check" => {
            crate::check::run(args, root, &mut std::io::stdin(), out, err)
        }
        [command, args @ ..] if command == "hook" => {
            let harness = args
                .first()
                .and_then(|name| crate::hook::Harness::named(name));
            let project_dir =
                (harness.and_then(crate::hook::Harness::project_dir)).and_then(std::env::var_os);
            let root = crate::hook::project_root(root, project_dir.as_deref());
            crate::hook::run(args, &root, &mut std::io::stdin(), out, err)
        }
        [command, args @ ..] if command == "hooks" => crate::hook::hooks(args, root, out, err),
        [command, args @ ..] if command == "describe" => {
            crate::describe::describe(args, root, out, err)
        }
        [command, args @ ..] if command == "scaffold" => {
            crate::describe::scaffold(args, root, out, err)
        }
        [command, args @ ..] if command == "agent-guide" => {
            crate::describe::guide(args, root, out, err)
        }
        [command, args @ ..] if command == "baseline" => crate::baseline::run(args, root, out, err),
        [command, args @ ..] if command == "impact" => crate::impact::run(args, root, out, err),
        [command, args @ ..] if command == "orphans" => crate::orphans::run(args, root, out, err),
        [command, args @ ..] if command == "init" => crate::init::run(args, root, out, err),
        [command, args @ ..] if command == "env" => envdrift::cli::run(args, root, color, out, err),
        [command, args @ ..] if command == "layers" => layers::cli::run(args, root, out, err),
        [command, args @ ..] if command == "licenses" => crate::licenses::run(args, root, out, err),
        [command, args @ ..] if command == "map" => modmap::cli::run(args, root, out, err),
        [command, args @ ..] if command == "metrics" => crate::metrics::run(args, root, out, err),
        [command, args @ ..] if command == "hotspots" => crate::hotspots::run(args, root, out, err),
        [command, args @ ..] if command == "diff" => crate::diff::run(args, root, out, err),
        [command, args @ ..] if command == "mcp" => crate::mcp::run(args, root, out, err),
        [command] if command == "schema" => {
            let _ = out.write_all(crate::schema::json_schema().as_bytes());
            0
        }
        [command, _, ..] if command == "schema" => {
            let _ = writeln!(err, "usage: sugomi schema");
            2
        }
        [command, ..] if !command.starts_with("--") => {
            let _ = writeln!(err, "sugomi: no command {command}\n{USAGE}");
            2
        }
        _ => {
            let _ = writeln!(err, "{USAGE}");
            2
        }
    }
}

/// The arguments of prunr for `sugomi dead <args>`: its check, when they name no other command.
fn dead(args: &[String]) -> Vec<String> {
    const COMMANDS: &[&str] = &["check", "fix", "why", "baseline", "init", "lsp"];
    match args.first() {
        Some(command) if COMMANDS.contains(&command.as_str()) => args.to_vec(),
        _ => std::iter::once("check".to_string())
            .chain(args.iter().cloned())
            .collect(),
    }
}
