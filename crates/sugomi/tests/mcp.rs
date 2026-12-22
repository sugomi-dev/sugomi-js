//! `sugomi mcp`: the tools of sugomi as a Model Context Protocol server, on stdio.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::{Value, json};

/// The responses of the server in `root` to `messages`, one JSON-RPC message a line.
fn serve(root: &Path, messages: &[Value]) -> Vec<Value> {
    let input: String = messages.iter().map(|m| format!("{m}\n")).collect();
    let mut output = Vec::new();
    sugomi::mcp::serve(root, None, &mut input.as_bytes(), &mut output);
    String::from_utf8(output)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

/// The response of the server in `root` to one request.
fn request(root: &Path, method: &str, params: Value) -> Value {
    let responses = serve(
        root,
        &[json!({"jsonrpc": "2.0", "id": 7, "method": method, "params": params})],
    );
    assert_eq!(responses.len(), 1, "{responses:?}");
    assert_eq!(responses[0]["id"], 7);
    assert_eq!(responses[0]["jsonrpc"], "2.0");
    responses[0].clone()
}

/// The result of calling the tool `name` with `arguments`: its text, and whether it is an error.
fn call(root: &Path, name: &str, arguments: Value) -> (String, bool) {
    let response = request(
        root,
        "tools/call",
        json!({"name": name, "arguments": arguments}),
    );
    let result = &response["result"];
    let content = result["content"].as_array().unwrap();
    assert_eq!(content.len(), 1, "{result}");
    assert_eq!(content[0]["type"], "text");
    (
        content[0]["text"].as_str().unwrap().to_string(),
        result["isError"].as_bool().unwrap_or(false),
    )
}

/// A small CommonJS and TypeScript project, with a sugomi.json and a .env.example.
fn project() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (path, source) in [
        (
            "package.json",
            r#"{ "name": "app", "dependencies": { "lodash": "1" }, "devDependencies": { "chai": "1" } }"#,
        ),
        (
            "sugomi.json",
            r#"{ "dead": { "entries": { "production": ["src/index.js"] } } }"#,
        ),
        (".env.example", "DATABASE_URL=\nLEGACY_KEY=\n"),
        (
            "src/index.js",
            "const db = require('./db');\nrequire('lodash');\nrequire('./gone');\n\
             module.exports = db;\n",
        ),
        (
            "src/db.js",
            "module.exports = { url: process.env.DATABASE_URL };\n",
        ),
        ("src/orphan.js", "module.exports = 1;\n"),
        ("src/types.ts", "export type Id = number;\n"),
        (
            "src/user.ts",
            "import type { Id } from './types';\nexport const id: Id = 1;\n",
        ),
        ("test/db.test.js", "require('../src/db');\n"),
    ] {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, source).unwrap();
    }
    dir
}

#[test]
fn initialize_agrees_on_a_version_and_teaches_the_agent_when_to_use_sugomi() {
    let dir = project();
    let response = request(
        dir.path(),
        "initialize",
        json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}}),
    );
    let result = &response["result"];
    assert_eq!(result["protocolVersion"], "2025-06-18");
    assert_eq!(result["serverInfo"]["name"], "sugomi");
    assert_eq!(result["serverInfo"]["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(result["capabilities"], json!({"tools": {}}));
    let instructions = result["instructions"].as_str().unwrap();
    for tool in [
        "importers",
        "imports",
        "affected",
        "why",
        "dead",
        "layers",
        "conventions",
        "env",
        "licenses",
        "map",
        "metrics",
        "hotspots",
        "diff",
    ] {
        assert!(
            instructions.contains(&format!("`{tool}`")),
            "{tool}: {instructions}"
        );
    }
    assert!(instructions.contains("grep"), "{instructions}");

    // A version it does not know is answered with the latest it does.
    let response = request(
        dir.path(),
        "initialize",
        json!({"protocolVersion": "1999-01-01", "capabilities": {}, "clientInfo": {"name": "t", "version": "1"}}),
    );
    assert_eq!(
        response["result"]["protocolVersion"],
        sugomi::mcp::PROTOCOL_VERSIONS[0]
    );
}

#[test]
fn notifications_get_no_answer_and_wrong_messages_get_a_json_rpc_error() {
    let dir = project();
    let responses = serve(
        dir.path(),
        &[
            json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
            json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}),
            json!({"jsonrpc": "2.0", "id": "two", "method": "resources/list"}),
            json!([1, 2]),
        ],
    );
    assert_eq!(
        responses,
        [
            json!({"jsonrpc": "2.0", "id": 1, "result": {}}),
            json!({"jsonrpc": "2.0", "id": "two", "error": {"code": -32601, "message": "no method resources/list"}}),
            json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32600, "message": "a message is a JSON object"}}),
        ]
    );
    let mut output = Vec::new();
    sugomi::mcp::serve(
        dir.path(),
        None,
        &mut "not json\n\n".as_bytes(),
        &mut output,
    );
    let response: Value = serde_json::from_slice(&output).unwrap();
    assert_eq!(response["error"]["code"], -32700);
    assert_eq!(response["id"], Value::Null);
}

