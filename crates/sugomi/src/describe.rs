//! `sugomi describe <path>`, `sugomi scaffold <path>` and `sugomi agent-guide`: the rules an agent
//! has to know before it writes, for a path (which need not exist yet) or for the repository.

use std::io::Write;
use std::path::Path;

use conventions::check::parent;
use conventions::config::{Check, Rule};
use serde_json::{Value, json};

use crate::check::{ancestors, relative};
use crate::rules::{About, Rules};

pub const DESCRIBE_USAGE: &str = "usage: sugomi describe <path> [--json] | sugomi describe --help";
pub const SCAFFOLD_USAGE: &str = "usage: sugomi scaffold <path> [--json] | sugomi scaffold --help";
pub const GUIDE_USAGE: &str = "usage: sugomi agent-guide [--scope <dir>] [--kind <kinds>]... [--json] | \
                                sugomi agent-guide --help";

const DESCRIBE_HELP: &str = "sugomi describe says which rules of sugomi.json apply to a path, \
which need not exist yet, and what each asks of it, with its why and the decision it keeps: \
what an agent asks before it creates or moves a file.";

const SCAFFOLD_HELP: &str = "sugomi scaffold says the shape a new file at a path must have: \
what the rules would tell an empty file there (the exports, the spec beside it, the calls), and \
the imports it may not have. It writes nothing.";

const GUIDE_HELP: &str = "sugomi agent-guide prints every rule of sugomi.json as a short \
Markdown digest for an agent's context (AGENTS.md, CLAUDE.md), with its why and decision; with \
--json, as data. Same config, same output.

  --scope <dir>    only the rules that can fire in dir: on it, on a folder that holds it, or on
                   something in it
  --kind <kinds>   only these kinds, comma-separated and repeatable; import-boundary stands for
                   forbid, allow and reaching, and import-cycle for cycles";

/// The kinds of rule, layers' then conventions'.
const KINDS: &[&str] = &[
    "forbid",
    "allow",
    "reaching",
    "cycles",
    "structure",
    "presence",
    "spec-pair",
    "naming",
    "call-obligation",
    "no-passthrough",
    "chokepoint",
    "pair",
    "mirror",
    "frontmatter",
    "metadata",
    "export-shape",
    "frozen",
    "call-matches-export",
];

/// The kinds a name given to --kind stands for: itself, or the kinds of an archwarden name.
fn kinds_of(name: &str) -> Option<Vec<&'static str>> {
    match name {
        "import-boundary" => Some(vec!["forbid", "allow", "reaching"]),
        "import-cycle" => Some(vec!["cycles"]),
        _ => KINDS
            .iter()
            .find(|kind| **kind == name)
            .map(|kind| vec![*kind]),
    }
}

/// Whether a rule over `pattern` can fire in the folder `dir`: the pattern's folder, before its
/// first wildcard, holds `dir` or is in it.
fn reaches(pattern: &str, dir: &str) -> bool {
    let literal = pattern
        .split(['*', '?', '[', '{'])
        .next()
        .unwrap_or_default();
    let literal = literal.trim_start_matches("./").trim_end_matches('/');
    let within = |inner: &str, outer: &str| {
        outer.is_empty()
            || outer == "."
            || inner == outer
            || inner.starts_with(&format!("{outer}/"))
    };
    within(dir, literal) || within(literal, dir)
}

/// The keys `claims` and `deadline` ask for, as words: `: owner; stability one of a, b`.
fn declaring(claims: &conventions::config::Claims, deadline: &[String]) -> String {
    let mut parts = Vec::new();
    if !claims.require.is_empty() {
        parts.push(claims.require.join(", "));
    }
    for (key, vocabulary) in &claims.one_of {
        parts.push(format!("{key} one of {}", vocabulary.join(", ")));
    }
    for (key, template) in &claims.equals {
        parts.push(format!("{key} as {template}"));
    }
    for key in deadline {
        parts.push(format!("{key} as a day not yet passed"));
    }
    match parts.is_empty() {
        true => String::new(),
        false => format!(": {}", parts.join("; ")),
    }
}

