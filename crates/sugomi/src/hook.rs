//! `sugomi hook claude-code`: what Claude Code runs on its hooks, the event as JSON on stdin; and
//! `sugomi hooks install|remove --claude-code`, which writes them in `.claude/settings.json` with
//! the MCP server in `.mcp.json`.
//!
//! The hook never blocks by failing: an unreadable event, a broken config or a path outside the
//! project allow the write, and say that sugomi did not check it. Blocking is a decision carried
//! in the answer, never a side effect of something going wrong.

use std::io::{Read, Write};
use std::path::Path;

use serde_json::{Map, Value, json};
use sugomi_core::findings::{Finding, Level};

use crate::check::{concerns, relative};
use crate::rules::Rules;

pub const USAGE: &str = "usage: sugomi hook claude-code";

pub const HOOKS_USAGE: &str = "usage: sugomi hooks install|remove --claude-code";

const HOOKS_HELP: &str = "sugomi hooks install --claude-code writes three hooks in \
.claude/settings.json, all running `sugomi hook claude-code`, and the sugomi MCP server in \
.mcp.json:

  PreToolUse   (Write|Edit|MultiEdit)  refuses a write that breaks a rule, judged on the file as
                                       the write would leave it
  SessionStart (no matcher)            tells the agent which rules govern the repository
  Stop         (no matcher)            reports what the turn's changes broke, without blocking

It edits only the hooks and mcpServers keys, keeps the hooks you wrote, and does nothing when the \
hooks are there already. sugomi hooks remove --claude-code takes them out again. Claude Code \
reads its settings at startup: the hooks run from the next session on.";

const MATCHER: &str = "Write|Edit|MultiEdit";

/// The root of the project a hook runs for. The harness starts a hook where the session is, which
/// may be a folder of the project: the root is `project_dir` when the harness gives it
/// (`CLAUDE_PROJECT_DIR`), else the nearest folder above `cwd` that holds a sugomi.json, else `cwd`.
pub fn project_root(cwd: &Path, project_dir: Option<&std::ffi::OsStr>) -> std::path::PathBuf {
    match project_dir.filter(|dir| !dir.is_empty()) {
        Some(dir) => dir.into(),
        None => cwd
            .ancestors()
            .find(|dir| dir.join("sugomi.json").is_file())
            .unwrap_or(cwd)
            .to_path_buf(),
    }
}

/// Runs `sugomi hook <args>` in `root`, reading the event from `input`; its exit code.
pub fn run(
    args: &[String],
    root: &Path,
    input: &mut dyn Read,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    if args != ["claude-code"] {
        let _ = writeln!(err, "{USAGE}");
        return 2;
    }
    let mut payload = String::new();
    let _ = input.read_to_string(&mut payload);
    if let Some(answer) = answer(root, &payload) {
        let _ = writeln!(out, "{answer}");
    }
    0
}

fn unchecked(why: &str) -> Value {
    json!({"systemMessage": format!("sugomi did not check this write: {why}")})
}

/// The answer to an event of Claude Code, or `None` when there is nothing to say.
pub fn answer(root: &Path, payload: &str) -> Option<Value> {
    let Ok(event) = serde_json::from_str::<Value>(payload) else {
        return Some(unchecked("the event is not JSON"));
    };
    match event["hook_event_name"].as_str() {
        Some("PreToolUse") => pre_tool_use(root, &event),
        Some("SessionStart") => session_start(root),
        Some("Stop") => stop(root),
        _ => None,
    }
}

/// The text the file would have after the tool's write, or `None` when the write would not
/// happen (an edit whose old text is not in the file, which the harness refuses anyway).
fn written(root: &Path, file: &str, tool: &str, input: &Value) -> Option<String> {
    if tool == "Write" {
        return Some(input["content"].as_str().unwrap_or_default().to_string());
    }
    let edits = match tool {
        "MultiEdit" => input["edits"].as_array().cloned().unwrap_or_default(),
        _ => vec![input.clone()],
    };
    let mut text = std::fs::read_to_string(root.join(file)).unwrap_or_default();
    for edit in edits {
        let old = edit["old_string"].as_str().unwrap_or_default();
        let new = edit["new_string"].as_str().unwrap_or_default();
        if !text.contains(old) {
            return None;
        }
        text = match edit["replace_all"].as_bool() == Some(true) {
            true => text.replace(old, new),
            false => text.replacen(old, new, 1),
        };
    }
    Some(text)
}