#[test]
fn every_tool_says_when_to_use_it_takes_an_object_and_only_reads() {
    let dir = project();
    let response = request(dir.path(), "tools/list", json!({}));
    let tools = response["result"]["tools"].as_array().unwrap();
    let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
    assert_eq!(
        names,
        [
            "importers",
            "imports",
            "affected",
            "why",
            "dead",
            "layers",
            "conventions",
            "describe",
            "scaffold",
            "check",
            "impact",
            "decisions",
            "env",
            "licenses",
            "map",
            "metrics",
            "hotspots",
            "diff"
        ]
    );
    for tool in tools {
        let description = tool["description"].as_str().unwrap();
        assert!(description.contains("Use "), "{description}");
        assert_eq!(tool["inputSchema"]["type"], "object", "{tool}");
        assert_eq!(tool["annotations"]["readOnlyHint"], true, "{tool}");
    }
}

#[test]
fn importers_and_imports_are_the_edges_of_a_file() {
    let dir = project();
    let (text, error) = call(dir.path(), "importers", json!({"file": "./src/db.js"}));
    assert!(!error);
    assert_eq!(
        serde_json::from_str::<Value>(&text).unwrap(),
        json!({"file": "src/db.js", "importers": [
            {"file": "src/index.js", "typesOnly": false},
            {"file": "test/db.test.js", "typesOnly": false},
        ]})
    );
    let (text, _) = call(dir.path(), "importers", json!({"file": "src\\types.ts"}));
    assert_eq!(
        serde_json::from_str::<Value>(&text).unwrap()["importers"],
        json!([{"file": "src/user.ts", "typesOnly": true}])
    );
    let (text, error) = call(dir.path(), "imports", json!({"file": "src/index.js"}));
    assert!(!error);
    assert_eq!(
        serde_json::from_str::<Value>(&text).unwrap(),
        json!({
            "file": "src/index.js",
            "imports": [{"file": "src/db.js", "typesOnly": false}],
            "packages": ["lodash"],
            "unresolved": ["./gone"],
        })
    );
}

#[test]
fn a_file_that_is_no_source_says_how_to_name_one() {
    let dir = project();
    for tool in ["importers", "imports"] {
        let (text, error) = call(dir.path(), tool, json!({"file": "src/nope.js"}));
        assert!(error);
        assert_eq!(
            text,
            "src/nope.js is no JavaScript or TypeScript source of the project. Name a file by its \
             path from the root of the project, such as src/index.js."
        );
        let (text, error) = call(dir.path(), tool, json!({}));
        assert!(error);
        assert_eq!(text, "file: a path from the root of the project is needed");
    }
}

