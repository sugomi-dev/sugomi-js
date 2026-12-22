//! `sugomi init --from archwarden`: the `decisions`, `layers` and `conventions` of sugomi.json,
//! translated from an archwarden config (`arch.config.json`).
//!
//! The rules of archwarden's modules are flattened, its snake_case keys become camelCase, an
//! `import-boundary` becomes the `forbid`, `allow` and `reaching` rules of layers, and an
//! `import-cycle` a rule of `cycles`. The other rule types are the same in conventions.

use std::io::Write;
use std::path::Path;

use serde_json::{Map, Value, json};
use sugomi_core::baseline::{Baseline, Entry, FILE};

pub const USAGE: &str =
    "usage: sugomi init --from archwarden [--config <path>] [--print] | sugomi init --help";

const HELP: &str = "sugomi init --from archwarden translates an archwarden config into the \
decisions, layers and conventions sections of sugomi.json, and checks that they load.

  --config <path>  the archwarden config (default arch.config.json)
  --print          print the sections instead of writing sugomi.json

An import-boundary becomes the forbid, allow (only_import_from) and reaching (forbid_reaching) \
rules of layers, an import-cycle a rule of cycles, and the other rules keep their types in \
conventions. The rules of each module are flattened. sugomi.json keeps its other sections; it \
must not have these three already.";

/// `snake_case` as `camelCase`.
fn camel(key: &str) -> String {
    let mut after_underscore = false;
    let mut camel = String::new();
    for c in key.chars() {
        match (c, after_underscore) {
            ('_', _) => after_underscore = true,
            (c, true) => {
                camel.extend(c.to_uppercase());
                after_underscore = false;
            }
            (c, false) => camel.push(c),
        }
    }
    camel
}

/// `value` with every key of every object in camelCase.
fn camelized(value: &Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.iter()
                // The keys of `one_of` and `equals` are the user's, not archwarden's.
                .map(|(key, value)| match key.as_str() {
                    "one_of" | "equals" => (camel(key), value.clone()),
                    _ => (camel(key), camelized(value)),
                })
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(camelized).collect()),
        other => other.clone(),
    }
}

/// The fields every rule has, whatever its type.
fn common(rule: &Map<String, Value>) -> Map<String, Value> {
    (rule.iter())
        .filter(|(key, _)| ["id", "level", "why", "decision"].contains(&key.as_str()))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect()
}

fn with(mut rule: Map<String, Value>, fields: &[(&str, Option<&Value>)]) -> Value {
    for (key, value) in fields {
        if let Some(value) = value {
            rule.insert(key.to_string(), (*value).clone());
        }
    }
    Value::Object(rule)
}

/// The rules of layers an `import-boundary` of archwarden is, by the list of layers each goes in.
fn boundary(rule: &Map<String, Value>) -> Vec<(&'static str, Value)> {
    let base = common(rule);
    let field = |key: &str| rule.get(key);
    let types = field("include_type_only");
    let (declaring, not_declaring) = (field("when_declaring"), field("when_not_declaring"));
    let mut rules = Vec::new();
    if field("forbid_import_from").is_some() || field("forbid_import_from_packages").is_some() {
        let forbid = with(
            base.clone(),
            &[
                ("from", field("from")),
                ("to", field("forbid_import_from")),
                ("packages", field("forbid_import_from_packages")),
                ("exceptFrom", field("except_from")),
                ("exceptTo", field("except")),
                ("includeTypeOnly", types),
                ("whenDeclaring", declaring),
                ("whenNotDeclaring", not_declaring),
            ],
        );
        rules.push(("forbid", forbid));
    }
    if field("only_import_from").is_some() {
        let allow = with(
            base.clone(),
            &[
                ("from", field("from")),
                ("only", field("only_import_from")),
                ("exceptFrom", field("except_from")),
                ("includeTypeOnly", types),
                ("whenDeclaring", declaring),
                ("whenNotDeclaring", not_declaring),
            ],
        );
        rules.push(("allow", allow));
    }
    if field("forbid_reaching").is_some() {
        let mut base = base;
        // One archwarden rule may be two of layers, and ids are unique.
        if !rules.is_empty()
            && let Some(Value::String(id)) = base.get("id")
        {
            base.insert("id".into(), json!(format!("{id}-reaching")));
        }
        let reaching = with(
            base,
            &[
                ("from", field("from")),
                ("to", field("forbid_reaching")),
                ("exceptFrom", field("except_from")),
                ("exceptTo", field("except")),
                ("includeTypeOnly", types),
                ("whenDeclaring", declaring),
                ("whenNotDeclaring", not_declaring),
            ],
        );
        rules.push(("reaching", reaching));
    }
    rules
}