/// The words that say what a rule of conventions asks, from its config.
fn says(rule: &Rule, file: &str) -> String {
    let list = |items: &[String]| items.join(", ");
    match &rule.check {
        Check::Structure {
            allowed,
            subfolder_patterns,
            filename_patterns,
            ..
        } => {
            let mut parts = Vec::new();
            if let Some(allowed) = allowed {
                parts.push(format!("subfolders only {}", list(allowed)));
            }
            if !subfolder_patterns.is_empty() {
                let patterns: Vec<String> = subfolder_patterns
                    .iter()
                    .map(|p| format!("/{p}/"))
                    .collect();
                parts.push(format!("subfolders matching {}", patterns.join(", ")));
            }
            if let Some(patterns) = filename_patterns {
                let patterns: Vec<String> = patterns.iter().map(|p| format!("/{p}/")).collect();
                parts.push(format!("file names matching {}", patterns.join(", ")));
            }
            match parts.is_empty() {
                true => "its folders may hold any subfolder".to_string(),
                false => format!("its folders hold {}", parts.join("; ")),
            }
        }
        Check::Presence {
            require,
            require_any,
            forbid,
        } => {
            let mut parts = Vec::new();
            if !require.is_empty() {
                parts.push(format!("must hold {}", list(require)));
            }
            for pattern in require_any {
                parts.push(format!("must hold a file matching /{pattern}/"));
            }
            if !forbid.is_empty() {
                parts.push(format!("may not hold {}", list(forbid)));
            }
            format!("its folder {}", parts.join("; "))
        }
        Check::SpecPair { markers, .. } => {
            format!(
                "a unit needs a spec beside it, named <stem>.{}.<ext>",
                markers[0]
            )
        }
        Check::Naming {
            file_pattern, name, ..
        } => format!("a file matching /{file_pattern}/ exports {name}"),
        Check::CallObligation {
            symbol,
            imported_from,
            ..
        } => match imported_from {
            Some(module) => format!("calls {symbol}, imported from {module}"),
            None => format!("calls {symbol}"),
        },
        Check::NoPassthrough { .. } => "does not only forward another module".to_string(),
        Check::Pair {
            file_pattern,
            must_exist,
            ..
        } => format!("a file matching /{file_pattern}/ has the companion {must_exist}"),
        Check::Mirror {
            file_pattern,
            must_exist,
            ..
        } => format!("a file matching /{file_pattern}/ has a counterpart at {must_exist}"),
        Check::Frontmatter {
            file_pattern,
            claims,
        } => format!(
            "a document matching /{file_pattern}/ has a frontmatter{}",
            declaring(claims, &[])
        ),
        Check::Metadata { claims, deadline } => format!(
            "its header declares, as `// sugomi-<key>: value`{}",
            declaring(claims, deadline)
        ),
        Check::ExportShape {
            forbid_default,
            max_exports,
            must_return,
        } => {
            let mut parts = Vec::new();
            if *forbid_default {
                parts.push("no default".to_string());
            }
            if let Some(max) = max_exports {
                parts.push(format!("at most {max} runtime names"));
            }
            if !must_return.is_empty() {
                let patterns: Vec<String> = must_return.iter().map(|p| format!("/{p}/")).collect();
                parts.push(format!("functions returning {}", patterns.join(" or ")));
            }
            match parts.is_empty() {
                true => "exports anything".to_string(),
                false => format!("exports {}", parts.join("; ")),
            }
        }
        Check::Frozen => "its folder is frozen: no file may be added".to_string(),
        Check::CallMatchesExport {
            callee,
            argument,
            declared_in,
            ..
        } => format!(
            "the name argument {argument} of each {callee}() call holds is exported by {}",
            list(&declared_in.globs())
        ),
        Check::Chokepoint {
            callee,
            renders,
            only_in,
            ..
        } => {
            let mut used: Vec<String> = callee.clone();
            used.extend(renders.iter().map(|r| format!("<{r}>")));
            match only_in.holds(parent(file)) {
                true => format!("is a place allowed to use {}", list(&used)),
                false => format!(
                    "may not use {}: only {} may",
                    list(&used),
                    list(&only_in.text)
                ),
            }
        }
    }
}