#[test]
fn affected_lists_what_a_change_reaches() {
    let dir = project();
    let (text, error) = call(
        dir.path(),
        "affected",
        json!({"files": ["src/db.js", "README.md"]}),
    );
    assert!(!error, "{text}");
    assert_eq!(
        serde_json::from_str::<Value>(&text).unwrap(),
        json!({"changed": ["src/db.js"], "unknown": ["README.md"], "affected": ["src/db.js", "src/index.js", "test/db.test.js"]})
    );
    let (text, _) = call(
        dir.path(),
        "affected",
        json!({"files": ["src/db.js"], "tests": true}),
    );
    assert_eq!(
        serde_json::from_str::<Value>(&text).unwrap()["affected"],
        json!(["test/db.test.js"])
    );
    let (text, error) = call(dir.path(), "affected", json!({}));
    assert!(error);
    assert_eq!(text, "files or since: name the changed files, or a git ref");
    let (text, error) = call(dir.path(), "affected", json!({"since": "--output=x"}));
    assert!(error);
    assert_eq!(text, "since: a git ref does not start with -");
    let (text, error) = call(dir.path(), "affected", json!({"since": "main"}));
    assert!(error);
    assert!(text.starts_with("sugomi affected: "), "{text}");
}

#[test]
fn why_dead_env_map_and_metrics_answer_as_their_commands() {
    let dir = project();
    let (text, error) = call(dir.path(), "why", json!({"target": "src/db.js"}));
    assert!(!error);
    assert!(
        text.starts_with("src/db.js is used in production:"),
        "{text}"
    );
    let (text, error) = call(dir.path(), "why", json!({}));
    assert!(error);
    assert_eq!(text, "target: a file, file:export or package is needed");

    let (text, error) = call(dir.path(), "dead", json!({}));
    assert!(!error, "{text}");
    let findings = serde_json::from_str::<Value>(&text).unwrap();
    assert!(
        findings["findings"]
            .as_array()
            .unwrap()
            .contains(&json!({"kind": "unused-file", "file": "src/orphan.js"})),
        "{findings}"
    );
    assert!(!text.contains('\n'), "compact JSON: {text}");
    let (production, _) = call(dir.path(), "dead", json!({"production": true}));
    assert_ne!(production, text);

    let (text, error) = call(dir.path(), "env", json!({}));
    assert!(!error, "{text}");
    let drift = serde_json::from_str::<Value>(&text).unwrap();
    assert_eq!(drift["examples"][0]["orphans"][0]["name"], "LEGACY_KEY");
    let (text, error) = call(dir.path(), "env", json!({"example": "nope.env"}));
    assert!(error);
    assert!(text.starts_with("sugomi env: "), "{text}");

    let (text, error) = call(dir.path(), "licenses", json!({}));
    assert!(!error, "{text}");
    assert!(text.starts_with(r#"{"findings":"#), "{text}");
    let (text, error) = call(dir.path(), "licenses", json!({"list": true}));
    assert!(!error, "{text}");
    assert!(text.starts_with(r#"{"dependencies":"#), "{text}");

    let (text, error) = call(dir.path(), "map", json!({}));
    assert!(!error, "{text}");
    assert!(text.starts_with("flowchart"), "{text}");
    let (folder, _) = call(dir.path(), "map", json!({"folder": "src", "depth": 1}));
    assert!(folder.starts_with("flowchart"), "{folder}");
    assert_ne!(folder, text);
    let (dot, error) = call(
        dir.path(),
        "map",
        json!({"focus": ["src/db.js"], "reaches": ["src/db.js"], "format": "dot"}),
    );
    assert!(!error, "{dot}");
    assert!(dot.starts_with("digraph"), "{dot}");
    let (wrong, error) = call(dir.path(), "map", json!({"format": "svg"}));
    assert!(error, "{wrong}");

    let (text, error) = call(dir.path(), "metrics", json!({}));
    assert!(!error, "{text}");
    let metrics = serde_json::from_str::<Value>(&text).unwrap();
    assert!(
        metrics["modules"].as_array().unwrap().len() > 1,
        "{metrics}"
    );
    let (folder, _) = call(
        dir.path(),
        "metrics",
        json!({"folder": "src", "depth": 1, "sort": "ca"}),
    );
    assert_ne!(folder, text);
    let (text, error) = call(dir.path(), "metrics", json!({"sort": "x"}));
    assert!(error);
    assert_eq!(text, "error: --sort takes ca, ce or i: x");
    // Outside a repository git cannot tell what changed.
    let (text, error) = call(dir.path(), "hotspots", json!({}));
    assert!(error);
    assert!(text.starts_with("error: "), "{text}");

    let (text, error) = call(dir.path(), "diff", json!({"since": "main"}));
    assert!(error);
    assert!(
        text.starts_with("error: git knows no commit main"),
        "{text}"
    );
    let (text, error) = call(dir.path(), "diff", json!({}));
    assert!(error);
    assert_eq!(text, "since: a git ref is needed");
    for args in [
        &["init", "-q"][..],
        &["add", "."][..],
        &["commit", "-qm", "x"][..],
    ] {
        let status = std::process::Command::new("git")
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .current_dir(dir.path())
            .status()
            .unwrap();
        assert!(status.success());
    }
    std::fs::write(dir.path().join("src/orphan.js"), "require('./db');").unwrap();
    let (text, error) = call(dir.path(), "diff", json!({"since": "HEAD", "depth": 1}));
    assert!(!error, "{text}");
    let report = serde_json::from_str::<Value>(&text).unwrap();
    assert_eq!(report["since"], "HEAD");
    let (text, _) = call(dir.path(), "diff", json!({"since": "HEAD"}));
    let report = serde_json::from_str::<Value>(&text).unwrap();
    assert_eq!(
        report["imports"]["added"],
        json!([{"from": "src/orphan.js", "to": "src/db.js"}])
    );
}

#[test]
fn hotspots_answers_as_its_command() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("src/a.js"), "if (a) {}\n").unwrap();
    std::fs::write(root.join("b.js"), "1;\n").unwrap();
    for args in [
        &["init", "-q"][..],
        &["add", "-A"],
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-qm",
            "x",
        ],
    ] {
        let status = std::process::Command::new("git")
            .args(args)
            .current_dir(root)
            .status();
        assert!(status.unwrap().success());
    }
    let (text, error) = call(
        root,
        "hotspots",
        json!({"folder": "src", "since": "1 year ago", "top": 5}),
    );
    assert!(!error, "{text}");
    assert_eq!(
        serde_json::from_str::<Value>(&text).unwrap(),
        json!({"hotspots": [{"file": "src/a.js", "commits": 1, "complexity": 2, "score": 2}]})
    );
}

#[test]
fn a_command_that_cannot_run_is_an_error_of_the_tool() {
    let dir = tempfile::tempdir().unwrap();
    let (text, error) = call(dir.path(), "dead", json!({}));
    assert!(error);
    assert!(text.contains("`sugomi dead init` creates one"), "{text}");
}

#[test]
fn an_unknown_tool_or_call_is_a_json_rpc_error() {
    let dir = project();
    let response = request(dir.path(), "tools/call", json!({"name": "nope"}));
    assert_eq!(
        response["error"],
        json!({"code": -32602, "message": "no tool nope"})
    );
    let response = request(dir.path(), "tools/call", json!({}));
    assert_eq!(
        response["error"],
        json!({"code": -32602, "message": "no tool "})
    );
}

#[test]
fn sugomi_mcp_serves_on_stdio_until_its_input_ends() {
    let dir = project();
    let (code, out, err) = {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let args = ["mcp".to_string(), "--nope".to_string()];
        let code = sugomi::cli::run(&args, dir.path(), false, &mut out, &mut err);
        (code, out, String::from_utf8(err).unwrap())
    };
    assert_eq!((code, out.len()), (2, 0));
    assert_eq!(err, format!("{}\n", sugomi::mcp::USAGE));

    // In a container, the agent names files by their path on the host.
    let host = if cfg!(windows) {
        "C:\\host\\repo"
    } else {
        "/host/repo"
    };
    let file = if cfg!(windows) {
        "C:\\host\\repo\\src\\db.js"
    } else {
        "/host/repo/src/db.js"
    };
    let mut child = Command::new(env!("CARGO_BIN_EXE_sugomi"))
        .args(["mcp", "--host", host])
        .current_dir(dir.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    writeln!(
        stdin,
        "{}",
        json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "importers", "arguments": {"file": file, "n": 1}}})
    )
    .unwrap();
    drop(stdin);
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let response: Value = serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap();
    assert_eq!(response["result"]["isError"], false);
    assert!(lines.next().is_none());
    assert!(child.wait().unwrap().success());
}

