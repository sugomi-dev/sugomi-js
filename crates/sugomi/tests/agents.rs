//! What an agent asks before and after it writes: `sugomi check`, `sugomi hook claude-code`,
//! `sugomi hooks`, `sugomi describe`, `sugomi scaffold` and `sugomi agent-guide`.

use std::path::Path;

use serde_json::{Value, json};

fn project(config: &str, files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (path, text) in std::iter::once(&("sugomi.json", config)).chain(files) {
        let path = dir.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    dir
}

fn run(root: &Path, args: &[&str]) -> (u8, String, String) {
    let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = sugomi::cli::run(&args, root, false, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

fn check(root: &Path, args: &[&str], input: &str) -> (u8, String, String) {
    let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = sugomi::check::run(&args, root, &mut input.as_bytes(), &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

const CONFIG: &str = r#"{
    "decisions": [{ "id": "ADR-1", "title": "The domain is pure", "why": "it is published" }],
    "layers": {
        "order": ["src/controller", "src/service", "src/domain"],
        "forbid": [
            { "id": "pure", "from": "src/domain", "to": "src/service", "why": "no I/O", "decision": "ADR-1" },
            { "id": "no-axios", "from": "src/domain", "packages": ["axios"], "level": "warn" }
        ],
        "allow": [{ "id": "only-domain", "from": "src/domain/model.ts", "only": ["src/domain"] }],
        "reaching": [{ "id": "no-reach", "from": "src/controller", "to": "src/domain" }],
        "cycles": [{ "id": "loops", "roots": "src" }]
    },
    "conventions": { "rules": [
        { "type": "naming", "id": "services", "roots": "src/service", "filePattern": "^(?<n>[a-z]+)\\.service\\.ts$",
          "mustExport": { "name": "{{pascal(n)}}Service" }, "why": "one service a file" },
        { "type": "spec-pair", "id": "specs", "roots": "src/service" },
        { "type": "presence", "id": "lib-index", "roots": "src/lib", "require": ["index.ts"], "requireAny": ["\\.ts$"], "forbid": ["yarn.lock"], "decision": "ADR-1" },
        { "type": "structure", "id": "shape", "roots": "src", "allowedSubfolders": ["controller", "service", "domain", "lib", "config"],
          "subfolderPatterns": ["^x-"], "filenamePatterns": ["\\.ts$"] },
        { "type": "structure", "id": "free", "roots": "src/lib" },
        { "type": "call-obligation", "id": "logs", "roots": "src/controller", "mustCall": { "symbol": "log", "importedFrom": "./log" } },
        { "type": "call-obligation", "id": "inits", "roots": "src/lib", "mustCall": { "symbol": "init" }, "level": "off" },
        { "type": "no-passthrough", "id": "forward", "roots": "src/lib" },
        { "type": "chokepoint", "id": "env", "roots": "src/**", "callee": ["process.env"], "renders": ["div"], "onlyIn": "src/config" }
    ] }
}"#;

const FILES: &[(&str, &str)] = &[
    (
        "src/controller/a.ts",
        "import { log } from './log';\nimport '../service/user.service';\nlog();",
    ),
    ("src/controller/log.ts", "export function log() {}"),
    ("src/service/user.service.ts", "export class UserService {}"),
    ("src/service/user.service.spec.ts", "it('works', () => {});"),
    ("src/domain/model.ts", "export const model = 1;"),
    ("src/lib/other.ts", "export const other = 1;"),
    ("src/config/env.ts", "export const port = process.env.PORT;"),
];

fn fixture() -> tempfile::TempDir {
    project(CONFIG, FILES)
}

#[test]
fn check_runs_every_rule_over_the_project() {
    let dir = fixture();
    let (code, out, err) = run(dir.path(), &["check"]);
    assert_eq!((code, err.as_str()), (1, ""));
    assert!(
        out.contains("src/lib misses index.ts (lib-index, ADR-1)"),
        "{out}"
    );
    let (code, out, _) = run(dir.path(), &["check", "--json", "--level", "warn"]);
    assert_eq!((code, out.as_str()), (1, "{\"findings\":[]}\n"));
}

#[test]
fn check_of_one_file_sees_it_as_the_write_would_leave_it() {
    let dir = fixture();
    assert_eq!(
        check(dir.path(), &["--file", "src/domain/model.ts"], ""),
        (0, "No findings.\n".into(), String::new())
    );
    let (code, out, err) = check(
        dir.path(),
        &["--file", "src/domain/model.ts", "--stdin"],
        "import '../service/user.service';\nimport axios from 'axios';\nimport './nope';",
    );
    assert_eq!(code, 1);
    assert_eq!(
        err,
        "note: `./nope` did not resolve, so the layers rules did not see it\n"
    );
    assert!(
        out.starts_with("src/domain/model.ts:1 imports src/service/user.service.ts"),
        "{out}"
    );
    assert!(
        out.contains("warning: src/domain/model.ts:2 imports axios"),
        "{out}"
    );
    // A new file, the conventions of the folders that hold it included.
    let absolute = dir.path().join("src/service/order.service.ts");
    let (code, out, _) = check(
        dir.path(),
        &["--file", absolute.to_str().unwrap(), "--stdin", "--json"],
        "",
    );
    assert_eq!(code, 1);
    let findings: Value = serde_json::from_str(&out).unwrap();
    let messages: Vec<&str> = (findings["findings"].as_array().unwrap().iter())
        .map(|f| f["message"].as_str().unwrap())
        .collect();
    assert_eq!(
        messages,
        [
            "exports no OrderService",
            "has no spec: expected order.service.spec.ts"
        ]
    );
    // A file that is no source still has a name its folder may not allow.
    let (code, out, _) = check(
        dir.path(),
        &["--file", "./src/notes.md", "--stdin"],
        "# notes",
    );
    assert_eq!(code, 1);
    assert!(
        out.starts_with("src/notes.md is not a file name src may hold (shape)"),
        "{out}"
    );
}

#[test]
fn check_of_a_file_not_written_yet_nor_given_judges_its_folders_alone() {
    let dir = fixture();
    let (code, out, _) = check(dir.path(), &["--file", "src/lib/ghost.ts"], "");
    assert_eq!(code, 1);
    assert_eq!(
        out,
        "src/lib misses index.ts (lib-index, ADR-1)\n\nerrors: 1, warnings: 0\n"
    );
    let args = [
        "--file".to_string(),
        "src/a.ts".to_string(),
        "--stdin".to_string(),
    ];
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = sugomi::check::run(
        &args,
        dir.path(),
        &mut &[0xff, 0xfe][..],
        &mut out,
        &mut err,
    );
    assert_eq!(code, 2);
    assert!(
        String::from_utf8(err)
            .unwrap()
            .starts_with("error: stdin: ")
    );
}

#[test]
fn check_says_how_to_call_it() {
    let dir = fixture();
    let usage = format!("{}\n", sugomi::check::usage());
    assert_eq!(
        check(dir.path(), &["--stdin"], ""),
        (2, String::new(), usage.clone())
    );
    assert_eq!(
        check(dir.path(), &["--nope"], ""),
        (2, String::new(), usage)
    );
    let (code, out, _) = check(dir.path(), &["--help"], "");
    assert_eq!(code, 0);
    assert!(out.contains("--stdin"), "{out}");
    let (code, _, err) = check(dir.path(), &["--file", "/elsewhere/a.ts"], "");
    assert_eq!(
        (code, err.as_str()),
        (2, "error: /elsewhere/a.ts is outside the project\n")
    );
    let broken = project(r#"{ "layers": { "order": [1] } }"#, &[]);
    assert_eq!(check(broken.path(), &[], "").0, 2);
}

#[test]
fn check_reads_stdin_from_the_binary() {
    let dir = fixture();
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_sugomi"))
        .args(["check", "--file", "src/domain/model.ts", "--stdin"])
        .current_dir(dir.path())
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    use std::io::Write;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"import '../service/user.service';")
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&output.stdout).contains("(pure, ADR-1)"));
}

fn hook(root: &Path, event: Value) -> Option<Value> {
    sugomi::hook::answer(root, &event.to_string())
}

fn write(root: &Path, file: &str, content: &str) -> Value {
    json!({"hook_event_name": "PreToolUse", "tool_name": "Write",
           "tool_input": {"file_path": root.join(file).to_str().unwrap(), "content": content}})
}

#[test]
fn the_pre_write_hook_refuses_a_write_that_breaks_a_rule() {
    let dir = fixture();
    let root = dir.path();
    let answer = hook(
        root,
        write(
            root,
            "src/domain/model.ts",
            "import '../service/user.service';",
        ),
    )
    .unwrap();
    let output = &answer["hookSpecificOutput"];
    assert_eq!(output["permissionDecision"], "deny");
    let reason = output["permissionDecisionReason"].as_str().unwrap();
    assert!(
        reason.starts_with(
            "sugomi: this write breaks the rules of src/domain/model.ts:\n  src/domain/model.ts:1 \
             imports src/service/user.service.ts"
        ),
        "{reason}"
    );
    assert!(reason.contains("[pure] (why: no I/O)"), "{reason}");
    assert!(
        reason.contains("ask the user before you change sugomi.json"),
        "{reason}"
    );
    // A clean write says nothing; a warning or an unresolved import is said without blocking.
    assert_eq!(
        hook(
            root,
            write(root, "src/domain/model.ts", "export const m = 2;")
        ),
        None
    );
    let answer = hook(
        root,
        write(
            root,
            "src/domain/model.ts",
            "import 'axios';\nimport './nope';",
        ),
    )
    .unwrap();
    assert_eq!(
        answer["systemMessage"],
        "sugomi: this write is allowed, with these findings:\n  src/domain/model.ts:1 imports \
         axios [no-axios]\n  `./nope` did not resolve, so the \
         layers rules did not see it"
    );
}

#[test]
fn a_write_into_a_folder_that_misses_a_file_is_allowed_with_a_note() {
    let dir = fixture();
    let root = dir.path();
    let answer = hook(
        root,
        write(root, "src/lib/util.ts", "export const util = 1;"),
    )
    .unwrap();
    assert_eq!(
        answer["systemMessage"],
        "sugomi: this write is allowed, with these findings:\n  src/lib misses index.ts [lib-index]"
    );
}

#[test]
fn edits_are_judged_on_the_file_they_would_leave() {
    let dir = fixture();
    let root = dir.path();
    let file = root.join("src/domain/model.ts");
    let file = file.to_str().unwrap();
    let edit = |input: Value| json!({"hook_event_name": "PreToolUse", "tool_name": "Edit", "tool_input": input});
    let breaking = edit(
        json!({"file_path": file, "old_string": "export const model = 1;", "new_string": "import '../service/user.service';"}),
    );
    assert_eq!(
        hook(root, breaking).unwrap()["hookSpecificOutput"]["permissionDecision"],
        "deny"
    );
    let all =
        edit(json!({"file_path": file, "old_string": "1", "new_string": "2", "replace_all": true}));
    assert_eq!(hook(root, all), None);
    let missing = edit(json!({"file_path": file, "old_string": "not there", "new_string": "x"}));
    assert_eq!(hook(root, missing), None);
    let multi = json!({"hook_event_name": "PreToolUse", "tool_name": "MultiEdit", "tool_input": {"file_path": file, "edits": [
        {"old_string": "export const model = 1;", "new_string": "import '../service/x';"},
        {"old_string": "x';", "new_string": "user.service';"}
    ]}});
    assert_eq!(
        hook(root, multi).unwrap()["hookSpecificOutput"]["permissionDecision"],
        "deny"
    );
    let bash = json!({"hook_event_name": "PreToolUse", "tool_name": "Bash", "tool_input": {"command": "ls"}});
    assert_eq!(hook(root, bash), None);
}

#[test]
fn the_hook_never_blocks_by_failing_and_says_when_it_did_not_check() {
    let dir = fixture();
    let unchecked = |answer: Option<Value>| {
        answer.unwrap()["systemMessage"]
            .as_str()
            .unwrap()
            .to_string()
    };
    assert_eq!(
        unchecked(sugomi::hook::answer(dir.path(), "not json")),
        "sugomi did not check this write: the event is not JSON"
    );
    assert_eq!(
        unchecked(hook(
            dir.path(),
            json!({"hook_event_name": "PreToolUse", "tool_name": "Write",
                   "tool_input": {"file_path": "/elsewhere/a.ts", "content": ""}})
        )),
        "sugomi did not check this write: /elsewhere/a.ts is outside the project"
    );
    let broken = project(r#"{ "layers": { "order": [1] } }"#, &[]);
    assert!(
        unchecked(hook(broken.path(), write(broken.path(), "a.ts", "")))
            .contains("invalid sugomi.json")
    );
    let failing = project(r#"{ "layers": { "order": ["ghost"] } }"#, &[("a.ts", "")]);
    assert!(unchecked(hook(failing.path(), write(failing.path(), "a.ts", ""))).contains("ghost"));
    assert_eq!(
        hook(dir.path(), json!({"hook_event_name": "Notification"})),
        None
    );
}

#[test]
fn session_start_tells_the_agent_which_rules_govern_the_repository() {
    let dir = fixture();
    let answer = hook(
        dir.path(),
        json!({"hook_event_name": "SessionStart", "source": "compact"}),
    )
    .unwrap();
    let context = answer["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap();
    assert!(
        context.starts_with("This repository keeps 14 architecture rules in sugomi.json"),
        "{context}"
    );
    assert!(
        context.contains("\n- pure (layers forbid, src/domain): no I/O\n"),
        "{context}"
    );
    assert!(
        context.ends_with("\n- env (conventions chokepoint, src/**)"),
        "{context}"
    );
    let empty = project("{}", &[]);
    assert_eq!(
        hook(empty.path(), json!({"hook_event_name": "SessionStart"})),
        None
    );
    let broken = project(r#"{ "layers": { "order": [1] } }"#, &[]);
    assert_eq!(
        hook(broken.path(), json!({"hook_event_name": "SessionStart"})),
        None
    );
}

fn git(root: &Path, args: &[&str]) {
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
        .current_dir(root)
        .output()
        .unwrap()
        .status;
    assert!(status.success(), "git {args:?}");
}

#[test]
fn stop_reports_what_the_turn_broke_without_blocking() {
    let dir = fixture();
    let root = dir.path();
    let stop = || hook(root, json!({"hook_event_name": "Stop"}));
    assert_eq!(stop(), None, "not a repository");
    git(root, &["init", "-q"]);
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "init"]);
    assert_eq!(stop(), None, "nothing changed");
    std::fs::write(
        root.join("src/domain/model.ts"),
        "import '../service/user.service';",
    )
    .unwrap();
    std::fs::write(root.join("src/lib/new.ts"), "export const n = 1;").unwrap();
    assert_eq!(
        stop().unwrap()["systemMessage"],
        "sugomi: the changes of this turn break these rules:\n  src/domain/model.ts:1 imports \
         src/service/user.service.ts, which allow.only leaves out [only-domain]\n  \
         src/domain/model.ts:1 imports src/service/user.service.ts [pure] (why: no I/O)\n  \
         src/lib misses index.ts [lib-index]"
    );
    std::fs::write(
        root.join("sugomi.json"),
        r#"{ "layers": { "order": [1] } }"#,
    )
    .unwrap();
    assert_eq!(stop(), None, "a broken config");
    std::fs::write(
        root.join("sugomi.json"),
        r#"{ "layers": { "order": ["ghost"] } }"#,
    )
    .unwrap();
    assert_eq!(stop(), None, "rules that cannot run");
}

#[test]
fn sugomi_hook_answers_on_stdout() {
    let dir = fixture();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let args = ["claude-code".to_string()];
    let code = sugomi::hook::run(
        &args,
        dir.path(),
        &mut "not json".as_bytes(),
        &mut out,
        &mut err,
    );
    assert_eq!(code, 0);
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "{\"systemMessage\":\"sugomi did not check this write: the event is not JSON\"}\n"
    );
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = sugomi::hook::run(&args, dir.path(), &mut "{}".as_bytes(), &mut out, &mut err);
    assert_eq!((code, out.len()), (0, 0));
    let (code, _, err) = run(dir.path(), &["hook", "vim"]);
    assert_eq!((code, err), (2, format!("{}\n", sugomi::hook::USAGE)));
}

#[test]
fn hooks_install_writes_the_hooks_and_the_mcp_server_once_and_keeps_the_rest() {
    let dir = project(
        "{}",
        &[
            ("package.json", "{}"),
            (
                ".claude/settings.json",
                r#"{"permissions": {"allow": ["Bash(ls)"]}, "hooks": {"Stop": [{"hooks": [{"type": "command", "command": "mine"}]}]}}"#,
            ),
            (
                ".mcp.json",
                r#"{"mcpServers": {"other": {"command": "x"}}}"#,
            ),
        ],
    );
    let root = dir.path();
    let (code, out, _) = run(root, &["hooks", "install", "--claude-code"]);
    assert_eq!(code, 0);
    assert!(
        out.starts_with(
            "Wrote the hooks of sugomi in .claude/settings.json (npx sugomi hook claude-code)"
        ),
        "{out}"
    );
    let read = |file: &str| {
        serde_json::from_str::<Value>(&std::fs::read_to_string(root.join(file)).unwrap()).unwrap()
    };
    let hook = json!([{"type": "command", "command": "npx sugomi hook claude-code"}]);
    assert_eq!(
        read(".claude/settings.json"),
        json!({"permissions": {"allow": ["Bash(ls)"]}, "hooks": {
            "Stop": [{"hooks": [{"type": "command", "command": "mine"}]}, {"hooks": hook}],
            "PreToolUse": [{"hooks": hook, "matcher": "Write|Edit|MultiEdit"}],
            "SessionStart": [{"hooks": hook}],
        }})
    );
    let settings = std::fs::read_to_string(root.join(".claude/settings.json")).unwrap();
    assert!(
        settings.starts_with("{\n  \"permissions\""),
        "the order of the keys is kept: {settings}"
    );
    assert_eq!(
        read(".mcp.json"),
        json!({"mcpServers": {"other": {"command": "x"}, "sugomi": {"command": "npx", "args": ["sugomi", "mcp"]}}})
    );
    let (code, out, _) = run(root, &["hooks", "install", "--claude-code"]);
    assert_eq!(
        (code, out.as_str()),
        (
            0,
            "The hooks of sugomi are already in .claude/settings.json.\n"
        )
    );
    let (code, out, _) = run(root, &["hooks", "remove", "--claude-code"]);
    assert_eq!(code, 0);
    assert!(out.starts_with("Removed the hooks of sugomi"), "{out}");
    assert_eq!(
        read(".claude/settings.json"),
        json!({"permissions": {"allow": ["Bash(ls)"]}, "hooks": {"Stop": [{"hooks": [{"type": "command", "command": "mine"}]}]}})
    );
    assert_eq!(
        read(".mcp.json"),
        json!({"mcpServers": {"other": {"command": "x"}}})
    );
    let (code, out, _) = run(root, &["hooks", "remove", "--claude-code"]);
    assert_eq!(
        (code, out.as_str()),
        (0, "The hooks of sugomi are not in .claude/settings.json.\n")
    );
}

#[test]
fn hooks_name_sugomi_as_the_project_runs_it() {
    let installed = project("{}", &[("node_modules/.bin/sugomi", "")]);
    assert_eq!(
        sugomi::hook::command(installed.path()),
        "./node_modules/.bin/sugomi"
    );
    // The harness runs a hook where the session is, which may be a folder of the project: the
    // hook names the binary from the root, the MCP server (started at the root) does not need to.
    let (code, _, _) = run(installed.path(), &["hooks", "install", "--claude-code"]);
    assert_eq!(code, 0);
    let settings = std::fs::read_to_string(installed.path().join(".claude/settings.json")).unwrap();
    assert!(
        settings.contains(
            r#""command": "\"$CLAUDE_PROJECT_DIR\"/node_modules/.bin/sugomi hook claude-code""#
        ),
        "{settings}"
    );
    let bare = project("{}", &[]);
    assert_eq!(sugomi::hook::command(bare.path()), "sugomi");
    let (code, _, _) = run(bare.path(), &["hooks", "install", "--claude-code"]);
    assert_eq!(code, 0);
    let mcp: Value =
        serde_json::from_str(&std::fs::read_to_string(bare.path().join(".mcp.json")).unwrap())
            .unwrap();
    assert_eq!(
        mcp,
        json!({"mcpServers": {"sugomi": {"command": "sugomi", "args": ["mcp"]}}})
    );
    // Removing what was never there leaves no empty keys behind.
    let (code, _, _) = run(bare.path(), &["hooks", "remove", "--claude-code"]);
    assert_eq!(code, 0);
    assert_eq!(
        std::fs::read_to_string(bare.path().join(".mcp.json")).unwrap(),
        "{}\n"
    );
}

#[test]
fn hooks_mend_keys_of_the_wrong_type_and_report_what_they_cannot_write() {
    let (settings, changed) = sugomi::hook::settings(
        serde_json::from_value(json!({"hooks": {"Stop": "x"}})).unwrap(),
        "sugomi hook claude-code",
        true,
    );
    assert!(changed);
    assert_eq!(settings["hooks"]["Stop"].as_array().unwrap().len(), 1);
    let (settings, _) = sugomi::hook::settings(
        serde_json::from_value(json!({"hooks": 1})).unwrap(),
        "s",
        true,
    );
    assert_eq!(settings["hooks"]["Stop"][0]["hooks"][0]["command"], "s");
    let (mcp, changed) = sugomi::hook::mcp(
        serde_json::from_value(json!({"mcpServers": 1})).unwrap(),
        "sugomi",
        true,
    );
    assert!(changed);
    assert_eq!(mcp["mcpServers"]["sugomi"]["command"], "sugomi");
    let not_object = project("{}", &[(".claude/settings.json", "[]")]);
    let (code, _, err) = run(not_object.path(), &["hooks", "install", "--claude-code"]);
    assert_eq!(code, 2);
    assert!(
        err.ends_with(".claude/settings.json is not a JSON object\n"),
        "{err}"
    );
    let bad_mcp = project("{}", &[(".mcp.json", "nope")]);
    assert_eq!(
        run(bad_mcp.path(), &["hooks", "install", "--claude-code"]).0,
        2
    );
    let claude_file = project("{}", &[(".claude", "a file")]);
    assert_eq!(
        run(claude_file.path(), &["hooks", "install", "--claude-code"]).0,
        2
    );
    let mcp_dir = project("{}", &[(".mcp.json/x", "")]);
    assert_eq!(
        run(mcp_dir.path(), &["hooks", "install", "--claude-code"]).0,
        2
    );
    let (code, out, _) = run(mcp_dir.path(), &["hooks", "--help"]);
    assert_eq!(code, 0);
    assert!(out.contains("PreToolUse"), "{out}");
    let (code, _, err) = run(mcp_dir.path(), &["hooks", "install"]);
    assert_eq!((code, err), (2, format!("{}\n", sugomi::hook::HOOKS_USAGE)));
}

#[test]
fn describe_says_which_rules_apply_to_a_path_and_what_each_asks() {
    let dir = fixture();
    let (code, out, _) = run(dir.path(), &["describe", "src/domain/model.ts"]);
    assert_eq!(code, 0);
    assert_eq!(
        out,
        "src/domain/model.ts\n  layer src/domain: may import src/domain\n\
         \x20 [error] pure (layers forbid): may not import src/service\n    why: no I/O\n\
         \x20   decision: ADR-1: The domain is pure\n\
         \x20 [warn] no-axios (layers forbid): may not import axios\n\
         \x20 [error] only-domain (layers allow): may import only src/domain\n\
         \x20 [error] loops (layers cycles): may not be in an import loop\n\
         \x20 [error] shape (conventions structure): its folders hold subfolders only controller, \
         service, domain, lib, config; subfolders matching /^x-/; file names matching /\\.ts$/\n\
         \x20 [error] env (conventions chokepoint): may not use process.env, <div>: only src/config may\n"
    );
    let (_, out, _) = run(dir.path(), &["describe", "src/lib/new.ts"]);
    assert!(out.contains("(conventions presence): its folder must hold index.ts; must hold a file matching /\\.ts$/; may not hold yarn.lock\n    decision: ADR-1: The domain is pure\n"), "{out}");
    assert!(
        out.contains("free (conventions structure): its folders may hold any subfolder\n"),
        "{out}"
    );
    assert!(
        out.contains("[off] inits (conventions call-obligation): calls init\n"),
        "{out}"
    );
    assert!(
        out.contains(
            "forward (conventions no-passthrough): does not only forward another module\n"
        ),
        "{out}"
    );
    let (_, out, _) = run(dir.path(), &["describe", "src/controller/b.ts"]);
    assert!(
        out.contains(
            "no-reach (layers reaching): may not reach src/domain, even through other files\n"
        ),
        "{out}"
    );
    assert!(
        out.contains("logs (conventions call-obligation): calls log, imported from ./log\n"),
        "{out}"
    );
    let (_, out, _) = run(dir.path(), &["describe", "src/service/a.service.ts"]);
    assert!(out.contains("services (conventions naming): a file matching /^(?<n>[a-z]+)\\.service\\.ts$/ exports {{pascal(n)}}Service\n    why: one service a file\n"), "{out}");
    assert!(out.contains("specs (conventions spec-pair): a unit needs a spec beside it, named <stem>.spec.<ext>\n"), "{out}");
    let (_, out, _) = run(dir.path(), &["describe", "src/config/env.ts"]);
    assert!(
        out.contains(
            "env (conventions chokepoint): is a place allowed to use process.env, <div>\n"
        ),
        "{out}"
    );
    assert_eq!(
        run(dir.path(), &["describe", "README.md"]).1,
        "README.md\n  No rule applies to it.\n"
    );
}

#[test]
fn describe_says_only_what_a_presence_rule_asks() {
    let dir = project(
        r#"{ "conventions": { "rules": [{ "type": "presence", "id": "any", "roots": "pkg", "requireAny": ["^README"] }] } }"#,
        &[],
    );
    assert_eq!(
        run(dir.path(), &["describe", "pkg/a.ts"]).1,
        "pkg/a.ts\n  [error] any (conventions presence): its folder must hold a file matching /^README/\n"
    );
}

#[test]
fn describe_as_json_resolves_the_decision() {
    let dir = fixture();
    let (code, out, _) = run(dir.path(), &["describe", "--json", "src/domain/model.ts"]);
    assert_eq!(code, 0);
    let answer: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(answer["layer"], "src/domain");
    assert_eq!(answer["mayImport"], json!(["src/domain"]));
    assert_eq!(
        answer["rules"][0],
        json!({"id": "pure", "command": "layers", "kind": "forbid", "level": "error",
               "says": "may not import src/service", "why": "no I/O",
               "decision": {"id": "ADR-1", "title": "The domain is pure", "why": "it is published", "link": null}})
    );
    assert_eq!(answer["rules"][1]["decision"], Value::Null);
    let only_conventions = project(r#"{ "conventions": { "rules": [] } }"#, &[]);
    let (_, out, _) = run(only_conventions.path(), &["describe", "a.ts", "--json"]);
    assert_eq!(
        out,
        "{\"path\":\"a.ts\",\"layer\":null,\"mayImport\":null,\"rules\":[]}\n"
    );
}

#[test]
fn scaffold_says_the_shape_a_new_file_must_have() {
    let dir = fixture();
    let (code, out, _) = run(dir.path(), &["scaffold", "src/service/order.service.ts"]);
    assert_eq!(code, 0);
    assert_eq!(
        out,
        "An empty src/service/order.service.ts would be told:\n\
         \x20 src/service/order.service.ts exports no OrderService [services]\n\
         \x20 src/service/order.service.ts has no spec: expected order.service.spec.ts [specs]\n\
         Its imports:\n  may not be in an import loop (loops)\n"
    );
    let (_, out, _) = run(dir.path(), &["scaffold", "src/config/port.ts", "--json"]);
    assert_eq!(
        out,
        "{\"path\":\"src/config/port.ts\",\"demands\":[],\"imports\":[\"may not be in an import loop (loops)\"]}\n"
    );
    let free = project("{}", &[]);
    assert_eq!(
        run(free.path(), &["scaffold", "a.ts"]).1,
        "An empty a.ts would be told:\n  nothing: no rule asks it for anything\n"
    );
    let (_, out, _) = run(dir.path(), &["scaffold", "src/lib/x.ts", "--json"]);
    let answer: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        answer["demands"][0],
        json!({"rule": "lib-index", "file": "src/lib", "message": "misses index.ts"})
    );
}

#[test]
fn describe_and_scaffold_say_how_to_call_them() {
    let dir = fixture();
    for (command, usage) in [
        ("describe", sugomi::describe::DESCRIBE_USAGE),
        ("scaffold", sugomi::describe::SCAFFOLD_USAGE),
    ] {
        assert_eq!(
            run(dir.path(), &[command]),
            (2, String::new(), format!("{usage}\n"))
        );
        assert_eq!(run(dir.path(), &[command, "--json", "--json"]).0, 2);
        let (code, out, _) = run(dir.path(), &[command, "--help"]);
        assert_eq!(code, 0);
        assert!(out.ends_with(&format!("{usage}\n")), "{out}");
        assert_eq!(
            run(dir.path(), &[command, "/elsewhere/a.ts"]),
            (
                2,
                String::new(),
                "error: /elsewhere/a.ts is outside the project\n".into()
            )
        );
    }
    let broken = project(r#"{ "layers": { "order": [1] } }"#, &[]);
    assert_eq!(run(broken.path(), &["scaffold", "a.ts"]).0, 2);
}

#[test]
fn agent_guide_digests_every_rule() {
    let dir = fixture();
    let (code, out, _) = run(dir.path(), &["agent-guide"]);
    assert_eq!(code, 0);
    assert!(
        out.starts_with("# The rules of this repository\n\nsugomi checks them on every write."),
        "{out}"
    );
    assert!(out.contains("\n## layers\n\n### pure\n\nerror forbid, on src/domain\nwhy: no I/O\ndecision: ADR-1: The domain is pure\n"), "{out}");
    assert!(out.contains("\n## conventions\n\n### services\n\nerror naming, on src/service\nwhy: one service a file\n"), "{out}");
    let (_, out, _) = run(dir.path(), &["agent-guide", "--json"]);
    let answer: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(
        answer["rules"][0],
        json!({"id": "pure", "command": "layers", "kind": "forbid", "level": "error", "governs": ["src/domain"],
               "why": "no I/O", "decision": {"id": "ADR-1", "title": "The domain is pure", "why": "it is published", "link": null}})
    );
    let conventions_only = project(
        r#"{ "conventions": { "rules": [{ "type": "presence", "id": "p", "roots": "." }] } }"#,
        &[],
    );
    assert!(
        !run(conventions_only.path(), &["agent-guide"])
            .1
            .contains("## layers")
    );
    assert_eq!(
        run(dir.path(), &["agent-guide", "x"]),
        (
            2,
            String::new(),
            format!("{}\n", sugomi::describe::GUIDE_USAGE)
        )
    );
    assert!(
        run(dir.path(), &["agent-guide", "--help"])
            .1
            .contains("Markdown")
    );
    let broken = project(r#"{ "layers": { "order": [1] } }"#, &[]);
    assert_eq!(run(broken.path(), &["agent-guide"]).0, 2);
}

#[test]
fn describe_says_what_each_new_kind_asks() {
    let dir = project(
        r#"{ "conventions": { "rules": [
            { "type": "pair", "id": "notes", "roots": "src", "filePattern": "^a\\.ts$", "mustExist": "notes.md" },
            { "type": "mirror", "id": "tests", "roots": "src", "filePattern": "^(?<n>\\w+)\\.ts$", "mustExist": "test/{{n}}.test.ts" },
            { "type": "frontmatter", "id": "front", "roots": "src", "filePattern": "\\.md$" },
            { "type": "metadata", "id": "meta", "roots": "src", "require": ["owner"], "oneOf": { "stability": ["stable", "beta"] }, "equals": { "team": "{{raw(dirname)}}" }, "deadline": ["remove-by"] },
            { "type": "export-shape", "id": "shape", "roots": "src", "forbidDefault": true, "maxExports": 1, "mustReturn": ["^R$", "^S$"] },
            { "type": "export-shape", "id": "loose", "roots": "src" },
            { "type": "frozen", "id": "legacy", "roots": "src" },
            { "type": "call-matches-export", "id": "keys", "roots": "src", "callee": "t", "declaredIn": ["locales/*.ts", "more/*.ts"] }
        ] } }"#,
        &[],
    );
    let (_, out, _) = run(dir.path(), &["describe", "src/a.ts"]);
    for says in [
        "notes (conventions pair): a file matching /^a\\.ts$/ has the companion notes.md\n",
        "tests (conventions mirror): a file matching /^(?<n>\\w+)\\.ts$/ has a counterpart at test/{{n}}.test.ts\n",
        "front (conventions frontmatter): a document matching /\\.md$/ has a frontmatter\n",
        "meta (conventions metadata): its header declares, as `// sugomi-<key>: value`: owner; \
         stability one of stable, beta; team as {{raw(dirname)}}; remove-by as a day not yet passed\n",
        "shape (conventions export-shape): exports no default; at most 1 runtime names; functions \
         returning /^R$/ or /^S$/\n",
        "loose (conventions export-shape): exports anything\n",
        "legacy (conventions frozen): its folder is frozen: no file may be added\n",
        "keys (conventions call-matches-export): the name argument 0 of each t() call holds is \
         exported by locales/*.ts, more/*.ts\n",
    ] {
        assert!(out.contains(says), "{says}\n{out}");
    }
}

#[test]
fn check_counts_deadlines_from_the_day_it_is_given() {
    let dir = project(
        r#"{ "conventions": { "rules": [
            { "type": "metadata", "id": "expires", "roots": "src", "deadline": ["remove-by"] }
        ] } }"#,
        &[("src/a.ts", "// sugomi-remove-by: 2026-12-01\n")],
    );
    assert_eq!(check(dir.path(), &["--as-of", "2026-12-01"], "").0, 0);
    let (code, out, _) = check(dir.path(), &["--as-of", "2026-12-02"], "");
    assert_eq!(code, 1);
    assert!(
        out.contains("`remove-by` was `2026-12-01`, 1 days ago"),
        "{out}"
    );
    assert_eq!(check(dir.path(), &["--as-of", "x"], "").0, 2);
}

