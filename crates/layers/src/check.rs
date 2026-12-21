//! The imports of the module graph that go against the layers.

use serde::Serialize;
use sugomi_core::graph::Graph;

use crate::config::{Layers, Pattern};

/// An import the layers forbid.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Forbidden {
    pub file: String,
    pub line: u32,
    pub imports: String,
    pub reason: String,
}

/// The forbidden imports of `graph`, by file and line; or an error when a layer of the order
/// holds no source, most likely a misspelled folder.
pub fn check(graph: &Graph, layers: &Layers) -> Result<Vec<Forbidden>, String> {
    let ignored = |file: &str| layers.ignore.iter().any(|pattern| pattern.holds(file));
    let files: Vec<&String> = graph.modules.keys().filter(|file| !ignored(file)).collect();
    if let Some(empty) = layers
        .order
        .iter()
        .flatten()
        .find(|layer| !files.iter().any(|file| layer.holds(file)))
    {
        return Err(format!("layers.order: {} holds no source file", empty.text));
    }
    let mut forbidden = Vec::new();
    for file in files {
        let module = &graph.modules[file];
        for target in module.imports.keys().filter(|target| !ignored(target)) {
            if let Some(reason) = reason(layers, file, target) {
                forbidden.push(Forbidden {
                    file: file.clone(),
                    line: module.lines[target],
                    imports: target.clone(),
                    reason,
                });
            }
        }
    }
    forbidden.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
    Ok(forbidden)
}

fn any(patterns: &[Pattern], file: &str) -> bool {
    patterns.iter().any(|pattern| pattern.holds(file))
}

/// Why `file` may not import `target`: the reason of a rule of `forbid`, else the order. An
/// ignored file, or one in no layer, may import what no rule forbids.
pub fn reason(layers: &Layers, file: &str, target: &str) -> Option<String> {
    if any(&layers.ignore, file) || any(&layers.ignore, target) {
        return None;
    }
    if let Some(rule) = layers
        .forbid
        .iter()
        .find(|rule| any(&rule.from, file) && any(&rule.to, target) && !any(&rule.except, file))
    {
        return Some(rule.reason.clone());
    }
    let (from, from_layer) = layer(layers, file)?;
    let (to, to_layer) = layer(layers, target)?;
    (to < from).then(|| format!("{from_layer} is below {to_layer} in layers.order"))
}

/// What a file may import: its layer, the layers it may import (its own level and the ones
/// below), and the rules of `forbid` that apply to it.
#[derive(Debug, PartialEq, Eq)]
pub struct Allowance<'a> {
    pub layer: Option<&'a str>,
    pub may_import: Vec<&'a str>,
    pub forbidden: Vec<(Vec<&'a str>, &'a str)>,
}

/// What `file` may import; nothing to say of an ignored file, nor of the layers of one in none.
pub fn allowance<'a>(layers: &'a Layers, file: &str) -> Allowance<'a> {
    if any(&layers.ignore, file) {
        return Allowance {
            layer: None,
            may_import: Vec::new(),
            forbidden: Vec::new(),
        };
    }
    let layer = layer(layers, file);
    let may_import = layer.map_or_else(Vec::new, |(level, _)| {
        let below = layers.order[level..].iter().flatten();
        below.map(|layer| layer.text.as_str()).collect()
    });
    let forbidden = layers
        .forbid
        .iter()
        .filter(|rule| any(&rule.from, file) && !any(&rule.except, file))
        .map(|rule| {
            let to = rule
                .to
                .iter()
                .map(|pattern| pattern.text.as_str())
                .collect();
            (to, rule.reason.as_str())
        })
        .collect();
    Allowance {
        layer: layer.map(|(_, layer)| layer),
        may_import,
        forbidden,
    }
}

/// The level of the order of `file` and its layer: the most specific that holds it. An ignored
/// file is in none.
pub fn layer<'a>(layers: &'a Layers, file: &str) -> Option<(usize, &'a str)> {
    if any(&layers.ignore, file) {
        return None;
    }
    layers
        .order
        .iter()
        .enumerate()
        .flat_map(|(level, layers)| layers.iter().map(move |layer| (level, layer)))
        .filter(|(_, layer)| layer.holds(file))
        .max_by_key(|(_, layer)| layer.text.len())
        .map(|(level, layer)| (level, layer.text.as_str()))
}