#[test]
fn help_says_how_to_add_it_to_an_agent() {
    let dir = tempfile::tempdir().unwrap();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let args = ["mcp".to_string(), "--help".to_string()];
    assert_eq!(
        sugomi::cli::run(&args, dir.path(), false, &mut out, &mut err),
        0
    );
    let out = String::from_utf8(out).unwrap();
    assert!(
        out.contains("claude mcp add sugomi -- npx sugomi mcp"),
        "{out}"
    );
    assert!(out.ends_with(&format!("{}\n", sugomi::mcp::USAGE)), "{out}");
}

/// A project with layers: controller above service above domain, and a rule.
fn layered() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (path, source) in [
        (
            "sugomi.json",
            r#"{ "decisions": [{ "id": "ADR-1", "title": "Secrets" }], "layers": {
                "order": [["controller", "queue"], "service", "domain"],
                "forbid": [{ "id": "secret", "from": "controller", "to": "domain/secret.js", "why": "the secret stays in services", "decision": "ADR-1" }, { "id": "no-queue", "from": "service/new.js", "to": "queue" }],
                "allow": [{ "id": "queue-alone", "from": "queue", "only": ["domain"] }],
                "reaching": [{ "id": "deep", "from": "controller", "to": "domain/secret.js" }],
                "cycles": [{ "id": "loops", "roots": "service" }],
                "ignore": ["**/__mocks__/**"]
            } }"#,
        ),
        ("controller/user.js", "require('../service/user');"),
        ("queue/user.js", ""),
        ("service/user.js", "require('../domain/user');"),
        ("domain/user.js", "\nrequire('../service/user');"),
        ("domain/secret.js", ""),
    ] {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, source).unwrap();
    }
    dir
}