#[test]
fn describe_says_which_directives_narrow_a_layers_rule() {
    let dir = project(
        r#"{ "layers": {
            "forbid": [{ "id": "client", "from": "app", "to": "db", "whenDeclaring": ["use client"] }],
            "allow": [{ "id": "server", "from": "app", "only": "lib", "whenNotDeclaring": ["use client", "use dom"] }],
            "reaching": [{ "id": "both", "from": "app", "to": "db", "whenDeclaring": ["use client"], "whenNotDeclaring": ["use dom"] }]
        } }"#,
        &[],
    );
    let (_, out, _) = run(dir.path(), &["describe", "app/page.tsx"]);
    for says in [
        "client (layers forbid): may not import db, when it opens with \"use client\"\n",
        "server (layers allow): may import only lib, when it does not open with \"use client\" or \"use dom\"\n",
        "both (layers reaching): may not reach db, even through other files, when it opens with \"use client\" and does not open with \"use dom\"\n",
    ] {
        assert!(out.contains(says), "{says}\n{out}");
    }
}

#[test]
fn a_hook_run_in_a_container_reads_the_host_path_from_the_cwd_of_the_payload() {
    // The harness runs on the host and sends host paths; sugomi runs where the repo is /app.
    let dir = fixture();
    let root = dir.path();
    let host = if cfg!(windows) {
        "C:\\host\\repo"
    } else {
        "/host/repo"
    };
    let path = if cfg!(windows) {
        "C:\\host\\repo\\src\\domain\\model.ts"
    } else {
        "/host/repo/src/domain/model.ts"
    };
    let event = |path: &str| {
        json!({"hook_event_name": "PreToolUse", "tool_name": "Write", "cwd": host,
               "tool_input": {"file_path": path, "content": "import '../service/user.service';"}})
    };
    let answer = hook(root, event(path)).unwrap();
    assert_eq!(answer["hookSpecificOutput"]["permissionDecision"], "deny");
    let elsewhere = if cfg!(windows) {
        "C:\\other\\a.ts"
    } else {
        "/other/a.ts"
    };
    let answer = hook(root, event(elsewhere)).unwrap();
    assert!(
        answer["systemMessage"]
            .as_str()
            .unwrap()
            .ends_with("is outside the project"),
        "{answer}"
    );
}