fn line(finding: &Finding) -> String {
    let at = finding
        .line
        .map_or(finding.file.clone(), |l| format!("{}:{l}", finding.file));
    let why = finding
        .why
        .as_deref()
        .map_or(String::new(), |why| format!(" (why: {why})"));
    format!("  {at} {} [{}]{why}", finding.message, finding.rule)
}

/// `path` from the root of the project. sugomi may run where the project is somewhere else than
/// where the harness sees it (in a container, at `/app`): a path under the `cwd` of the payload
/// is read from there.
fn inside(root: &Path, cwd: Option<&str>, path: &str) -> Result<String, String> {
    relative(root, path).or_else(|why| {
        let host = cwd.map(Path::new).ok_or(why.clone())?;
        let file = Path::new(path).strip_prefix(host).map_err(|_| why)?;
        relative(root, &file.to_string_lossy())
    })
}

fn pre_tool_use(root: &Path, event: &Value) -> Option<Value> {
    let tool = event["tool_name"].as_str().unwrap_or_default();
    let input = &event["tool_input"];
    let path = input["file_path"].as_str()?;
    let file = match inside(root, event["cwd"].as_str(), path) {
        Ok(file) => file,
        Err(why) => return Some(unchecked(&why)),
    };
    let text = written(root, &file, tool, input)?;
    let rules = match Rules::load(root) {
        Ok(rules) => rules,
        Err(why) => return Some(unchecked(&why)),
    };
    let checked = crate::check::file(&rules, root, &file, Some(&text)).and_then(|mut checked| {
        let baseline = sugomi_core::baseline::load(root)?.unwrap_or_default();
        checked.findings.retain(|f| !baseline.accepts(f));
        let findings = std::mem::take(&mut checked.findings);
        let planted = Some((file.as_str(), text.as_str()));
        checked.findings = sugomi_core::allow::split(root, findings, planted).0;
        Ok(checked)
    });
    let checked = match checked {
        Ok(checked) => checked,
        Err(why) => return Some(unchecked(&why)),
    };
    // A folder that misses a required file was missing it before this write: the write does
    // not break it, and refusing it would leave no order to create the folder's files in.
    let (notes, findings): (Vec<&Finding>, Vec<&Finding>) =
        (checked.findings.iter()).partition(|f| f.file != file && f.level == Level::Error);
    let (errors, warnings): (Vec<&Finding>, Vec<&Finding>) =
        findings.into_iter().partition(|f| f.level == Level::Error);
    let mut said: Vec<String> = Vec::new();
    if !warnings.is_empty() || !notes.is_empty() {
        said.push("sugomi: this write is allowed, with these findings:".to_string());
        said.extend(warnings.iter().chain(&notes).map(|f| line(f)));
    }
    for specifier in &checked.unresolved {
        said.push(format!(
            "  `{specifier}` did not resolve, so the layers rules did not see it"
        ));
    }
    if !errors.is_empty() {
        let mut reason = vec![format!("sugomi: this write breaks the rules of {file}:")];
        reason.extend(errors.iter().map(|f| line(f)));
        reason.push(
            "Change the write to keep the rules; `sugomi explain <rule>` says what a rule is \
             for. If a rule is wrong, or this line should be an exception, ask the user before \
             you change sugomi.json or add a `// sugomi-allow <rule>: reason` comment."
                .to_string(),
        );
        reason.extend(said);
        return Some(json!({"hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "permissionDecision": "deny",
            "permissionDecisionReason": reason.join("\n"),
        }}));
    }
    (!said.is_empty()).then(|| json!({"systemMessage": said.join("\n")}))
}