fn answer(root: &Path, arguments: Value) -> Value {
    let (text, error) = call(root, "layers", arguments);
    assert!(!error, "{text}");
    serde_json::from_str(&text).unwrap()
}

#[test]
fn layers_says_whether_a_file_may_import_another_and_why_not() {
    let dir = layered();
    assert_eq!(
        answer(
            dir.path(),
            json!({"from": "controller/user.js", "to": "./domain/user.js"})
        ),
        json!({"from": "controller/user.js", "to": "domain/user.js", "allowed": true, "fromLayer": "controller", "toLayer": "domain"})
    );
    // A file not written yet is in the layer of its folder.
    assert_eq!(
        answer(
            dir.path(),
            json!({"from": "domain/invoice.js", "to": "service/user.js"})
        ),
        json!({
            "from": "domain/invoice.js",
            "to": "service/user.js",
            "allowed": false,
            "rule": "order",
            "why": "imports service/user.js, above it: domain is below service in layers.order",
            "fromLayer": "domain",
            "toLayer": "service"
        })
    );
    assert_eq!(
        answer(
            dir.path(),
            json!({"from": "controller/user.js", "to": "domain/secret.js"})
        )["why"],
        "the secret stays in services"
    );
    assert_eq!(
        answer(
            dir.path(),
            json!({"from": "queue/user.js", "to": "service/user.js"})
        )["rule"],
        "queue-alone"
    );
    let verdict = answer(
        dir.path(),
        json!({"from": "service/new.js", "to": "queue/user.js"}),
    );
    assert_eq!(verdict["rule"], "no-queue");
    assert_eq!(verdict["why"], "imports queue/user.js");
    for (from, to) in [
        ("lib/a.js", "controller/user.js"),
        ("domain/__mocks__/a.js", "service/user.js"),
    ] {
        let verdict = answer(dir.path(), json!({"from": from, "to": to}));
        assert_eq!(verdict["allowed"], true, "{from}");
        assert_eq!(verdict["fromLayer"], Value::Null, "{from}");
    }
}