#[test]
fn agent_guide_takes_a_scope_and_kinds() {
    let dir = fixture();
    let root = dir.path();
    let ids = |args: &[&str]| -> Vec<String> {
        let mut args = args.to_vec();
        args.push("--json");
        let (code, out, err) = run(root, &args);
        assert_eq!((code, err.as_str()), (0, ""), "{args:?}");
        let answer: Value = serde_json::from_str(&out).unwrap();
        (answer["rules"].as_array().unwrap().iter())
            .map(|rule| rule["id"].as_str().unwrap().to_string())
            .collect()
    };
    // What can fire in src/domain: the rules on it, on a folder that holds it, and on files in it.
    assert_eq!(
        ids(&["agent-guide", "--scope", "src/domain"]),
        ["pure", "no-axios", "only-domain", "loops", "shape", "env"]
    );
    assert_eq!(ids(&["agent-guide", "--scope", "./src/lib/"]).len(), 7);
    assert_eq!(
        ids(&["agent-guide", "--kind", "cycles,presence"]),
        ["loops", "lib-index"]
    );
    // archwarden's names of the kinds of layers.
    assert_eq!(
        ids(&[
            "agent-guide",
            "--kind",
            "import-boundary",
            "--kind",
            "import-cycle"
        ]),
        ["pure", "no-axios", "only-domain", "no-reach", "loops"]
    );
    assert_eq!(
        ids(&[
            "agent-guide",
            "--scope",
            "src/domain",
            "--kind",
            "import-boundary"
        ]),
        ["pure", "no-axios", "only-domain"]
    );
    let (code, out, _) = run(
        root,
        &[
            "agent-guide",
            "--scope",
            "src/controller",
            "--kind",
            "naming",
        ],
    );
    assert_eq!(code, 0);
    assert!(!out.contains("###"), "{out}");
    let (code, _, err) = run(root, &["agent-guide", "--kind", "nope"]);
    assert_eq!(code, 2);
    assert!(
        err.starts_with("error: no rule has the kind `nope`; the kinds are "),
        "{err}"
    );
    for args in [&["agent-guide", "--scope"][..], &["agent-guide", "--kind"]] {
        assert_eq!(run(root, args).0, 2, "{args:?}");
    }
}

