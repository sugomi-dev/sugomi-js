//! `sugomi hook <harness>`: what an agent harness (Claude Code, Gemini CLI, Codex, Cursor) runs on
//! its hooks, the event as JSON on stdin; and `sugomi hooks install|remove --<harness>`, which
//! writes them in the harness's config with the MCP server.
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

pub const USAGE: &str = "usage: sugomi hook claude-code|gemini|codex|cursor";

pub const HOOKS_USAGE: &str =
    "usage: sugomi hooks install|remove --claude-code|--gemini|--codex|--cursor";

const HOOKS_HELP: &str = "sugomi hooks install --claude-code writes three hooks in \
.claude/settings.json, all running `sugomi hook claude-code`, and the sugomi MCP server in \
.mcp.json:

  PreToolUse   (Write|Edit|MultiEdit)  refuses a write that breaks a rule, judged on the file as
                                       the write would leave it, or that pushes a module over
                                       its budget of metrics
  SessionStart (no matcher)            tells the agent which rules govern the repository
  Stop         (no matcher)            reports what the turn's changes broke, without blocking

It edits only the hooks and mcpServers keys, keeps the hooks you wrote, and does nothing when the \
hooks are there already. sugomi hooks remove --claude-code takes them out again. Claude Code \
reads its settings at startup: the hooks run from the next session on.

The other harnesses get the same hooks, as far as each one's hooks go:

  --gemini  .gemini/settings.json: BeforeTool (write_file|replace) and SessionStart, with the
            MCP server in its mcpServers
  --codex   .codex/hooks.json: PreToolUse (apply_patch), SessionStart and Stop, with the MCP
            server in .codex/config.toml; Codex runs them once you trust them in /hooks
  --cursor  .cursor/hooks.json: sessionStart, with the MCP server in .cursor/mcp.json; Cursor
            does not document what its Write tool receives, so no write is judged before it
            happens";

/// An agent harness whose hooks sugomi speaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Harness {
    ClaudeCode,
    Gemini,
    Codex,
    Cursor,
}

impl Harness {
    /// The harness `name` names, as `sugomi hook <name>` takes it.
    pub fn named(name: &str) -> Option<Self> {
        [Self::ClaudeCode, Self::Gemini, Self::Codex, Self::Cursor]
            .into_iter()
            .find(|harness| harness.name() == name)
    }

    fn name(self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude-code",
            Self::Gemini => "gemini",
            Self::Codex => "codex",
            Self::Cursor => "cursor",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::ClaudeCode => "Claude Code",
            Self::Gemini => "Gemini CLI",
            Self::Codex => "Codex",
            Self::Cursor => "Cursor",
        }
    }

    /// The environment variable in which the harness gives a hook the root of the project.
    pub fn project_dir(self) -> Option<&'static str> {
        match self {
            Self::ClaudeCode => Some("CLAUDE_PROJECT_DIR"),
            Self::Gemini => Some("GEMINI_PROJECT_DIR"),
            Self::Codex | Self::Cursor => None,
        }
    }
}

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
    let Some(harness) = (args.first()).and_then(|name| Harness::named(name)) else {
        let _ = writeln!(err, "{USAGE}");
        return 2;
    };
    if args.len() > 1 {
        let _ = writeln!(err, "{USAGE}");
        return 2;
    }
    let mut payload = String::new();
    let _ = input.read_to_string(&mut payload);
    if let Some(answer) = answer_for(harness, root, &payload) {
        let _ = writeln!(out, "{answer}");
    }
    0
}

fn unchecked(why: &str) -> Value {
    json!({"systemMessage": format!("sugomi did not check this write: {why}")})
}

/// The answer to an event of Claude Code, or `None` when there is nothing to say.
pub fn answer(root: &Path, payload: &str) -> Option<Value> {
    answer_for(Harness::ClaudeCode, root, payload)
}

