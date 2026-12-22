//! `sugomi map --print --format html`: the module graph as one page to explore in a browser. It
//! fetches nothing: the data is in the page as JSON, and a short script draws it.

use serde_json::{Value, json};

use crate::diagram::Drawing;

/// The HTML page of a drawing.
pub(crate) fn page(drawing: &Drawing) -> String {
    let nodes: Vec<Value> = (drawing.folders.iter())
        .flat_map(|(folder, nodes)| {
            nodes.iter().map(move |node| {
                json!({
                    "id": node.id,
                    "name": node.name,
                    "folder": folder,
                    "red": drawing.red.contains(&node.id),
                })
            })
        })
        .collect();
    let packages: Vec<Value> = (drawing.packages.iter())
        .map(|node| json!({ "id": node.id, "name": node.name }))
        .collect();
    let edges: Vec<Value> = (drawing.arrows.iter())
        .map(|arrow| {
            json!({
                "from": arrow.from,
                "to": arrow.to,
                "typeOnly": arrow.type_only,
                "red": arrow.red,
                "rules": arrow.rules,
            })
        })
        .collect();
    let findings: Vec<Value> = (drawing.findings.iter())
        .map(|located| {
            let finding = located.finding;
            json!({
                "file": finding.file,
                "line": finding.line,
                "rule": finding.rule,
                "level": finding.level,
                "message": finding.message,
                "why": finding.why,
                "node": located.node,
            })
        })
        .collect();
    let data = json!({
        "nodes": nodes,
        "packages": packages,
        "edges": edges,
        "findings": findings,
    });
    // Inside a script, `</` could close it: JSON reads `<\/` as the same text.
    let data = data.to_string().replace("</", "<\\/");
    format!(
        "{HEAD}<style>\n{STYLE}</style>\n</head>\n<body>\n{BODY}<script type=\"application/json\" id=\"sugomi-data\">{data}</script>\n<script id=\"mermaid-lib\">\n{MERMAID}</script>\n<script>\n{SCRIPT}</script>\n</body>\n</html>\n"
    )
}

const HEAD: &str = "<!DOCTYPE html>
<html lang=\"en\">
<head>
<meta charset=\"utf-8\">
<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">
<title>sugomi map</title>
";

const STYLE: &str = include_str!("page/page.css");

const BODY: &str = include_str!("page/page.html");

const SCRIPT: &str = include_str!("page/page.js");

/// Mermaid, which draws the diagram: in the page, so that it draws offline.
const MERMAID: &str = include_str!("page/vendor/mermaid.min.js");