/// The sections of sugomi.json an archwarden config is.
pub fn translate(config: &Value) -> Result<Map<String, Value>, String> {
    let config = config
        .as_object()
        .ok_or("the archwarden config is not a JSON object")?;
    let modules = (config
        .get("modules")
        .and_then(Value::as_array)
        .into_iter()
        .flatten())
    .flat_map(|module| module["rules"].as_array().cloned().unwrap_or_default());
    let top = config
        .get("rules")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut layers: Map<String, Value> = Map::new();
    let mut conventions: Vec<Value> = Vec::new();
    for rule in modules.chain(top) {
        let rule = rule
            .as_object()
            .ok_or("a rule of the archwarden config is not an object")?;
        match rule.get("type").and_then(Value::as_str) {
            Some("import-boundary") => {
                for (list, translated) in boundary(rule) {
                    let list = layers.entry(list).or_insert_with(|| json!([]));
                    list.as_array_mut().expect("a list").push(translated);
                }
            }
            Some("import-cycle") => {
                let types = rule.get("include_type_only");
                let cycles = with(
                    common(rule),
                    &[("roots", rule.get("roots")), ("includeTypeOnly", types)],
                );
                let list = layers.entry("cycles").or_insert_with(|| json!([]));
                list.as_array_mut().expect("a list").push(cycles);
            }
            _ => conventions.push(camelized(&Value::Object(rule.clone()))),
        }
    }
    let ignore = config.get("ignore").cloned();
    let mut sections = Map::new();
    if let Some(decisions) = config.get("decisions") {
        sections.insert("decisions".into(), camelized(decisions));
    }
    if !layers.is_empty() {
        if let Some(ignore) = &ignore {
            layers.insert("ignore".into(), ignore.clone());
        }
        sections.insert("layers".into(), Value::Object(layers));
    }
    if !conventions.is_empty() {
        let mut section = Map::new();
        section.insert("rules".into(), Value::Array(conventions));
        if let Some(skip) = config.get("skip_dirs").and_then(Value::as_object) {
            let skip: Map<String, Value> = (skip.iter())
                .filter(|(key, _)| *key != "scope")
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect();
            section.insert("skipDirs".into(), Value::Object(skip));
        }
        if let Some(ignore) = ignore {
            section.insert("ignore".into(), ignore);
        }
        sections.insert("conventions".into(), Value::Object(section));
    }
    Ok(sections)
}

fn read(path: &Path) -> Result<Value, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// Runs `sugomi init <args>` in `root`; its exit code.
pub fn run(args: &[String], root: &Path, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    if args == ["--help"] {
        let _ = writeln!(out, "{HELP}\n\n{USAGE}");
        return 0;
    }
    let (mut from, mut config, mut print) = (None, "arch.config.json".to_string(), false);
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match (arg.as_str(), rest.clone().next()) {
            ("--from", Some(tool)) => from = rest.next().cloned().filter(|_| tool == "archwarden"),
            ("--config", Some(_)) => config = rest.next().cloned().expect("a path"),
            ("--print", _) => print = true,
            _ => {
                from = None;
                break;
            }
        }
    }
    if from.is_none() {
        let _ = writeln!(err, "{USAGE}");
        return 2;
    }
    match init(root, &config, print, out) {
        Ok(()) => 0,
        Err(error) => {
            let _ = writeln!(err, "error: {error}");
            2
        }
    }
}

/// The baseline of archwarden (`.archwarden/baseline.json`) as sugomi's, when there is one.
fn baseline(root: &Path) -> Result<Option<Baseline>, String> {
    let path = root.join(".archwarden/baseline.json");
    if !path.exists() {
        return Ok(None);
    }
    let accepted = (read(&path)?["accepted"].as_array().into_iter().flatten())
        .map(|entry| Entry {
            rule: entry["rule"].as_str().unwrap_or_default().to_string(),
            file: entry["path"].as_str().unwrap_or_default().to_string(),
            finding: None,
            note: entry["note"].as_str().map(str::to_string),
        })
        .collect();
    Ok(Some(Baseline { accepted }))
}

fn init(root: &Path, config: &str, print: bool, out: &mut dyn Write) -> Result<(), String> {
    let sections = translate(&read(&root.join(config))?)?;
    if print {
        let text = serde_json::to_string_pretty(&Value::Object(sections)).expect("JSON");
        let _ = writeln!(out, "{text}");
        return Ok(());
    }
    let path = root.join("sugomi.json");
    let before = std::fs::read_to_string(&path).ok();
    let mut current = match &before {
        None => Map::new(),
        Some(_) => match read(&path)? {
            Value::Object(map) => map,
            _ => return Err("sugomi.json is not a JSON object".into()),
        },
    };
    if let Some(section) = sections.keys().find(|key| current.contains_key(*key)) {
        return Err(format!("sugomi.json has a {section} section already"));
    }
    let accepted = baseline(root)?;
    if accepted.is_some() && root.join(FILE).exists() {
        return Err(format!("{FILE} exists already"));
    }
    let names: Vec<String> = sections.keys().cloned().collect();
    current.extend(sections);
    let text = serde_json::to_string_pretty(&Value::Object(current)).expect("JSON") + "\n";
    std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    if let Err(error) = crate::rules::Rules::load(root) {
        // Leave sugomi.json as it was: a config that does not load checks nothing.
        let _ = match before {
            Some(before) => std::fs::write(&path, before),
            None => std::fs::remove_file(&path),
        };
        return Err(format!(
            "the translation does not load, so sugomi.json is unchanged: {error}"
        ));
    }
    let _ = writeln!(
        out,
        "Wrote the {} of {config} in sugomi.json.",
        names.join(", ")
    );
    if let Some(accepted) = accepted {
        accepted.write(root)?;
        let _ = writeln!(
            out,
            "Wrote the {} findings .archwarden/baseline.json accepts in {FILE}.",
            accepted.accepted.len()
        );
    }
    let _ = writeln!(
        out,
        "Run `sugomi doctor --verify` to see that each rule bites, and `sugomi check` for the \
         findings."
    );
    Ok(())
}
