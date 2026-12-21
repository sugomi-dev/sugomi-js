//! `sugomi decisions [<id>] [--json]`: the architecture decisions of `sugomi.json`, and the
//! rules of each command that keep them.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use serde_json::{Value, json};
use sugomi_core::decisions::{Decision, load};

pub const USAGE: &str = "usage: sugomi decisions [<id>] [--json] | sugomi decisions --help";

const HELP: &str = r#"sugomi decisions lists the architecture decisions of the "decisions" section of
sugomi.json, each with the rules that keep it; with an id, it shows one in full.

  "decisions": [{
    "id": "ADR-014",
    "title": "The domain does not know about transport",
    "why": "it is published, and a consumer must not inherit our HTTP client",
    "alternatives": [{ "option": "axios in the domain", "whyNot": "consumers inherit it",
                       "refusedBy": "domain-is-pure" }]
  }]

A rule keeps a decision when it names it: "decision": "ADR-014". Other fields: link, status,
supersedes, enforcement and whyNotEnforceable (for a decision no rule can keep), scope, notYet.

  --json  print the decisions as JSON"#;

/// The ids of the rules of every command, by the decision each keeps.
pub fn kept_by(root: &Path) -> BTreeMap<String, Vec<String>> {
    let mut kept: BTreeMap<String, Vec<String>> = BTreeMap::new();
    if let Ok(layers) = layers::config::Layers::load(root) {
        for rule in layers.rules() {
            if let Some(decision) = &rule.decision {
                kept.entry(decision.clone())
                    .or_default()
                    .push(rule.id.clone());
            }
        }
    }
    if let Ok(conventions) = conventions::config::Conventions::load(root) {
        for rule in &conventions.rules {
            if let Some(decision) = &rule.decision {
                kept.entry(decision.clone())
                    .or_default()
                    .push(rule.id.clone());
            }
        }
    }
    kept
}

/// A decision as JSON, with the rules that keep it.
pub fn to_json(decision: &Decision, kept: &BTreeMap<String, Vec<String>>) -> Value {
    let mut value = json!(decision);
    value["keptBy"] = json!(kept.get(&decision.id).cloned().unwrap_or_default());
    value
}

fn line(decision: &Decision, kept: &[String]) -> String {
    let status = (decision.status.as_ref()).map_or_else(String::new, |s| format!(" [{s}]"));
    let keeping = match (kept, &decision.why_not_enforceable) {
        ([], Some(why)) => format!("no rule can keep it: {why}"),
        ([], None) => "no rule keeps it".to_string(),
        (rules, _) => format!("kept by {}", rules.join(", ")),
    };
    format!("{}  {}{status}\n  {keeping}", decision.id, decision.title)
}

fn show(decision: &Decision, kept: &[String], out: &mut dyn Write) {
    let _ = writeln!(out, "{}", line(decision, kept));
    let list = |list: &[String]| (!list.is_empty()).then(|| list.join(", "));
    let fields = [
        ("why", decision.why.clone()),
        ("link", decision.link.clone()),
        ("supersedes", list(&decision.supersedes)),
        ("enforcement", decision.enforcement.clone()),
        ("not yet", decision.not_yet.clone()),
        ("scope", list(&decision.scope)),
    ];
    for (name, value) in fields {
        if let Some(value) = value {
            let _ = writeln!(out, "  {name}: {value}");
        }
    }
    for alternative in &decision.alternatives {
        let refused = (alternative.refused_by.as_ref())
            .map_or_else(String::new, |rule| format!(" (refused by {rule})"));
        let _ = writeln!(
            out,
            "  rejected: {}: {}{refused}",
            alternative.option, alternative.why_not
        );
    }
}

/// Runs `sugomi decisions <args>` in `root` and returns its exit code.
pub fn run(args: &[String], root: &Path, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let json = args.iter().any(|arg| arg == "--json");
    let rest: Vec<&String> = args.iter().filter(|arg| *arg != "--json").collect();
    let id = match rest.as_slice() {
        [arg] if *arg == "--help" => {
            let _ = writeln!(out, "{HELP}\n\n{USAGE}");
            return 0;
        }
        [] => None,
        [id] if !id.starts_with('-') => Some(id.as_str()),
        _ => {
            let _ = writeln!(err, "{USAGE}");
            return 2;
        }
    };
    let decisions = match load(root) {
        Ok(decisions) => decisions,
        Err(error) => {
            let _ = writeln!(err, "error: {error}");
            return 2;
        }
    };
    let kept = kept_by(root);
    let rules = |decision: &Decision| kept.get(&decision.id).cloned().unwrap_or_default();
    match id {
        Some(id) => {
            let Some(decision) = decisions.iter().find(|d| d.id == id) else {
                let _ = writeln!(err, "error: sugomi.json declares no decision `{id}`");
                return 2;
            };
            if json {
                let _ = writeln!(out, "{}", to_json(decision, &kept));
            } else {
                show(decision, &rules(decision), out);
            }
        }
        None if json => {
            let all: Vec<Value> = decisions.iter().map(|d| to_json(d, &kept)).collect();
            let _ = writeln!(out, "{}", json!({ "decisions": all }));
        }
        None if decisions.is_empty() => {
            let _ = writeln!(out, "No decisions.");
        }
        None => {
            for decision in &decisions {
                let _ = writeln!(out, "{}", line(decision, &rules(decision)));
            }
        }
    }
    0
}
