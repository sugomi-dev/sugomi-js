//! The tools of `sugomi mcp`: what each one is for, and its call to the module graph or to the
//! command that answers it.

use std::path::Path;

use serde_json::{Value, json};
use sugomi_core::graph::Graph;

/// The answer of a tool: its text, or the error that tells the agent how to call it right.
type Answer = Result<String, String>;

const FILE: &str = "The path of a source from the root of the project, such as src/db.js.";

/// The tools, as `tools/list` gives them.
pub fn list() -> Value {
    let file = json!({"type": "object", "properties": {"file": {"type": "string", "description": FILE}}, "required": ["file"]});
    let path = json!({"type": "object", "properties": {"path": {"type": "string", "description": "A path from the root of the project, such as src/users/user.service.ts; it need not exist."}}, "required": ["path"]});
    let tools = [
        (
            "importers",
            "The files that import a file, directly, and whether only for its types. Use it \
             before you change, rename or remove a file or one of its exports, to find every \
             caller to update. It follows require() and import as Node.js and TypeScript \
             resolve them, which grep cannot.",
            file.clone(),
        ),
        (
            "imports",
            "What a file imports: the files of the project (and whether only for their types), \
             the packages, and the imports that point to no file. Use it to understand a file \
             before you edit it, or to find a broken import.",
            file,
        ),
        (
            "affected",
            "The files a change reaches: the changed files and every file that imports one of \
             them, directly or through others. Use it after you edit, with the files you \
             changed, to know what to check; with tests: true it lists only the tests to run. \
             unknown lists the changed files that are no source, whose dependents are not \
             followed.",
            json!({"type": "object", "properties": {
                "files": {"type": "array", "items": {"type": "string"}, "description": "The changed files, from the root of the project."},
                "since": {"type": "string", "description": "A git ref, such as main: the files changed since it are added."},
                "tests": {"type": "boolean", "description": "Only the test files."},
            }}),
        ),
        (
            "why",
            "Why a file, an export or a package is used: the chain of imports from an entry of \
             the project to it, or who uses an export. Use it before you delete code that looks \
             unused, and when dead reports something you think is used. Needs a sugomi.json.",
            json!({"type": "object", "properties": {
                "target": {"type": "string", "description": "A file (src/db.js), an export (src/db.js:connect) or a package (lodash)."},
            }, "required": ["target"]}),
        ),
        (
            "dead",
            "The dead code of the project: files, exports, types and dependencies nothing uses, \
             with undeclared dependencies and circular imports. Use it to clean up, or after a \
             refactor to find what it left unused; check a finding with why before you delete \
             it. Needs a sugomi.json, which `sugomi dead init` creates.",
            json!({"type": "object", "properties": {
                "production": {"type": "boolean", "description": "Only what concerns production: what production code does not reach, scripts and unused devDependencies are left out."},
            }}),
        ),
        (
            "layers",
            "The layers of the project, as the layers section of sugomi.json declares them. Use \
             it before you add an import, with from and to, to know whether the layers allow \
             it and why not; from may be a file you are about to create. With from alone it \
             says the layer of a file, the layers it may import and the rules that apply to it \
             (forbid, allow, reaching, cycles); without arguments it lists the findings of \
             sugomi layers. A file in no layer is not checked against the order.",
            json!({"type": "object", "properties": {
                "from": {"type": "string", "description": "The file that imports, from the root of the project; it may not exist yet."},
                "to": {"type": "string", "description": "The file it would import, from the root of the project."},
            }}),
        ),
        (
            "conventions",
            "The conventions of the project that are not about imports, as the conventions \
             section of sugomi.json declares them: the folders and files a directory may and \
             must hold, the spec each unit needs, the name each file exports, the calls it \
             must make, files that only forward another, and capabilities kept to some \
             folders. Use it after you create, rename or move files, with the paths you \
             touched, to see what breaks a convention and why.",
            json!({"type": "object", "properties": {
                "paths": {"type": "array", "items": {"type": "string"}, "description": "Only the findings in these files or globs, from the root of the project."},
            }}),
        ),
        (
            "describe",
            "The rules of sugomi.json that apply to a path, which need not exist yet: what \
             each asks of it, why, and the architecture decision it keeps; for layers, the \
             layer of the path and the layers it may import. Use it before you create or move \
             a file, and follow what it says.",
            path.clone(),
        ),
        (
            "scaffold",
            "The shape a new file at a path must have: what the rules would tell an empty file \
             there (the exports it needs, the spec beside it, the calls it must make, a name \
             its folder does not allow), and the imports it may not have. Use it before you \
             write a new file.",
            path,
        ),
        (
            "check",
            "Every rule of sugomi.json, layers and conventions, over the project or one file. \
             With file and text, the file is checked as text would leave it, before you write \
             it: what a pre-write hook asks. Use it to see whether a write keeps the rules.",
            json!({"type": "object", "properties": {
                "file": {"type": "string", "description": FILE},
                "text": {"type": "string", "description": "The text the file would have; by default the file on disk."},
            }}),
        ),
        (
            "impact",
            "What moving a file, a folder or the folders a glob matches would change: the rules \
             that would start and stop applying, the files that import it and which imports \
             would newly cross a boundary, the imports to rewrite, and the files importing a \
             module named only at runtime. Use it before you move or rename a file; to carry \
             the move out, ask the user to run `sugomi impact <path> --to <path> --apply`.",
            json!({"type": "object", "properties": {
                "path": {"type": "string", "description": "A file, a folder or a glob of folders, from the root of the project."},
                "to": {"type": "string", "description": "Where it goes: a path from the root, or for a folder a step that starts with `.` (`../calcs`)."},
            }, "required": ["path", "to"]}),
        ),
        (
            "decisions",
            "The architecture decisions of sugomi.json: what each chose, why, what it \
             rejected and why not, and the rules that keep it. With id, one decision in full. \
             Use it when a rule or a choice of the codebase puzzles you, before you argue \
             with it.",
            json!({"type": "object", "properties": {
                "id": {"type": "string", "description": "The id of one decision, such as ADR-1."},
            }}),
        ),
        (
            "env",
            "The environment variables the code reads that .env.example does not document \
             (missing, with where each is read), and the documented ones nothing reads \
             (orphans). Use it when you add or remove a process.env read.",
            json!({"type": "object", "properties": {
                "example": {"type": "string", "description": "The file that documents them, from the root (default .env.example, .env.sample or .env.template)."},
            }}),
        ),
        (
            "licenses",
            "The dependencies whose license the licenses section of sugomi.json forbids or does \
             not allow, and the ones not installed; with list, every dependency and its \
             license. Use it before you add a dependency, to see what the project accepts.",
            json!({"type": "object", "properties": {
                "list": {"type": "boolean", "description": "List every dependency with its license instead of checking them."},
            }}),
        ),
        (
            "map",
            "The module graph of the project or of a folder, as a Mermaid flowchart (or a \
             Graphviz digraph): its folders, and the imports between them. Use it for an \
             overview of how code is organized before a change that crosses folders, and with \
             focus or reaches for the neighbors of a file or what depends on it.",
            json!({"type": "object", "properties": {
                "folder": {"type": "string", "description": "The folder to draw, from the root (default the whole project)."},
                "depth": {"type": "integer", "minimum": 1, "description": "How many levels of folders to draw."},
                "focus": {"type": "array", "items": {"type": "string"}, "description": "Only these files or folders and the files they import or are imported by."},
                "reaches": {"type": "array", "items": {"type": "string"}, "description": "Only the files from which these files or folders are reached through imports, and them."},
                "format": {"type": "string", "enum": ["mermaid", "dot"], "description": "mermaid (default) or dot, a Graphviz digraph."},
            }}),
        ),
        (
            "metrics",
            "The coupling of each module, a file or with depth a folder: Ca, the files outside \
             it that import it; Ce, the files outside it that it imports; and its instability, \
             Ce / (Ca + Ce). Packages do not count. Use it to find the modules that many depend \
             on (low instability: change them with care) before you refactor across folders.",
            json!({"type": "object", "properties": {
                "folder": {"type": "string", "description": "Only the modules under this folder, from the root (default the whole project)."},
                "depth": {"type": "integer", "minimum": 1, "description": "A module per folder this many levels below folder (default a module per file)."},
                "sort": {"type": "string", "enum": ["ca", "ce", "i"], "description": "The column to sort by, largest first (default i, the instability)."},
            }}),
        ),
        (
            "hotspots",
            "The source files that change most and are the most complex: the commits since a \
             date that touch each (from git), its complexity (1 and a branch for each if, loop, \
             case, catch, ternary and logical operator), and their product, the score. Use it \
             before you change code you do not know, to see where a change is likely and risky.",
            json!({"type": "object", "properties": {
                "folder": {"type": "string", "description": "Only the files under this folder, from the root (default the whole project)."},
                "since": {"type": "string", "description": "The commits since a date git reads (default 6 months ago)."},
                "top": {"type": "integer", "minimum": 1, "description": "Only the first files (default 10)."},
            }}),
        ),
        (
            "diff",
            "What the working tree changed in the module graph since a git ref: the imports \
             added and removed, the new import loops, the new findings of the rules, and the \
             modules that became more unstable. Use it before you finish a change, to see what \
             it does to the architecture as a reviewer of the pull request will.",
            json!({"type": "object", "required": ["since"], "properties": {
                "since": {"type": "string", "description": "The git ref to compare with: the branch the change will merge into, such as main."},
                "depth": {"type": "integer", "minimum": 1, "description": "A module per folder this many levels down (default a module per file)."},
            }}),
        ),
    ];
    tools
        .into_iter()
        .map(|(name, description, schema)| {
            json!({
                "name": name,
                "description": description,
                "inputSchema": schema,
                "annotations": {"readOnlyHint": true},
            })
        })
        .collect()
}