/// The rules that apply to `file`, each with what it asks of it.
pub(crate) fn applying<'a>(rules: &'a Rules, file: &str) -> Vec<(About<'a>, String)> {
    let mut applying = Vec::new();
    let about = rules.about();
    if let Some(layers) = &rules.layers {
        for rule in layers::check::allowance(layers, file).rules {
            let paths = rule.paths.join(", ");
            let said = match rule.kind {
                "forbid" => format!("may not import {paths}"),
                "allow" => format!("may import only {paths}"),
                "reaching" => format!("may not reach {paths}, even through other files"),
                _ => "may not be in an import loop".to_string(),
            };
            let mut narrowed = Vec::new();
            if let Some(when) = rule.when {
                if !when.declaring.is_empty() {
                    narrowed.push(format!(
                        "opens with \"{}\"",
                        when.declaring.join("\" or \"")
                    ));
                }
                if !when.not_declaring.is_empty() {
                    let directives = when.not_declaring.join("\" or \"");
                    narrowed.push(format!("does not open with \"{directives}\""));
                }
            }
            let said = match narrowed.is_empty() {
                true => said,
                false => format!("{said}, when it {}", narrowed.join(" and ")),
            };
            let about = about.iter().find(|a| a.id == rule.rule.id).expect("a rule");
            applying.push((about.clone(), said));
        }
    }
    let dirs = ancestors(file);
    for rule in rules.conventions.iter().flat_map(|c| &c.rules) {
        if dirs.iter().any(|dir| rule.roots.holds(dir)) {
            let about = about.iter().find(|a| a.id == rule.id).expect("a rule");
            applying.push((about.clone(), says(rule, file)));
        }
    }
    applying
}

fn decision_json(rules: &Rules, id: Option<&str>) -> Value {
    // A rule names only declared decisions: sugomi.json does not load otherwise.
    match id.and_then(|id| rules.decisions.iter().find(|d| d.id == id)) {
        None => Value::Null,
        Some(d) => json!({"id": d.id, "title": d.title, "why": d.why, "link": d.link}),
    }
}

fn decision_line(rules: &Rules, id: &str) -> String {
    let title = (rules.decisions.iter())
        .find(|d| d.id == id)
        .map_or(String::new(), |d| format!(": {}", d.title));
    format!("    decision: {id}{title}")
}

fn level(about: &About) -> String {
    format!("{:?}", about.level).to_lowercase()
}