/// The answer to an event of `harness`, in its own words, or `None` when there is nothing to say.
pub fn answer_for(harness: Harness, root: &Path, payload: &str) -> Option<Value> {
    let Ok(event) = serde_json::from_str::<Value>(payload) else {
        // Cursor's sessionStart answers with nothing but context: there is no message to give.
        return (harness != Harness::Cursor).then(|| unchecked("the event is not JSON"));
    };
    let claude = |verdict: Verdict| match verdict {
        Verdict::Deny(reason) => json!({"hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "permissionDecision": "deny",
            "permissionDecisionReason": reason,
        }}),
        Verdict::Note(text) => json!({"systemMessage": text}),
    };
    let start = || {
        context(root).map(|text| {
            json!({"hookSpecificOutput": {"hookEventName": "SessionStart", "additionalContext": text}})
        })
    };
    match (harness, event["hook_event_name"].as_str()) {
        (Harness::ClaudeCode, Some("PreToolUse")) => pre_tool_use(root, &event).map(claude),
        (Harness::Codex, Some("PreToolUse")) => apply_patch(root, &event).map(claude),
        (Harness::ClaudeCode | Harness::Codex, Some("SessionStart")) => start(),
        (Harness::ClaudeCode | Harness::Codex, Some("Stop")) => stop(root),
        (Harness::Gemini, Some("BeforeTool")) => {
            before_tool(root, &event).map(|verdict| match verdict {
                Verdict::Deny(reason) => json!({"decision": "deny", "reason": reason}),
                Verdict::Note(text) => json!({"systemMessage": text}),
            })
        }
        (Harness::Gemini, Some("SessionStart")) => {
            context(root).map(|text| json!({"hookSpecificOutput": {"additionalContext": text}}))
        }
        (Harness::Cursor, Some("sessionStart")) => {
            context(root).map(|text| json!({"additional_context": text}))
        }
        _ => None,
    }
}

/// What sugomi says of a write: it is refused, with the reason, or allowed with a note.
enum Verdict {
    Deny(String),
    Note(String),
}

fn note(why: &str) -> Verdict {
    Verdict::Note(format!("sugomi did not check this write: {why}"))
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

/// The write of Claude Code's `Write`, `Edit` or `MultiEdit`, judged.
fn pre_tool_use(root: &Path, event: &Value) -> Option<Verdict> {
    let tool = event["tool_name"].as_str().unwrap_or_default();
    let input = &event["tool_input"];
    let path = input["file_path"].as_str()?;
    judge(root, event["cwd"].as_str(), path, &|file| {
        written(root, file, tool, input)
    })
}

/// The write of Gemini CLI's `write_file` or `replace`, judged as Claude Code's `Write` and
/// `Edit` are.
fn before_tool(root: &Path, event: &Value) -> Option<Verdict> {
    let tool = match event["tool_name"].as_str()? {
        "write_file" => "Write",
        "replace" => "Edit",
        _ => return None,
    };
    let path = event["tool_input"]["file_path"].as_str()?;
    let mut input = event["tool_input"].clone();
    input["replace_all"] = input["allow_multiple"].clone();
    judge(root, event["cwd"].as_str(), path, &|file| {
        written(root, file, tool, &input)
    })
}

/// The files of Codex's `apply_patch`, each judged as the patch would leave it: refused when one
/// is, else allowed with the notes of all.
fn apply_patch(root: &Path, event: &Value) -> Option<Verdict> {
    if event["tool_name"].as_str() != Some("apply_patch") {
        return None;
    }
    let cwd = event["cwd"].as_str();
    // A path of the patch is from the folder of the session.
    let full = |path: &str| match cwd {
        Some(cwd) if Path::new(path).is_relative() => Path::new(cwd).join(path),
        _ => Path::new(path).to_path_buf(),
    };
    let (mut denied, mut notes) = (Vec::new(), Vec::new());
    for change in crate::patch::changes(event["tool_input"]["command"].as_str()?) {
        let path = full(&change.path);
        let from = full(&change.from);
        let read = |_: &str| -> Option<String> {
            let from = inside(root, cwd, &from.to_string_lossy()).ok()?;
            let text = std::fs::read_to_string(root.join(from)).unwrap_or_default();
            change.apply(&text)
        };
        match judge(root, cwd, &path.to_string_lossy(), &read) {
            Some(Verdict::Deny(reason)) => denied.push(reason),
            Some(Verdict::Note(text)) => notes.push(text),
            None => {}
        }
    }
    match (denied.is_empty(), notes.is_empty()) {
        (false, _) => Some(Verdict::Deny(denied.join("\n\n"))),
        (true, false) => Some(Verdict::Note(notes.join("\n"))),
        (true, true) => None,
    }
}

/// The write of `path` judged against the rules, `write` giving the text the file would have
/// (from the root of the project), or `None` when the write would not happen.
fn judge(
    root: &Path,
    cwd: Option<&str>,
    path: &str,
    write: &dyn Fn(&str) -> Option<String>,
) -> Option<Verdict> {
    let file = match inside(root, cwd, path) {
        Ok(file) => file,
        Err(why) => return Some(note(&why)),
    };
    let text = write(&file)?;
    let rules = match Rules::load(root) {
        Ok(rules) => rules,
        Err(why) => return Some(note(&why)),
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
        Err(why) => return Some(note(&why)),
    };
    // A folder that misses a required file was missing it before this write: the write does
    // not break it, and refusing it would leave no order to create the folder's files in.
    // A budget is about a module, not the file, but this write is what pushes it over.
    let budget = |f: &Finding| (rules.metrics.iter().flatten()).any(|rule| rule.id == f.rule);
    let (notes, findings): (Vec<&Finding>, Vec<&Finding>) = (checked.findings.iter())
        .partition(|f| f.file != file && f.level == Level::Error && !budget(f));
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
        return Some(Verdict::Deny(reason.join("\n")));
    }
    (!said.is_empty()).then(|| Verdict::Note(said.join("\n")))
}