#[test]
fn hooks_install_brings_the_command_of_an_older_install_up_to_date() {
    let old =
        json!([{"type": "command", "command": "./node_modules/.bin/sugomi hook claude-code"}]);
    let settings = json!({"hooks": {
        "PreToolUse": [{"hooks": old, "matcher": "Write|Edit|MultiEdit"}],
        "SessionStart": [{"hooks": old}],
        "Stop": [{"hooks": [{"type": "command", "command": "mine"}]}, {"hooks": old}],
    }});
    let dir = project(
        "{}",
        &[
            ("node_modules/.bin/sugomi", ""),
            (".claude/settings.json", &settings.to_string()),
        ],
    );
    let root = dir.path();
    let (code, out, _) = run(root, &["hooks", "install", "--claude-code"]);
    assert_eq!(code, 0);
    assert!(out.starts_with("Wrote the hooks of sugomi"), "{out}");
    let new = json!([{"type": "command",
        "command": "\"$CLAUDE_PROJECT_DIR\"/node_modules/.bin/sugomi hook claude-code"}]);
    let read: Value =
        serde_json::from_str(&std::fs::read_to_string(root.join(".claude/settings.json")).unwrap())
            .unwrap();
    assert_eq!(
        read["hooks"],
        json!({
            "PreToolUse": [{"hooks": new, "matcher": "Write|Edit|MultiEdit"}],
            "SessionStart": [{"hooks": new}],
            "Stop": [{"hooks": [{"type": "command", "command": "mine"}]}, {"hooks": new}],
        })
    );
}