fn arguments(
    args: &[String],
    usage: &str,
    help: &str,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<(String, bool), u8> {
    match args {
        [arg] if arg == "--help" => {
            let _ = writeln!(out, "{help}\n\n{usage}");
            Err(0)
        }
        [path] if !path.starts_with('-') => Ok((path.clone(), false)),
        [path, json] | [json, path] if json == "--json" && !path.starts_with('-') => {
            Ok((path.clone(), true))
        }
        _ => {
            let _ = writeln!(err, "{usage}");
            Err(2)
        }
    }
}

fn fail(err: &mut dyn Write, error: String) -> u8 {
    let _ = writeln!(err, "error: {error}");
    2
}

/// Runs `sugomi describe <args>` in `root`; its exit code.
pub fn describe(args: &[String], root: &Path, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let (path, json) = match arguments(args, DESCRIBE_USAGE, DESCRIBE_HELP, out, err) {
        Ok(parsed) => parsed,
        Err(code) => return code,
    };
    let (rules, file) = match Rules::load(root).and_then(|r| Ok((r, relative(root, &path)?))) {
        Ok(loaded) => loaded,
        Err(error) => return fail(err, error),
    };
    let applying = applying(&rules, &file);
    let allowance = rules
        .layers
        .as_ref()
        .map(|l| layers::check::allowance(l, &file));
    let layer = allowance.as_ref().and_then(|a| a.layer);
    if json {
        let rules_json: Vec<Value> = (applying.iter())
            .map(|(about, said)| {
                json!({"id": about.id, "command": about.command, "kind": about.kind,
                       "level": level(about), "says": said, "why": about.why,
                       "decision": decision_json(&rules, about.decision)})
            })
            .collect();
        let may_import = allowance.as_ref().map(|a| a.may_import.clone());
        let answer =
            json!({"path": file, "layer": layer, "mayImport": may_import, "rules": rules_json});
        let _ = writeln!(out, "{answer}");
        return 0;
    }
    let _ = writeln!(out, "{file}");
    if let (Some(layer), Some(allowance)) = (layer, &allowance) {
        let _ = writeln!(
            out,
            "  layer {layer}: may import {}",
            allowance.may_import.join(", ")
        );
    }
    if applying.is_empty() {
        let _ = writeln!(out, "  No rule applies to it.");
    }
    for (about, said) in &applying {
        let _ = writeln!(
            out,
            "  [{}] {} ({} {}): {said}",
            level(about),
            about.id,
            about.command,
            about.kind
        );
        if let Some(why) = about.why {
            let _ = writeln!(out, "    why: {why}");
        }
        if let Some(decision) = about.decision {
            let _ = writeln!(out, "{}", decision_line(&rules, decision));
        }
    }
    0
}

/// Runs `sugomi scaffold <args>` in `root`; its exit code.
pub fn scaffold(args: &[String], root: &Path, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let (path, json) = match arguments(args, SCAFFOLD_USAGE, SCAFFOLD_HELP, out, err) {
        Ok(parsed) => parsed,
        Err(code) => return code,
    };
    let shaped = Rules::load(root).and_then(|rules| {
        let file = relative(root, &path)?;
        let checked = crate::check::file(&rules, root, &file, Some(""))?;
        let forbidden: Vec<String> = (applying(&rules, &file).into_iter())
            .filter(|(about, _)| about.command == "layers")
            .map(|(about, said)| format!("{said} ({})", about.id))
            .collect();
        Ok((file, checked.findings, forbidden))
    });
    let (file, findings, forbidden) = match shaped {
        Ok(shaped) => shaped,
        Err(error) => return fail(err, error),
    };
    if json {
        let demands: Vec<Value> = (findings.iter())
            .map(|f| json!({"rule": f.rule, "file": f.file, "message": f.message}))
            .collect();
        let answer = json!({"path": file, "demands": demands, "imports": forbidden});
        let _ = writeln!(out, "{answer}");
        return 0;
    }
    let _ = writeln!(out, "An empty {file} would be told:");
    if findings.is_empty() {
        let _ = writeln!(out, "  nothing: no rule asks it for anything");
    }
    for finding in &findings {
        let _ = writeln!(
            out,
            "  {} {} [{}]",
            finding.file, finding.message, finding.rule
        );
    }
    if !forbidden.is_empty() {
        let _ = writeln!(out, "Its imports:");
        for said in &forbidden {
            let _ = writeln!(out, "  {said}");
        }
    }
    0
}

/// Runs `sugomi agent-guide <args>` in `root`; its exit code.
pub fn guide(args: &[String], root: &Path, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    if args == ["--help"] {
        let _ = writeln!(out, "{GUIDE_HELP}\n\n{GUIDE_USAGE}");
        return 0;
    }
    let (mut json, mut scope, mut kinds) = (false, None, Vec::new());
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        let value = match arg.as_str() {
            "--json" => {
                json = true;
                continue;
            }
            "--scope" | "--kind" => rest.next(),
            _ => None,
        };
        let Some(value) = value else {
            let _ = writeln!(err, "{GUIDE_USAGE}");
            return 2;
        };
        if arg == "--scope" {
            let dir = value.trim_start_matches("./").trim_end_matches('/');
            scope = Some(dir.to_string());
            continue;
        }
        for name in value.split(',').map(str::trim) {
            let Some(of) = kinds_of(name) else {
                let known = format!("{}, import-boundary, import-cycle", KINDS.join(", "));
                return fail(
                    err,
                    format!("no rule has the kind `{name}`; the kinds are {known}"),
                );
            };
            kinds.extend(of);
        }
    }
    let rules = match Rules::load(root) {
        Ok(rules) => rules,
        Err(error) => return fail(err, error),
    };
    let mut about = rules.about();
    about.retain(|rule| {
        let in_scope = (scope.as_deref())
            .is_none_or(|dir| rule.scope.iter().any(|pattern| reaches(pattern, dir)));
        in_scope && (kinds.is_empty() || kinds.contains(&rule.kind))
    });
    if json {
        let list: Vec<Value> = (about.iter())
            .map(|a| {
                json!({"id": a.id, "command": a.command, "kind": a.kind, "level": level(a),
                       "governs": a.scope, "why": a.why, "decision": decision_json(&rules, a.decision)})
            })
            .collect();
        let _ = writeln!(out, "{}", json!({"rules": list}));
        return 0;
    }
    let _ = writeln!(
        out,
        "# The rules of this repository\n\n\
         sugomi checks them on every write. Before you create or move a file, run \
         `sugomi describe <path>` for the rules that apply to it, and `sugomi scaffold <path>` \
         for the shape it must have. If a rule looks wrong, ask before you change sugomi.json."
    );
    for command in ["layers", "conventions", "metrics"] {
        let of: Vec<&About> = about.iter().filter(|a| a.command == command).collect();
        if of.is_empty() {
            continue;
        }
        let _ = writeln!(out, "\n## {command}");
        for rule in of {
            let _ = writeln!(
                out,
                "\n### {}\n\n{} {}, on {}",
                rule.id,
                level(rule),
                rule.kind,
                rule.scope.join(", ")
            );
            if let Some(why) = rule.why {
                let _ = writeln!(out, "why: {why}");
            }
            if let Some(decision) = rule.decision {
                let _ = writeln!(out, "{}", decision_line(&rules, decision).trim_start());
            }
        }
    }
    0
}