/// The result of `tools/call`, or the message of a protocol error when there is no such tool.
pub fn call(root: &Path, params: &Value) -> Result<Value, String> {
    let name = params["name"].as_str().unwrap_or_default();
    let arguments = &params["arguments"];
    let answer = match name {
        "importers" => importers(root, arguments),
        "imports" => imports(root, arguments),
        "affected" => affected(root, arguments),
        "why" => why(root, arguments),
        "dead" => dead(root, arguments),
        "layers" => layers(root, arguments),
        "conventions" => conventions(root, arguments),
        "describe" => described(root, arguments, crate::describe::describe),
        "scaffold" => described(root, arguments, crate::describe::scaffold),
        "check" => check(root, arguments),
        "impact" => impact(root, arguments),
        "decisions" => decisions(root, arguments),
        "env" => env(root, arguments),
        "licenses" => licenses(root, arguments),
        "map" => map(root, arguments),
        "metrics" => metrics(root, arguments),
        "hotspots" => hotspots(root, arguments),
        "diff" => diff(root, arguments),
        _ => return Err(format!("no tool {name}")),
    };
    let (text, error) = match answer {
        Ok(text) => (text, false),
        Err(text) => (text, true),
    };
    Ok(json!({"content": [{"type": "text", "text": text}], "isError": error}))
}