#[test]
fn a_hook_finds_the_root_of_the_project_from_a_folder_of_it() {
    let dir = fixture();
    let root = dir.path();
    let folder = root.join("src/domain");
    // Claude Code says where the project is.
    assert_eq!(
        sugomi::hook::project_root(&folder, Some(root.as_os_str())),
        root
    );
    // Without it (another harness, or by hand), the nearest folder holding sugomi.json.
    assert_eq!(sugomi::hook::project_root(&folder, None), root);
    assert_eq!(
        sugomi::hook::project_root(&folder, Some(std::ffi::OsStr::new(""))),
        root
    );
    // Without a sugomi.json above it, where it runs.
    let elsewhere = tempfile::tempdir().unwrap();
    assert_eq!(
        sugomi::hook::project_root(elsewhere.path(), None),
        elsewhere.path()
    );
}

#[test]
fn the_binary_runs_a_hook_from_a_folder_of_the_project() {
    let dir = fixture();
    let root = dir.path();
    let event = json!({"hook_event_name": "PreToolUse", "tool_name": "Write",
        "tool_input": {"file_path": root.join("src/domain/model.ts").to_str().unwrap(),
                       "content": "import '../service/user.service';"}});
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_sugomi"))
        .args(["hook", "claude-code"])
        .current_dir(root.join("src/domain"))
        .env_remove("CLAUDE_PROJECT_DIR")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    use std::io::Write;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(event.to_string().as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    let answer: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        answer["hookSpecificOutput"]["permissionDecision"], "deny",
        "{answer}"
    );
}