#[test]
fn layers_says_an_import_past_the_public_api_of_a_module_is_not_allowed() {
    let dir = tempfile::tempdir().unwrap();
    for (path, source) in [
        (
            "sugomi.json",
            r#"{ "layers": { "publicApi": [
                { "id": "api", "modules": "features/<f>", "entry": ["index.js"] },
                { "id": "said", "modules": "lib", "entry": ["index.js"], "why": "lib is a package" }
            ] } }"#,
        ),
        ("features/cart/index.js", ""),
        ("features/cart/x.js", ""),
        ("lib/y.js", ""),
    ] {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, source).unwrap();
    }
    let verdict = answer(
        dir.path(),
        json!({"from": "app.js", "to": "features/cart/x.js"}),
    );
    assert_eq!(verdict["rule"], "api");
    assert_eq!(
        verdict["why"],
        "imports features/cart/x.js, past the public API of features/cart (index.js)"
    );
    let verdict = answer(dir.path(), json!({"from": "app.js", "to": "lib/y.js"}));
    assert_eq!(verdict["why"], "lib is a package");
    let verdict = answer(
        dir.path(),
        json!({"from": "features/cart/index.js", "to": "features/cart/x.js"}),
    );
    assert_eq!(verdict["allowed"], true);
    assert_eq!(
        answer(dir.path(), json!({"from": "app.js"}))["rules"],
        json!([
            {"id": "api", "kind": "publicApi", "paths": ["features/<f>"]},
            {"id": "said", "kind": "publicApi", "paths": ["lib"], "why": "lib is a package"}
        ])
    );
}

#[test]
fn layers_says_an_import_a_tag_rule_refuses_is_not_allowed() {
    let dir = tempfile::tempdir().unwrap();
    for (path, source) in [
        (
            "sugomi.json",
            r#"{ "layers": {
                "tags": { "ui": ["type:ui"], "admin": ["scope:admin"] },
                "tagRules": [{ "id": "ui-low", "tag": "type:ui", "onlyTags": ["type:ui"], "notTags": ["scope:admin"] }]
            } }"#,
        ),
        ("ui/a.js", ""),
        ("admin/b.js", ""),
    ] {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, source).unwrap();
    }
    let verdict = answer(dir.path(), json!({"from": "ui/a.js", "to": "admin/b.js"}));
    assert_eq!(verdict["rule"], "ui-low");
    assert_eq!(
        verdict["why"],
        "imports admin/b.js, tagged scope:admin: type:ui may import only type:ui"
    );
    assert_eq!(
        answer(dir.path(), json!({"from": "ui/new.js"}))["rules"],
        json!([{"id": "ui-low", "kind": "tagRules", "paths": ["type:ui", "scope:admin"]}])
    );
    assert_eq!(
        answer(dir.path(), json!({"from": "admin/new.js"}))["rules"],
        json!([])
    );
}

#[test]
fn layers_of_one_file_is_what_it_may_import() {
    let dir = layered();
    assert_eq!(
        answer(dir.path(), json!({"from": "controller/new.js"})),
        json!({
            "file": "controller/new.js",
            "layer": "controller",
            "mayImport": ["controller", "queue", "service", "domain"],
            "rules": [
                {"id": "secret", "kind": "forbid", "paths": ["domain/secret.js"], "why": "the secret stays in services", "decision": "ADR-1"},
                {"id": "deep", "kind": "reaching", "paths": ["domain/secret.js"]}
            ]
        })
    );
    assert_eq!(
        answer(dir.path(), json!({"from": "service/new.js"})),
        json!({"file": "service/new.js", "layer": "service", "mayImport": ["service", "domain"], "rules": [
            {"id": "no-queue", "kind": "forbid", "paths": ["queue"]},
            {"id": "loops", "kind": "cycles", "paths": ["service"]}
        ]})
    );
    assert_eq!(
        answer(dir.path(), json!({"from": "queue/new.js"}))["rules"],
        json!([{"id": "queue-alone", "kind": "allow", "paths": ["domain"]}])
    );
    assert_eq!(
        answer(dir.path(), json!({"from": "lib/a.js"})),
        json!({"file": "lib/a.js", "layer": null, "mayImport": [], "rules": []})
    );
    // Ignored, the mock of a controller is not held to the rules of controllers.
    assert_eq!(
        answer(dir.path(), json!({"from": "controller/__mocks__/user.js"})),
        json!({"file": "controller/__mocks__/user.js", "layer": null, "mayImport": [], "rules": []})
    );
}