/// A path as the agent wrote it, as the graph names it.
fn normalize(path: &str) -> String {
    let path = path.replace('\\', "/");
    path.strip_prefix("./").unwrap_or(&path).to_string()
}

/// The file the arguments name, and the graph it is a source of.
fn source(root: &Path, arguments: &Value) -> Result<(String, Graph), String> {
    let file = arguments["file"]
        .as_str()
        .ok_or("file: a path from the root of the project is needed")?;
    let file = normalize(file);
    let graph = Graph::load(root);
    match graph.modules.contains_key(&file) {
        true => Ok((file, graph)),
        false => Err(format!(
            "{file} is no JavaScript or TypeScript source of the project. Name a file by its \
             path from the root of the project, such as src/index.js."
        )),
    }
}

fn importers(root: &Path, arguments: &Value) -> Answer {
    let (file, graph) = source(root, arguments)?;
    let importers: Vec<Value> = graph
        .modules
        .iter()
        .filter_map(|(importer, module)| {
            let types = module.imports.get(&file)?;
            Some(json!({"file": importer, "typesOnly": types}))
        })
        .collect();
    Ok(json!({"file": file, "importers": importers}).to_string())
}

fn imports(root: &Path, arguments: &Value) -> Answer {
    let (file, graph) = source(root, arguments)?;
    let module = &graph.modules[&file];
    let imports: Vec<Value> = module
        .imports
        .iter()
        .map(|(imported, types)| json!({"file": imported, "typesOnly": types}))
        .collect();
    Ok(json!({
        "file": file,
        "imports": imports,
        "packages": module.packages,
        "unresolved": module.unresolved.keys().collect::<Vec<_>>(),
    })
    .to_string())
}

