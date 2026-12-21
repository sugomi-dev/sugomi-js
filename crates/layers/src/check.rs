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

/// Why `file` may not import `target`: the reason of a rule of `forbid`, else the order.
fn reason(layers: &Layers, file: &str, target: &str) -> Option<String> {
    let any = |patterns: &[Pattern], file: &str| patterns.iter().any(|p| p.holds(file));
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

/// The level of the order of `file` and its layer: the most specific that holds it.
fn layer<'a>(layers: &'a Layers, file: &str) -> Option<(usize, &'a str)> {
    layers
        .order
        .iter()
        .enumerate()
        .flat_map(|(level, layers)| layers.iter().map(move |layer| (level, layer)))
        .filter(|(_, layer)| layer.holds(file))
        .max_by_key(|(_, layer)| layer.text.len())
        .map(|(level, layer)| (level, layer.text.as_str()))
}