#[test]
fn layers_without_a_file_lists_the_findings() {
    let dir = layered();
    assert_eq!(
        answer(dir.path(), json!({})),
        json!({"findings": [{
            "rule": "order",
            "level": "error",
            "file": "domain/user.js",
            "line": 2,
            "message": "imports service/user.js, above it: domain is below service in layers.order"
        }]})
    );
}

#[test]
fn layers_without_its_section_or_with_to_alone_says_what_is_needed() {
    let (text, error) = call(project().path(), "layers", json!({"from": "src/db.js"}));
    assert!(error);
    assert!(
        text.contains("sugomi.json has no `layers` section"),
        "{text}"
    );
    let (text, error) = call(project().path(), "layers", json!({}));
    assert!(error);
    assert!(text.contains("no `layers` section"), "{text}");
    let (text, error) = call(layered().path(), "layers", json!({"to": "domain/user.js"}));
    assert!(error);
    assert_eq!(text, "from: the file that would import `to` is needed");
}

#[test]
fn conventions_lists_what_breaks_a_convention_in_some_paths() {
    let dir = tempfile::tempdir().unwrap();
    for (path, source) in [
        (
            "sugomi.json",
            r#"{ "conventions": { "rules": [{ "id": "readme", "type": "presence", "roots": "pkg/*", "require": ["README.md"] }] } }"#,
        ),
        ("pkg/a/index.js", ""),
        ("pkg/b/index.js", ""),
    ] {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, source).unwrap();
    }
    let (text, error) = call(dir.path(), "conventions", json!({"paths": ["./pkg/b", 1]}));
    assert!(!error, "{text}");
    assert_eq!(
        serde_json::from_str::<Value>(&text).unwrap(),
        json!({"findings": [{"rule": "readme", "level": "error", "file": "pkg/b", "message": "misses README.md"}]})
    );
    let (text, error) = call(dir.path(), "conventions", json!({}));
    assert!(!error);
    assert_eq!(
        serde_json::from_str::<Value>(&text).unwrap()["findings"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn describe_scaffold_check_and_decisions_answer_before_the_agent_writes() {
    let dir = layered();
    let root = dir.path();
    let (text, error) = call(root, "describe", json!({"path": "./controller/new.js"}));
    assert!(!error, "{text}");
    let described: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(described["rules"][0]["id"], "secret");
    assert_eq!(described["rules"][0]["decision"]["title"], "Secrets");
    let (text, error) = call(root, "scaffold", json!({"path": "service/new.js"}));
    assert!(!error, "{text}");
    assert_eq!(
        serde_json::from_str::<Value>(&text).unwrap()["path"],
        "service/new.js"
    );
    let (text, error) = call(root, "describe", json!({}));
    assert_eq!(
        (text.as_str(), error),
        ("path: a path from the root of the project is needed", true)
    );
    let (text, error) = call(
        root,
        "check",
        json!({"file": "controller/user.js", "text": "require('../domain/secret');"}),
    );
    assert!(!error, "{text}");
    let findings: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(findings["findings"][0]["rule"], "secret");
    let (text, _) = call(root, "check", json!({"file": "controller/user.js"}));
    assert_eq!(text, "{\"findings\":[]}");
    let (text, _) = call(root, "check", json!({}));
    assert!(text.contains("\"rule\":\"order\""), "{text}");
    let (text, error) = call(root, "decisions", json!({"id": "ADR-1"}));
    assert!(!error, "{text}");
    assert_eq!(serde_json::from_str::<Value>(&text).unwrap()["id"], "ADR-1");
    let (text, _) = call(root, "decisions", json!({}));
    assert!(
        text.starts_with("{\"decisions\":[{\"id\":\"ADR-1\""),
        "{text}"
    );
}

#[test]
fn impact_says_what_a_move_would_change_before_the_agent_moves() {
    let dir = layered();
    let root = dir.path();
    let (text, error) = call(
        root,
        "impact",
        json!({"path": "./domain/secret.js", "to": "service/secret.js"}),
    );
    assert!(!error, "{text}");
    let impact: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(impact["moves"][0]["to"], "service/secret.js");
    let (text, error) = call(root, "impact", json!({"path": "domain/secret.js"}));
    assert_eq!(
        (text.as_str(), error),
        (
            "path and to: paths from the root of the project are needed",
            true
        )
    );
}
