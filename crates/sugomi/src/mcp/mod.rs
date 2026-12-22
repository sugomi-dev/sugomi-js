//! `sugomi mcp`: the tools of sugomi as a Model Context Protocol server, on stdio. The server's
//! instructions and each tool's description teach an agent when to use them, and each answer is
//! read from the files on disk at the call, so it follows the agent's own edits.

mod tools;

use std::io::{BufRead, Write};
use std::path::Path;

use serde_json::{Value, json};

pub const USAGE: &str = "usage: sugomi mcp [--host <dir>] | sugomi mcp --help";

const HELP: &str =
    "sugomi mcp serves the tools of sugomi to an agent, as a Model Context Protocol \
server on stdio, for the project in the current directory. The tools only read.

Claude Code:  claude mcp add sugomi -- npx sugomi mcp
Other agents: a stdio server whose command is npx sugomi mcp, started in the project

  --host <dir>  where the agent sees the project, when sugomi runs elsewhere (in a container,
                at /app): a path under it is read from the project";

/// The versions of the protocol it speaks, the latest first.
pub const PROTOCOL_VERSIONS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

/// What the agent reads when it connects: when sugomi answers better than reading files.
const INSTRUCTIONS: &str = "sugomi knows the module graph of this JavaScript or TypeScript \
project: every require() and import, CommonJS and ESM alike, resolved the way Node.js and \
TypeScript do (tsconfig paths, package.json imports and exports, the packages of a monorepo by \
their names). When the question is who uses what, prefer it to grep: grep finds text, sugomi finds \
the real imports, including require('./routes')(app), re-exports and tsconfig aliases.

When to use each tool:
- Before you change, rename or remove a file or an export: `importers` lists the files that \
import that file, so you know every caller to update.
- To understand a file before editing it: `imports` lists the files and packages it imports, and \
the imports that point to no file.
- After you edit, to know what to check and which tests to run: `affected` with the files you \
changed (or since a git ref), and tests: true for the tests only.
- Before you delete code that looks unused, or to learn why something is kept: `why` shows the \
chain of imports from an entry of the project to a file, an export or a package.
- To find dead code: `dead` lists the files, exports, types and dependencies nothing uses. It \
needs a sugomi.json; if there is none, tell the user that `sugomi dead init` creates one.
- Before you add an import, or when you create a file: `layers` says whether the layers of the \
project allow a file to import another, and why not, and with a file alone which layers it may \
import. It needs a layers section in sugomi.json; without one, tell the user that the project \
declares no layers.
- After you create or move files, and before you finish: `conventions` lists what goes against \
the conventions of the project (folders, required files, specs, export names, required calls, \
forwarding files, capabilities kept to some folders), each with its why; with paths, only those \
files. It needs a conventions section in sugomi.json.
- Before you create or move a file: `describe` lists the rules that apply to its path (which need not exist yet), with what each asks, its why and the decision it keeps; `scaffold` says the shape the new file must have (its exports, the spec beside it, the calls it must make). Follow them; if a rule seems wrong for what the user asked, ask the user before you write against it or change sugomi.json.
- Before you write a file, or after: `check` with the file (and its new text, if not written yet) lists what the write breaks.
- Before you move or rename a file or a folder: `impact` says which rules would start and stop applying, which imports would newly cross a boundary, and what would need rewriting. Ask the user to run `sugomi impact <path> --to <path> --apply` to carry it out.
- When a rule or a choice of the codebase puzzles you: `decisions` lists the architecture decisions, what each chose and rejected, and the rules that keep them.
- When the code reads a new environment variable: `env` lists the variables the code reads that \
.env.example does not document, and the documented ones nothing reads.
- Before you add a dependency: `licenses` lists the dependencies whose license the project \
forbids or does not allow; with list, every dependency and its license.
- For an overview of how a folder is organized: `map` draws its module graph as a Mermaid \
flowchart.
- Before a refactor across folders: `metrics` says how coupled each module is (who imports it, \
what it imports, its instability), so you know which ones many files depend on.
- Before you change code you do not know: `hotspots` lists the files that change most and are \
the most complex, where a change needs the most care.
- Before you finish a change: `diff` says what it did to the module graph since the branch it \
will merge into: imports added and removed, new loops, new findings, more unstable modules.

Paths are relative to the root of the project, with / separators, such as src/db.js. Every \
answer is read from the files on disk when you call, so it includes your latest edits. No tool \
writes anything.";

/// Runs `sugomi mcp <args>` in `root`, serving on stdin and stdout; its exit code.
pub fn run(args: &[String], root: &Path, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    match args {
        [] | [_, _] if args.first().is_none_or(|flag| flag == "--host") => {
            let host = args.get(1).map(Path::new);
            serve(root, host, &mut std::io::stdin().lock(), out);
            0
        }
        [arg] if arg == "--help" => {
            let _ = writeln!(out, "{HELP}\n\n{USAGE}");
            0
        }
        _ => {
            let _ = writeln!(err, "{USAGE}");
            2
        }
    }
}

/// Answers the JSON-RPC messages of `input`, one a line, on `output`, until `input` ends. With
/// `host`, where the agent sees the project, a path under it names the file of the project.
pub fn serve(root: &Path, host: Option<&Path>, input: &mut dyn BufRead, output: &mut dyn Write) {
    for line in input.lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let response = match serde_json::from_str::<Value>(&line) {
            Err(error) => Some(failure(&Value::Null, -32700, &format!("not JSON: {error}"))),
            Ok(mut message) => {
                if let Some(host) = host {
                    from_host(host, &mut message["params"]["arguments"]);
                }
                answer(root, &message)
            }
        };
        if let Some(response) = response {
            let _ = writeln!(output, "{response}");
            let _ = output.flush();
        }
    }
}

/// The string arguments that name a path under `host`, as paths from the root of the project.
fn from_host(host: &Path, arguments: &mut Value) {
    for value in arguments
        .as_object_mut()
        .into_iter()
        .flat_map(|map| map.values_mut())
    {
        let inside = (value.as_str()).and_then(|path| Path::new(path).strip_prefix(host).ok());
        if let Some(inside) = inside {
            *value = Value::String(inside.to_string_lossy().replace('\\', "/"));
        }
    }
}

/// The response to one message: none for a notification or a response.
fn answer(root: &Path, message: &Value) -> Option<Value> {
    let Some(object) = message.as_object() else {
        return Some(failure(&Value::Null, -32600, "a message is a JSON object"));
    };
    let id = object.get("id")?;
    let method = object.get("method")?.as_str().unwrap_or_default();
    let params = object.get("params").cloned().unwrap_or(json!({}));
    let result = match method {
        "initialize" => Ok(initialize(&params)),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({"tools": tools::list()})),
        "tools/call" => tools::call(root, &params).map_err(|message| (-32602, message)),
        _ => Err((-32601, format!("no method {method}"))),
    };
    Some(match result {
        Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
        Err((code, message)) => failure(id, code, &message),
    })
}

/// The answer to `initialize`: the version the client asked for when it is known, the latest
/// otherwise.
fn initialize(params: &Value) -> Value {
    let asked = params["protocolVersion"].as_str().unwrap_or_default();
    let version = PROTOCOL_VERSIONS
        .iter()
        .find(|version| **version == asked)
        .unwrap_or(&PROTOCOL_VERSIONS[0]);
    json!({
        "protocolVersion": version,
        "capabilities": {"tools": {}},
        "serverInfo": {"name": "sugomi", "version": env!("CARGO_PKG_VERSION")},
        "instructions": INSTRUCTIONS,
    })
}

/// A JSON-RPC error.
fn failure(id: &Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}