/// What the agent is told when a session starts: the rules that govern the repository.
fn context(root: &Path) -> Option<String> {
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
    // Where a change needs the most care, when git can tell.
    let hotspots = crate::hotspots::hotspots(root, ".", crate::hotspots::SINCE).unwrap_or_default();
    if !hotspots.is_empty() {
        text.push(
            "\nThe files that change most and are the most complex (`sugomi hotspots`), where a \
             change needs the most care:"
                .to_string(),
        );
        text.extend(hotspots.iter().take(5).map(|spot| {
            let commits = match spot.commits {
                1 => "commit",
                _ => "commits",
            };
            format!(
                "- {}: {} {commits}, complexity {}",
                spot.file, spot.commits, spot.complexity
            )
        }));
    }
    Some(text.join("\n"))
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

/// Whether `command` runs the hook of sugomi for the harness that `suffix` (`sugomi hook <name>`)
/// names.
fn runs(command: &Value, suffix: &str) -> bool {
    command.as_str().is_some_and(|c| c.ends_with(suffix))
}

/// The settings of Claude Code with the hooks of sugomi put in (or taken out), and whether they
/// changed.
pub fn settings(
    settings: Map<String, Value>,
    hook: &str,
    install: bool,
) -> (Map<String, Value>, bool) {
    let events = [
        ("PreToolUse", Some(MATCHER)),
        ("SessionStart", None),
        ("Stop", None),
    ];
    nested(settings, hook, install, &events, "sugomi hook claude-code")
}

/// A config whose `hooks` hold, by event, groups of a matcher and hooks (as Claude Code, Gemini
/// CLI and Codex write them) with the hook of sugomi put in (or taken out) on `events`, and
/// whether it changed.
fn nested(
    mut settings: Map<String, Value>,
    hook: &str,
    install: bool,
    events: &[(&str, Option<&str>)],
    suffix: &str,
) -> (Map<String, Value>, bool) {
    let ours = |entry: &Value| {
        (entry["hooks"].as_array().into_iter().flatten()).any(|h| runs(&h["command"], suffix))
    };
    let before = settings.clone();
    let hooks = settings.entry("hooks").or_insert_with(|| json!({}));
    if !hooks.is_object() {
        *hooks = json!({});
    }
    for &(event, matcher) in events {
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
            for command in commands.filter(|h| runs(&h["command"], suffix)) {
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

/// Cursor's `hooks.json`, whose `hooks` hold the commands by event, with the hook of sugomi put
/// in (or taken out) on `sessionStart`, and whether it changed.
fn flat(mut config: Map<String, Value>, hook: &str, install: bool) -> (Map<String, Value>, bool) {
    let ours = |entry: &Value| runs(&entry["command"], "sugomi hook cursor");
    let before = config.clone();
    if install {
        config.entry("version").or_insert(json!(1));
    }
    let hooks = config.entry("hooks").or_insert_with(|| json!({}));
    if !hooks.is_object() {
        *hooks = json!({});
    }
    let hooks = hooks.as_object_mut().expect("an object");
    let entries = hooks.entry("sessionStart").or_insert_with(|| json!([]));
    if !entries.is_array() {
        *entries = json!([]);
    }
    let entries = entries.as_array_mut().expect("an array");
    match (install, entries.iter().position(ours)) {
        (false, _) => entries.retain(|entry| !ours(entry)),
        (true, Some(at)) => entries[at]["command"] = json!(hook),
        (true, None) => entries.push(json!({"command": hook})),
    }
    hooks.retain(|_, entries| entries.as_array().is_none_or(|e| !e.is_empty()));
    if hooks.is_empty() {
        config.remove("hooks");
    }
    let changed = config != before;
    (config, changed)
}

/// Codex's `config.toml` with the server of sugomi put in (or taken out) as a table of its own,
/// and whether it changed. The rest of the text, comments included, is kept as it is.
fn codex_mcp(text: &str, command: &str, install: bool) -> Result<(String, bool), String> {
    let table: toml::Table =
        (text.parse()).map_err(|e| format!(".codex/config.toml is not TOML: {e}"))?;
    let present = (table.get("mcp_servers")).is_some_and(|servers| servers.get("sugomi").is_some());
    let header = "[mcp_servers.sugomi]";
    let new = match (install, present) {
        (true, true) | (false, false) => text.to_string(),
        (true, false) => {
            let mut words = command.split(' ');
            let program = toml::Value::from(words.next().expect("a command"));
            let args: Vec<&str> = words.chain(["mcp"]).collect();
            let args = toml::Value::from(args);
            let block = format!("{header}\ncommand = {program}\nargs = {args}\n");
            match text.trim_end() {
                "" => block,
                rest => format!("{rest}\n\n{block}"),
            }
        }
        (false, true) => {
            // The table runs from its header to the next one.
            let mut inside = false;
            let kept: Vec<&str> = (text.lines())
                .filter(|line| {
                    if line.trim_start().starts_with('[') {
                        inside = line.trim() == header;
                    }
                    !inside
                })
                .collect();
            match kept.join("\n").trim_end() {
                "" => String::new(),
                rest => format!("{rest}\n"),
            }
        }
    };
    let changed = new != text;
    Ok((new, changed))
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
    let flag = |arg: &str| arg.strip_prefix("--").and_then(Harness::named);
    let (install, harness) = match args {
        [arg] if arg == "--help" => {
            let _ = writeln!(out, "{HOOKS_HELP}\n\n{HOOKS_USAGE}");
            return 0;
        }
        [action, harness] if action == "install" || action == "remove" => match flag(harness) {
            Some(harness) => (action == "install", harness),
            None => {
                let _ = writeln!(err, "{HOOKS_USAGE}");
                return 2;
            }
        },
        _ => {
            let _ = writeln!(err, "{HOOKS_USAGE}");
            return 2;
        }
    };
    let command = command(root);
    // A hook runs where the session is, the MCP server at the root: the hook names the binary of
    // the project from its root, in the words of the harness. Cursor runs a project's hooks at
    // its root.
    let from_root = match harness {
        Harness::ClaudeCode => Some("\"$CLAUDE_PROJECT_DIR\""),
        Harness::Gemini => Some("\"$GEMINI_PROJECT_DIR\""),
        Harness::Codex => Some("\"$(git rev-parse --show-toplevel)\""),
        Harness::Cursor => None,
    };
    let name = harness.name();
    let hook = match (command.strip_prefix("./"), from_root) {
        (Some(path), Some(root)) => format!("{root}/{path} hook {name}"),
        _ => format!("{command} hook {name}"),
    };
    let suffix = format!("sugomi hook {name}");
    let (hooks_file, mcp_file) = match harness {
        Harness::ClaudeCode => (".claude/settings.json", ".mcp.json"),
        Harness::Gemini => (".gemini/settings.json", ".gemini/settings.json"),
        Harness::Codex => (".codex/hooks.json", ".codex/config.toml"),
        Harness::Cursor => (".cursor/hooks.json", ".cursor/mcp.json"),
    };
    let (hooks_path, mcp_path) = (root.join(hooks_file), root.join(mcp_file));
    let done = read_json(&hooks_path).and_then(|current| {
        let (new_hooks, hooks_changed) = match harness {
            Harness::ClaudeCode => settings(current, &hook, install),
            Harness::Gemini => {
                let events = [
                    ("BeforeTool", Some("write_file|replace")),
                    ("SessionStart", None),
                ];
                let (with_hooks, changed) = nested(current, &hook, install, &events, &suffix);
                let (with_mcp, mcp_changed) = mcp(with_hooks, command, install);
                (with_mcp, changed || mcp_changed)
            }
            Harness::Codex => {
                let events = [
                    ("PreToolUse", Some("apply_patch")),
                    ("SessionStart", None),
                    ("Stop", None),
                ];
                nested(current, &hook, install, &events, &suffix)
            }
            Harness::Cursor => flat(current, &hook, install),
        };
        let mcp_changed = match harness {
            Harness::Gemini => false,
            Harness::Codex => {
                let text = std::fs::read_to_string(&mcp_path).unwrap_or_default();
                let (text, changed) = codex_mcp(&text, command, install)?;
                if changed {
                    let dir = mcp_path
                        .parent()
                        .expect("a file of the project is in a folder");
                    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
                    std::fs::write(&mcp_path, text)
                        .map_err(|e| format!("{}: {e}", mcp_path.display()))?;
                }
                changed
            }
            Harness::ClaudeCode | Harness::Cursor => {
                let (new_mcp, changed) = mcp(read_json(&mcp_path)?, command, install);
                if changed {
                    write_json(&mcp_path, new_mcp)?;
                }
                changed
            }
        };
        if hooks_changed {
            write_json(&hooks_path, new_hooks)?;
        }
        Ok(hooks_changed || mcp_changed)
    });
    let title = harness.title();
    let after = match harness {
        Harness::Codex => " Codex runs the hooks of a project once you trust them: open /hooks.",
        Harness::Cursor => {
            " Cursor's documentation does not say what its Write tool receives, so the hook only \
             tells the agent the rules when a session starts: `sugomi check` judges the writes."
        }
        Harness::ClaudeCode | Harness::Gemini => "",
    };
    match (done, install) {
        (Err(error), _) => {
            let _ = writeln!(err, "error: {error}");
            2
        }
        (Ok(false), true) => {
            let _ = writeln!(out, "The hooks of sugomi are already in {hooks_file}.");
            0
        }
        (Ok(false), false) => {
            let _ = writeln!(out, "The hooks of sugomi are not in {hooks_file}.");
            0
        }
        (Ok(true), true) => {
            let _ = writeln!(
                out,
                "Wrote the hooks of sugomi in {hooks_file} ({hook}) and its MCP server in \
                 {mcp_file}. They run from the next session of {title} on.{after}\n\
                 The harness runs `{command}` itself: if the dependencies of the project live \
                 only in a container, point it at a wrapper that runs sugomi there."
            );
            0
        }
        (Ok(true), false) => {
            let _ = writeln!(
                out,
                "Removed the hooks of sugomi from {hooks_file} and its MCP server from {mcp_file}."
            );
            0
        }
    }
}