fn session_start(root: &Path) -> Option<Value> {
    let rules = Rules::load(root).ok()?;
    let about = rules.about();
    if about.is_empty() {
        return None;
    }
    let mut text = vec![format!(
        "This repository keeps {} architecture rules in sugomi.json, checked on every write. \
         Before you create or move a file, run `sugomi describe <path>` (or the describe MCP \
         tool) for the rules that apply to it, and `sugomi scaffold <path>` for the shape it \
         must have; `sugomi explain <rule>` says why a rule exists. The rules:",
        about.len()
    )];
    for rule in &about {
        let why = rule.why.map_or(String::new(), |why| format!(": {why}"));
        text.push(format!(
            "- {} ({} {}, {}){why}",
            rule.id,
            rule.command,
            rule.kind,
            rule.scope.join(", ")
        ));
    }
    Some(json!({"hookSpecificOutput": {
        "hookEventName": "SessionStart",
        "additionalContext": text.join("\n"),
    }}))
}

fn stop(root: &Path) -> Option<Value> {
    let changed = sugomi_core::changes::since(root, "HEAD").ok()?;
    let rules = Rules::load(root).ok()?;
    let findings = rules.findings(root).ok()?;
    let baseline = sugomi_core::baseline::load(root).ok()?.unwrap_or_default();
    let findings = sugomi_core::allow::split(root, findings, None).0;
    let broken: Vec<String> = (findings.iter())
        .filter(|f| f.level == Level::Error && !baseline.accepts(f))
        .filter(|f| changed.iter().any(|file| concerns(&f.file, file)))
        .map(line)
        .collect();
    (!broken.is_empty()).then(|| {
        let mut text = vec!["sugomi: the changes of this turn break these rules:".to_string()];
        text.extend(broken);
        json!({"systemMessage": text.join("\n")})
    })
}

/// How the harness runs sugomi in `root`: the installed binary, else npx in a package, else the
/// command on the PATH.
pub fn command(root: &Path) -> &'static str {
    if root.join("node_modules/.bin/sugomi").exists() {
        "./node_modules/.bin/sugomi"
    } else if root.join("package.json").exists() {
        "npx sugomi"
    } else {
        "sugomi"
    }
}

fn read_json(path: &Path) -> Result<Map<String, Value>, String> {
    match std::fs::read_to_string(path) {
        Err(_) => Ok(Map::new()),
        Ok(text) => match serde_json::from_str::<Value>(&text) {
            Ok(Value::Object(map)) => Ok(map),
            _ => Err(format!("{} is not a JSON object", path.display())),
        },
    }
}

fn ours(entry: &Value) -> bool {
    (entry["hooks"].as_array().into_iter().flatten()).any(|hook| {
        hook["command"]
            .as_str()
            .is_some_and(|c| c.ends_with("sugomi hook claude-code"))
    })
}

/// The settings with the hooks of sugomi put in (or taken out), and whether they changed.
pub fn settings(
    mut settings: Map<String, Value>,
    hook: &str,
    install: bool,
) -> (Map<String, Value>, bool) {
    let before = settings.clone();
    let hooks = settings.entry("hooks").or_insert_with(|| json!({}));
    if !hooks.is_object() {
        *hooks = json!({});
    }
    for (event, matcher) in [
        ("PreToolUse", Some(MATCHER)),
        ("SessionStart", None),
        ("Stop", None),
    ] {
        let entries = hooks
            .as_object_mut()
            .expect("an object")
            .entry(event)
            .or_insert_with(|| json!([]));
        if !entries.is_array() {
            *entries = json!([]);
        }
        let entries = entries.as_array_mut().expect("an array");
        let present = entries.iter().any(ours);
        if !install {
            entries.retain(|entry| !ours(entry));
        } else if present {
            // An older install may name sugomi otherwise: it runs as this one would.
            let commands = entries.iter_mut().filter(|entry| ours(entry));
            let commands = commands.flat_map(|entry| entry["hooks"].as_array_mut().expect("ours"));
            for command in commands.filter(|h| {
                h["command"]
                    .as_str()
                    .is_some_and(|c| c.ends_with("sugomi hook claude-code"))
            }) {
                command["command"] = json!(hook);
            }
        } else {
            let mut entry = json!({"hooks": [{"type": "command", "command": hook}]});
            if let Some(matcher) = matcher {
                entry["matcher"] = json!(matcher);
            }
            entries.push(entry);
        }
    }
    let hooks = settings["hooks"].as_object_mut().expect("an object");
    hooks.retain(|_, entries| entries.as_array().is_none_or(|e| !e.is_empty()));
    if hooks.is_empty() {
        settings.remove("hooks");
    }
    let changed = settings != before;
    (settings, changed)
}