fn affected(root: &Path, arguments: &Value) -> Answer {
    let mut args: Vec<String> = arguments["files"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(normalize)
        .collect();
    if let Some(since) = arguments["since"].as_str() {
        // A ref is passed to git, where one that starts with - would be an option.
        if since.starts_with('-') {
            return Err("since: a git ref does not start with -".into());
        }
        args.extend(["--since".to_string(), since.to_string()]);
    }
    if args.is_empty() {
        return Err("files or since: name the changed files, or a git ref".into());
    }
    if arguments["tests"].as_bool() == Some(true) {
        args.push("--tests".into());
    }
    args.push("--json".into());
    command(&mut |out, err| crate::affected::run(&args, root, out, err))
}

fn why(root: &Path, arguments: &Value) -> Answer {
    let target = arguments["target"]
        .as_str()
        .ok_or("target: a file, file:export or package is needed")?;
    let args = ["why".to_string(), normalize(target)];
    command(&mut |out, err| prunr::cli::run(&args, root, out, err))
}

fn dead(root: &Path, arguments: &Value) -> Answer {
    let mut args = vec!["check".to_string(), "--json".to_string()];
    if arguments["production"].as_bool() == Some(true) {
        args.push("--production".into());
    }
    command(&mut |out, err| prunr::cli::run(&args, root, out, err))
}

fn layers(root: &Path, arguments: &Value) -> Answer {
    let from = arguments["from"].as_str().map(normalize);
    let to = arguments["to"].as_str().map(normalize);
    if from.is_none() && to.is_none() {
        let args = ["--json".to_string()];
        return command(&mut |out, err| layers::cli::run(&args, root, out, err));
    }
    let from = from.ok_or("from: the file that would import `to` is needed")?;
    let layers = layers::config::Layers::load(root)?;
    let Some(to) = to else {
        let allowance = layers::check::allowance(&layers, &from);
        let rules: Vec<Value> = allowance
            .rules
            .iter()
            .map(|applying| {
                let rule = applying.rule;
                let mut rule_json =
                    json!({"id": rule.id, "kind": applying.kind, "paths": applying.paths});
                if let Some(why) = &rule.why {
                    rule_json["why"] = json!(why);
                }
                if let Some(decision) = &rule.decision {
                    rule_json["decision"] = json!(decision);
                }
                rule_json
            })
            .collect();
        return Ok(json!({
            "file": from,
            "layer": allowance.layer,
            "mayImport": allowance.may_import,
            "rules": rules,
        })
        .to_string());
    };
    let layer = |file: &str| layers::check::layer(&layers, file).map(|(_, layer)| layer);
    let mut verdict = json!({
        "from": from,
        "to": to,
        "allowed": true,
        "fromLayer": layer(&from),
        "toLayer": layer(&to),
    });
    if let Some((rule, why)) = layers::check::verdict(&layers, &from, &to) {
        verdict["allowed"] = json!(false);
        verdict["rule"] = json!(rule);
        verdict["why"] = json!(why);
    }
    Ok(verdict.to_string())
}

fn conventions(root: &Path, arguments: &Value) -> Answer {
    let mut args = vec!["--json".to_string()];
    for path in arguments["paths"].as_array().into_iter().flatten() {
        if let Some(path) = path.as_str() {
            args.extend(["--paths".to_string(), normalize(path)]);
        }
    }
    command(&mut |out, err| conventions::cli::run(&args, root, out, err))
}

/// A command of a path, such as describe and scaffold, as JSON.
type PathCommand = fn(&[String], &Path, &mut dyn std::io::Write, &mut dyn std::io::Write) -> u8;

fn described(root: &Path, arguments: &Value, run: PathCommand) -> Answer {
    let path = arguments["path"]
        .as_str()
        .ok_or("path: a path from the root of the project is needed")?;
    let args = [normalize(path), "--json".to_string()];
    command(&mut |out, err| run(&args, root, out, err))
}

fn check(root: &Path, arguments: &Value) -> Answer {
    let mut args = vec!["--json".to_string()];
    if let Some(file) = arguments["file"].as_str() {
        args.extend(["--file".to_string(), normalize(file)]);
    }
    let text = arguments["text"].as_str();
    if text.is_some() {
        args.push("--stdin".to_string());
    }
    let mut input = text.unwrap_or_default().as_bytes();
    command(&mut |out, err| crate::check::run(&args, root, &mut input, out, err))
}

fn impact(root: &Path, arguments: &Value) -> Answer {
    let (Some(path), Some(to)) = (arguments["path"].as_str(), arguments["to"].as_str()) else {
        return Err("path and to: paths from the root of the project are needed".into());
    };
    let args = [
        normalize(path),
        "--to".into(),
        normalize(to),
        "--json".into(),
    ];
    command(&mut |out, err| crate::impact::run(&args, root, out, err))
}

fn decisions(root: &Path, arguments: &Value) -> Answer {
    let mut args = vec!["--json".to_string()];
    if let Some(id) = arguments["id"].as_str() {
        args.insert(0, id.to_string());
    }
    command(&mut |out, err| crate::decisions::run(&args, root, out, err))
}

fn env(root: &Path, arguments: &Value) -> Answer {
    let mut args = vec!["--json".to_string()];
    if let Some(example) = arguments["example"].as_str() {
        args.extend(["--example".to_string(), normalize(example)]);
    }
    command(&mut |out, err| envdrift::cli::run(&args, root, false, out, err))
}

fn licenses(root: &Path, arguments: &Value) -> Answer {
    let mut args = vec!["--json".to_string()];
    if arguments["list"].as_bool() == Some(true) {
        args.insert(0, "--list".to_string());
    }
    command(&mut |out, err| crate::licenses::run(&args, root, out, err))
}

fn map(root: &Path, arguments: &Value) -> Answer {
    let mut args = vec!["--print".to_string()];
    if let Some(folder) = arguments["folder"].as_str() {
        args.push(normalize(folder));
    }
    if let Some(depth) = arguments["depth"].as_u64() {
        args.extend(["--depth".to_string(), depth.to_string()]);
    }
    for flag in ["focus", "reaches"] {
        for path in arguments[flag].as_array().into_iter().flatten() {
            let path = path.as_str().map(normalize).unwrap_or_default();
            args.extend([format!("--{flag}"), path]);
        }
    }
    if let Some(format) = arguments["format"].as_str() {
        args.extend(["--format".to_string(), format.to_string()]);
    }
    command(&mut |out, err| modmap::cli::run(&args, root, out, err))
}

fn metrics(root: &Path, arguments: &Value) -> Answer {
    let mut args = vec!["--json".to_string()];
    if let Some(folder) = arguments["folder"].as_str() {
        args.push(normalize(folder));
    }
    if let Some(depth) = arguments["depth"].as_u64() {
        args.extend(["--depth".to_string(), depth.to_string()]);
    }
    if let Some(sort) = arguments["sort"].as_str() {
        args.extend(["--sort".to_string(), sort.to_string()]);
    }
    command(&mut |out, err| crate::metrics::run(&args, root, out, err))
}

fn hotspots(root: &Path, arguments: &Value) -> Answer {
    let mut args = vec!["--json".to_string()];
    if let Some(folder) = arguments["folder"].as_str() {
        args.push(normalize(folder));
    }
    if let Some(since) = arguments["since"].as_str() {
        args.extend(["--since".to_string(), since.to_string()]);
    }
    if let Some(top) = arguments["top"].as_u64() {
        args.extend(["--top".to_string(), top.to_string()]);
    }
    command(&mut |out, err| crate::hotspots::run(&args, root, out, err))
}

fn diff(root: &Path, arguments: &Value) -> Answer {
    let since = arguments["since"]
        .as_str()
        .ok_or("since: a git ref is needed")?;
    let mut args = vec![
        "--json".to_string(),
        "--since".to_string(),
        since.to_string(),
    ];
    if let Some(depth) = arguments["depth"].as_u64() {
        args.extend(["--depth".to_string(), depth.to_string()]);
    }
    command(&mut |out, err| crate::diff::run(&args, root, out, err))
}

/// What a command printed: its output, with JSON made compact to spare the agent's context, or
/// what it printed on stderr when it could not run (exit code 2).
fn command(run: &mut dyn FnMut(&mut Vec<u8>, &mut Vec<u8>) -> u8) -> Answer {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run(&mut out, &mut err);
    let out = String::from_utf8_lossy(&out);
    match code {
        2 => Err(String::from_utf8_lossy(&err).trim_end().to_string()),
        _ => Ok(match serde_json::from_str::<Value>(&out) {
            Ok(json) => json.to_string(),
            Err(_) => out.trim_end().to_string(),
        }),
    }
}