#[cfg(unix)]
#[test]
fn a_hook_judges_a_path_through_a_symbolic_link_to_the_project() {
    // On macOS the temporary folders are under /var, a link to /private/var: the harness sends
    // the path through the link, and the root of the project is where it leads.
    let dir = fixture();
    let root = dunce::canonicalize(dir.path()).unwrap();
    let links = tempfile::tempdir().unwrap();
    let link = links.path().join("repo");
    std::os::unix::fs::symlink(&root, &link).unwrap();
    for file in ["src/domain/model.ts", "src/domain/new.ts"] {
        let event = json!({"hook_event_name": "PreToolUse", "tool_name": "Write",
            "tool_input": {"file_path": link.join(file).to_str().unwrap(),
                           "content": "import '../service/user.service';"}});
        let answer = hook(&root, event).unwrap();
        assert_eq!(
            answer["hookSpecificOutput"]["permissionDecision"], "deny",
            "{file}: {answer}"
        );
    }
}

/// What `sugomi hook <harness>` answers to `event`, parsed; `None` when it says nothing.
fn harness(root: &Path, name: &str, event: Value) -> Option<Value> {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let args = [name.to_string()];
    let input = event.to_string();
    let code = sugomi::hook::run(&args, root, &mut input.as_bytes(), &mut out, &mut err);
    assert_eq!((code, err.as_slice()), (0, &b""[..]));
    let out = String::from_utf8(out).unwrap();
    (!out.is_empty()).then(|| serde_json::from_str(&out).unwrap())
}