/// The `.mcp.json` with the server of sugomi put in (or taken out), and whether it changed.
pub fn mcp(
    mut config: Map<String, Value>,
    command: &str,
    install: bool,
) -> (Map<String, Value>, bool) {
    let before = config.clone();
    let servers = config.entry("mcpServers").or_insert_with(|| json!({}));
    if !servers.is_object() {
        *servers = json!({});
    }
    let servers = servers.as_object_mut().expect("an object");
    match install {
        true if !servers.contains_key("sugomi") => {
            let mut words = command.split(' ');
            let program = words.next().expect("a command");
            let args: Vec<&str> = words.chain(["mcp"]).collect();
            servers.insert("sugomi".into(), json!({"command": program, "args": args}));
        }
        true => {}
        false => {
            servers.remove("sugomi");
        }
    }
    if config["mcpServers"].as_object().is_some_and(Map::is_empty) {
        config.remove("mcpServers");
    }
    let changed = config != before;
    (config, changed)
}

fn write_json(path: &Path, map: Map<String, Value>) -> Result<(), String> {
    let dir = path.parent().expect("a file of the project is in a folder");
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let text = serde_json::to_string_pretty(&Value::Object(map)).expect("JSON") + "\n";
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Runs `sugomi hooks <args>` in `root`; its exit code.
pub fn hooks(args: &[String], root: &Path, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let install = match args {
        [arg] if arg == "--help" => {
            let _ = writeln!(out, "{HOOKS_HELP}\n\n{HOOKS_USAGE}");
            return 0;
        }
        [action, harness] if harness == "--claude-code" && action == "install" => true,
        [action, harness] if harness == "--claude-code" && action == "remove" => false,
        _ => {
            let _ = writeln!(err, "{HOOKS_USAGE}");
            return 2;
        }
    };
    let command = command(root);
    // A hook runs where the session is, the MCP server at the root: the hook names the binary of
    // the project from its root.
    let hook = match command.strip_prefix("./") {
        Some(path) => format!("\"$CLAUDE_PROJECT_DIR\"/{path} hook claude-code"),
        None => format!("{command} hook claude-code"),
    };
    let (settings_path, mcp_path) = (root.join(".claude/settings.json"), root.join(".mcp.json"));
    let done = read_json(&settings_path).and_then(|current| {
        let mcp_current = read_json(&mcp_path)?;
        let (new_settings, settings_changed) = settings(current, &hook, install);
        let (new_mcp, mcp_changed) = mcp(mcp_current, command, install);
        if settings_changed {
            write_json(&settings_path, new_settings)?;
        }
        if mcp_changed {
            write_json(&mcp_path, new_mcp)?;
        }
        Ok(settings_changed || mcp_changed)
    });
    match (done, install) {
        (Err(error), _) => {
            let _ = writeln!(err, "error: {error}");
            2
        }
        (Ok(false), true) => {
            let _ = writeln!(
                out,
                "The hooks of sugomi are already in .claude/settings.json."
            );
            0
        }
        (Ok(false), false) => {
            let _ = writeln!(out, "The hooks of sugomi are not in .claude/settings.json.");
            0
        }
        (Ok(true), true) => {
            let _ = writeln!(
                out,
                "Wrote the hooks of sugomi in .claude/settings.json ({hook}) and its MCP server \
                 in .mcp.json. They run from the next session of Claude Code on.\n\
                 The harness runs `{command}` itself: if the dependencies of the project live \
                 only in a container, point it at a wrapper that runs sugomi there."
            );
            0
        }
        (Ok(true), false) => {
            let _ = writeln!(
                out,
                "Removed the hooks of sugomi from .claude/settings.json and its MCP server from .mcp.json."
            );
            0
        }
    }
}