#[test]
fn the_gemini_hook_refuses_a_write_or_a_replace_that_breaks_a_rule() {
    let dir = fixture();
    let root = dir.path();
    let path = root.join("src/domain/model.ts");
    let path = path.to_str().unwrap();
    let before_tool = |tool: &str, input: Value| json!({"hook_event_name": "BeforeTool", "tool_name": tool, "tool_input": input});
    let answer = harness(
        root,
        "gemini",
        before_tool(
            "write_file",
            json!({"file_path": path, "content": "import '../service/user.service';"}),
        ),
    )
    .unwrap();
    assert_eq!(answer["decision"], "deny");
    let reason = answer["reason"].as_str().unwrap();
    assert!(
        reason.starts_with("sugomi: this write breaks the rules of src/domain/model.ts:"),
        "{reason}"
    );
    assert!(reason.contains("[pure] (why: no I/O)"), "{reason}");
    let replace = |old: &str, new: &str, all: bool| {
        before_tool(
            "replace",
            json!({"file_path": path, "instruction": "x", "old_string": old, "new_string": new, "allow_multiple": all}),
        )
    };
    let answer = harness(
        root,
        "gemini",
        replace("export const model = 1;", "import 'axios';", false),
    )
    .unwrap();
    assert_eq!(
        answer["systemMessage"],
        "sugomi: this write is allowed, with these findings:\n  src/domain/model.ts:1 imports \
         axios [no-axios]"
    );
    let answer = harness(
        root,
        "gemini",
        replace(
            "export const model = 1;",
            "import '../service/user.service';",
            true,
        ),
    );
    assert_eq!(answer.unwrap()["decision"], "deny");
    assert_eq!(harness(root, "gemini", replace("= 1", "= 2", false)), None);
    let read = before_tool("read_file", json!({"file_path": path}));
    assert_eq!(harness(root, "gemini", read), None);
    let start = harness(
        root,
        "gemini",
        json!({"hook_event_name": "SessionStart", "source": "startup"}),
    )
    .unwrap();
    let context = start["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap();
    assert!(context.starts_with("This repository keeps"), "{context}");
    assert_eq!(start["hookSpecificOutput"].as_object().unwrap().len(), 1);
}

/// An `apply_patch` of Codex, as its `PreToolUse` hook receives it.
fn patch(cwd: &Path, patch: &str) -> Value {
    json!({"hook_event_name": "PreToolUse", "tool_name": "apply_patch", "cwd": cwd.to_str().unwrap(),
           "tool_input": {"command": format!("*** Begin Patch\n{patch}*** End Patch\n")}})
}

#[test]
fn the_codex_hook_judges_each_file_of_a_patch_as_the_patch_would_leave_it() {
    let dir = fixture();
    let root = dir.path();
    let denied = |answer: Option<Value>| {
        let output = answer.unwrap()["hookSpecificOutput"].clone();
        assert_eq!(output["permissionDecision"], "deny");
        output["permissionDecisionReason"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let reason = denied(harness(
        root,
        "codex",
        patch(
            root,
            "*** Update File: src/domain/model.ts\n@@\n-export const model = 1;\n+import '../service/user.service';\n",
        ),
    ));
    assert!(
        reason.starts_with("sugomi: this write breaks the rules of src/domain/model.ts:"),
        "{reason}"
    );
    // A new file, a file moved, and a path from the folder the session is in.
    let reason = denied(harness(
        root,
        "codex",
        patch(
            root,
            "*** Add File: src/domain/new.ts\n+import '../service/user.service';\n+export const n = 1;\n\
             *** Update File: src/lib/other.ts\n*** Move to: src/domain/moved.ts\n@@ export const other = 1;\n+import '../service/user.service';\n*** End of File\n",
        ),
    ));
    assert!(reason.contains("src/domain/new.ts:1 imports"), "{reason}");
    assert!(reason.contains("src/domain/moved.ts:2 imports"), "{reason}");
    denied(harness(
        root,
        "codex",
        patch(
            &root.join("src"),
            "*** Add File: domain/other.ts\n+import '../service/user.service';\n",
        ),
    ));
    // A clean patch, a deletion, and a hunk that does not apply (Codex refuses it) say nothing.
    let quiet = "*** Update File: src/domain/model.ts\n@@\n-export const model = 1;\n+export const model = 2;\n\
                 *** Delete File: src/lib/other.ts\n\
                 *** Update File: src/controller/log.ts\n@@\n-not there\n+import '../domain/model';\n";
    assert_eq!(harness(root, "codex", patch(root, quiet)), None);
    let answer = harness(
        root,
        "codex",
        patch(root, "*** Add File: src/domain/m.ts\n+import 'axios';\n"),
    );
    assert_eq!(
        answer.unwrap()["systemMessage"],
        "sugomi: this write is allowed, with these findings:\n  src/domain/m.ts:1 imports axios [no-axios]"
    );
    let shell = json!({"hook_event_name": "PreToolUse", "tool_name": "Bash", "tool_input": {"command": "ls"}});
    assert_eq!(harness(root, "codex", shell), None);
    let start = harness(
        root,
        "codex",
        json!({"hook_event_name": "SessionStart", "source": "startup"}),
    )
    .unwrap();
    assert_eq!(start["hookSpecificOutput"]["hookEventName"], "SessionStart");
    assert!(start["hookSpecificOutput"]["additionalContext"].is_string());
}

#[test]
fn the_cursor_hook_tells_the_rules_when_a_session_starts() {
    let dir = fixture();
    let root = dir.path();
    let start = harness(
        root,
        "cursor",
        json!({"hook_event_name": "sessionStart", "session_id": "s"}),
    )
    .unwrap();
    let context = start["additional_context"].as_str().unwrap();
    assert!(context.starts_with("This repository keeps"), "{context}");
    let other = json!({"hook_event_name": "preToolUse", "tool_name": "Write", "tool_input": {}});
    assert_eq!(harness(root, "cursor", other), None);
    let empty = project("{}", &[]);
    let start = json!({"hook_event_name": "sessionStart"});
    assert_eq!(harness(empty.path(), "cursor", start), None);
}

#[test]
fn hooks_install_writes_the_hooks_and_mcp_server_of_gemini_cursor_and_codex() {
    let dir = project(
        "{}",
        &[
            ("node_modules/.bin/sugomi", ""),
            (
                ".gemini/settings.json",
                r#"{"theme": "dark", "mcpServers": {"other": {"command": "x"}}}"#,
            ),
            (
                ".cursor/mcp.json",
                r#"{"mcpServers": {"other": {"command": "x"}}}"#,
            ),
            (
                ".codex/config.toml",
                "# my settings\nmodel = \"o3\"\n\n[mcp_servers.other]\ncommand = \"x\"\n",
            ),
        ],
    );
    let root = dir.path();
    let read = |file: &str| {
        serde_json::from_str::<Value>(&std::fs::read_to_string(root.join(file)).unwrap()).unwrap()
    };
    let server = json!({"command": "./node_modules/.bin/sugomi", "args": ["mcp"]});

    let (code, out, _) = run(root, &["hooks", "install", "--gemini"]);
    assert_eq!(code, 0);
    assert!(
        out.starts_with("Wrote the hooks of sugomi in .gemini/settings.json"),
        "{out}"
    );
    assert!(out.contains("Gemini CLI"), "{out}");
    let hook = json!([{"type": "command", "command": "\"$GEMINI_PROJECT_DIR\"/node_modules/.bin/sugomi hook gemini"}]);
    assert_eq!(
        read(".gemini/settings.json"),
        json!({"theme": "dark",
               "mcpServers": {"other": {"command": "x"}, "sugomi": server},
               "hooks": {"BeforeTool": [{"hooks": hook, "matcher": "write_file|replace"}],
                         "SessionStart": [{"hooks": hook}]}})
    );
    let (code, out, _) = run(root, &["hooks", "install", "--gemini"]);
    assert_eq!(
        (code, out.as_str()),
        (
            0,
            "The hooks of sugomi are already in .gemini/settings.json.\n"
        )
    );

    let (code, out, _) = run(root, &["hooks", "install", "--cursor"]);
    assert_eq!(code, 0);
    assert!(
        out.starts_with("Wrote the hooks of sugomi in .cursor/hooks.json"),
        "{out}"
    );
    assert_eq!(
        read(".cursor/hooks.json"),
        json!({"version": 1, "hooks": {"sessionStart": [{"command": "./node_modules/.bin/sugomi hook cursor"}]}})
    );
    assert_eq!(
        read(".cursor/mcp.json"),
        json!({"mcpServers": {"other": {"command": "x"}, "sugomi": server}})
    );
    let (_, out, _) = run(root, &["hooks", "install", "--cursor"]);
    assert_eq!(
        out,
        "The hooks of sugomi are already in .cursor/hooks.json.\n"
    );

    let (code, out, _) = run(root, &["hooks", "install", "--codex"]);
    assert_eq!(code, 0);
    assert!(
        out.starts_with("Wrote the hooks of sugomi in .codex/hooks.json"),
        "{out}"
    );
    assert!(
        out.contains("/hooks"),
        "Codex runs a hook once it is trusted: {out}"
    );
    let hook = json!([{"type": "command", "command": "\"$(git rev-parse --show-toplevel)\"/node_modules/.bin/sugomi hook codex"}]);
    assert_eq!(
        read(".codex/hooks.json"),
        json!({"hooks": {"PreToolUse": [{"hooks": hook, "matcher": "apply_patch"}],
                         "SessionStart": [{"hooks": hook}], "Stop": [{"hooks": hook}]}})
    );
    let toml = std::fs::read_to_string(root.join(".codex/config.toml")).unwrap();
    assert_eq!(
        toml,
        "# my settings\nmodel = \"o3\"\n\n[mcp_servers.other]\ncommand = \"x\"\n\n\
         [mcp_servers.sugomi]\ncommand = \"./node_modules/.bin/sugomi\"\nargs = [\"mcp\"]\n"
    );
    let (_, out, _) = run(root, &["hooks", "install", "--codex"]);
    assert_eq!(
        out,
        "The hooks of sugomi are already in .codex/hooks.json.\n"
    );

    // Removing them leaves each file as it was.
    for harness in ["--gemini", "--cursor", "--codex"] {
        let (code, out, _) = run(root, &["hooks", "remove", harness]);
        assert_eq!(code, 0);
        assert!(out.starts_with("Removed the hooks of sugomi"), "{out}");
    }
    assert_eq!(
        read(".gemini/settings.json"),
        json!({"theme": "dark", "mcpServers": {"other": {"command": "x"}}})
    );
    assert_eq!(read(".cursor/hooks.json"), json!({"version": 1}));
    assert_eq!(
        std::fs::read_to_string(root.join(".codex/config.toml")).unwrap(),
        "# my settings\nmodel = \"o3\"\n\n[mcp_servers.other]\ncommand = \"x\"\n"
    );
    let (_, out, _) = run(root, &["hooks", "remove", "--codex"]);
    assert_eq!(out, "The hooks of sugomi are not in .codex/hooks.json.\n");
}

#[test]
fn hooks_of_codex_report_a_config_toml_they_cannot_read_and_add_a_server_to_none() {
    let bare = project("{}", &[]);
    let (code, _, _) = run(bare.path(), &["hooks", "install", "--codex"]);
    assert_eq!(code, 0);
    assert_eq!(
        std::fs::read_to_string(bare.path().join(".codex/config.toml")).unwrap(),
        "[mcp_servers.sugomi]\ncommand = \"sugomi\"\nargs = [\"mcp\"]\n"
    );
    let hooks = std::fs::read_to_string(bare.path().join(".codex/hooks.json")).unwrap();
    assert!(
        hooks.contains(r#""command": "sugomi hook codex""#),
        "{hooks}"
    );
    // A server between other tables is taken out alone.
    std::fs::write(
        bare.path().join(".codex/config.toml"),
        "[mcp_servers.sugomi]\ncommand = \"sugomi\"\nargs = [\"mcp\"]\n\n[profiles.x]\nmodel = \"y\"\n",
    )
    .unwrap();
    let (code, _, _) = run(bare.path(), &["hooks", "remove", "--codex"]);
    assert_eq!(code, 0);
    assert_eq!(
        std::fs::read_to_string(bare.path().join(".codex/config.toml")).unwrap(),
        "[profiles.x]\nmodel = \"y\"\n"
    );
    let broken = project("{}", &[(".codex/config.toml", "not = = toml")]);
    let (code, _, err) = run(broken.path(), &["hooks", "install", "--codex"]);
    assert_eq!(code, 2);
    assert!(
        err.starts_with("error: .codex/config.toml is not TOML"),
        "{err}"
    );
    let dir_toml = project("{}", &[(".codex/config.toml/x", "")]);
    assert_eq!(run(dir_toml.path(), &["hooks", "install", "--codex"]).0, 2);
    let codex_file = project("{}", &[(".codex", "a file")]);
    assert_eq!(
        run(codex_file.path(), &["hooks", "install", "--codex"]).0,
        2
    );
}

#[test]
fn each_harness_says_where_it_gives_the_root_and_wrong_arguments_say_how_to_call() {
    use sugomi::hook::Harness;
    let dir = |name: &str| Harness::named(name).and_then(Harness::project_dir);
    assert_eq!(dir("claude-code"), Some("CLAUDE_PROJECT_DIR"));
    assert_eq!(dir("gemini"), Some("GEMINI_PROJECT_DIR"));
    assert_eq!(
        (dir("codex"), dir("cursor"), dir("vim")),
        (None, None, None)
    );
    let root = project("{}", &[]);
    let (code, _, err) = run(root.path(), &["hook", "codex", "extra"]);
    assert_eq!((code, err), (2, format!("{}\n", sugomi::hook::USAGE)));
    let (code, _, err) = run(root.path(), &["hooks", "install", "--vim"]);
    assert_eq!((code, err), (2, format!("{}\n", sugomi::hook::HOOKS_USAGE)));
}

#[test]
fn the_codex_hook_reads_an_absolute_path_of_a_patch_as_it_is() {
    let dir = fixture();
    let root = dir.path();
    let file = root.join("src/domain/abs.ts");
    let body = format!(
        "*** Add File: {}\n+import '../service/user.service';\n",
        file.display()
    );
    let answer = harness(root, "codex", patch(&root.join("src"), &body)).unwrap();
    assert_eq!(answer["hookSpecificOutput"]["permissionDecision"], "deny");
}

#[test]
fn hooks_of_cursor_mend_keys_of_the_wrong_type_and_codex_leaves_an_empty_config_empty() {
    for hooks in [r#"{"hooks": 1}"#, r#"{"hooks": {"sessionStart": "x"}}"#] {
        let dir = project("{}", &[(".cursor/hooks.json", hooks)]);
        let (code, _, _) = run(dir.path(), &["hooks", "install", "--cursor"]);
        assert_eq!(code, 0);
        let written = std::fs::read_to_string(dir.path().join(".cursor/hooks.json")).unwrap();
        let written: Value = serde_json::from_str(&written).unwrap();
        assert_eq!(
            written["hooks"],
            json!({"sessionStart": [{"command": "sugomi hook cursor"}]})
        );
    }
    let bare = project("{}", &[]);
    run(bare.path(), &["hooks", "install", "--codex"]);
    let (code, _, _) = run(bare.path(), &["hooks", "remove", "--codex"]);
    assert_eq!(code, 0);
    assert_eq!(
        std::fs::read_to_string(bare.path().join(".codex/config.toml")).unwrap(),
        ""
    );
}

#[test]
fn session_start_names_the_hotspots_when_git_knows_them() {
    let dir = fixture();
    let root = dir.path();
    let context = || {
        let answer = hook(root, json!({"hook_event_name": "SessionStart"})).unwrap();
        answer["hookSpecificOutput"]["additionalContext"]
            .as_str()
            .unwrap()
            .to_string()
    };
    assert!(!context().contains("hotspots"), "not a repository");
    git(root, &["init", "-q"]);
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "init"]);
    std::fs::write(
        root.join("src/domain/model.ts"),
        "export const model = a ? 1 : 2;",
    )
    .unwrap();
    git(root, &["commit", "-qam", "two"]);
    let context = context();
    assert!(
        context.ends_with(
            "\n\nThe files that change most and are the most complex (`sugomi hotspots`), \
             where a change needs the most care:\n\
             - src/domain/model.ts: 2 commits, complexity 2\n\
             - src/config/env.ts: 1 commit, complexity 1\n\
             - src/controller/a.ts: 1 commit, complexity 1\n\
             - src/controller/log.ts: 1 commit, complexity 1\n\
             - src/lib/other.ts: 1 commit, complexity 1"
        ),
        "{context}"
    );
}

#[test]
fn the_pre_write_hook_refuses_a_write_that_pushes_a_module_over_its_budget() {
    let dir = project(
        r#"{ "metrics": { "budgets": [
            { "id": "core-is-stable", "modules": "src/core", "maxCe": 0, "why": "the core is depended on" },
            { "id": "util-callers", "modules": "src/util", "maxCa": 1 },
            { "id": "app-ce", "modules": "src/app", "maxCe": 1, "level": "warn" },
            { "id": "legacy", "modules": "src/legacy", "maxCe": 0, "maxInstability": 0.5 }
        ] } }"#,
        &[
            ("src/core/a.ts", "export const a = 1;"),
            ("src/util/u.ts", "export const u = 1;"),
            ("src/app/x.ts", "import '../util/u';"),
            ("src/legacy/l.ts", "import '../core/a';"),
        ],
    );
    let root = dir.path();
    // The coupling a write adds, to its own module and to the ones it imports, is judged.
    let answer = hook(root, write(root, "src/core/a.ts", "import '../util/u';")).unwrap();
    let reason = answer["hookSpecificOutput"]["permissionDecisionReason"]
        .as_str()
        .unwrap();
    assert!(
        reason.starts_with(
            "sugomi: this write breaks the rules of src/core/a.ts:\n  src/core has Ce 1, over its \
             budget of 0 [core-is-stable] (why: the core is depended on)\n  src/util has Ca 2, \
             over its budget of 1 [util-callers]\n"
        ),
        "{reason}"
    );
    // A module over its budget before the write is judged only when the write makes it worse.
    let unchanged = "import '../core/a';\nexport const l = 1;";
    assert_eq!(hook(root, write(root, "src/legacy/l.ts", unchanged)), None);
    let answer = hook(
        root,
        write(
            root,
            "src/legacy/l.ts",
            "import '../core/a';\nimport '../app/x';",
        ),
    )
    .unwrap();
    let reason = answer["hookSpecificOutput"]["permissionDecisionReason"]
        .as_str()
        .unwrap();
    assert!(
        reason.contains("  src/legacy has Ce 2, over its budget of 0 [legacy]\n"),
        "{reason}"
    );
    // A budget of level warn is said without blocking, of a file not written yet too.
    let answer = hook(root, write(root, "src/app/y.ts", "import '../core/a';")).unwrap();
    assert_eq!(
        answer["systemMessage"],
        "sugomi: this write is allowed, with these findings:\n  src/app has Ce 2, over its budget \
         of 1 [app-ce]"
    );
    // Without the text of a write, check --file judges the coupling the file's imports add.
    let (code, out, _) = check(root, &["--file", "src/legacy/l.ts"], "");
    assert_eq!(code, 1);
    assert!(
        out.starts_with("src/legacy has Ce 1, over its budget of 0 (legacy)\n"),
        "{out}"
    );
}
