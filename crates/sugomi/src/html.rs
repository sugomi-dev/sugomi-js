//! `sugomi check --html <file>`: the rules of sugomi.json and where they stand, as one page for
//! a human. Self-contained and without script; it is no contract (`--json` is), and it shows what
//! `check` decided without changing it.

use std::collections::BTreeMap;
use std::fmt::Write;

use serde_json::Value;

use crate::rules::About;

/// `text`, safe inside an element or a quoted attribute.
pub fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            c => escaped.push(c),
        }
    }
    escaped
}

const STYLE: &str = "body{font:15px/1.5 system-ui,sans-serif;max-width:72rem;margin:2rem auto;\
padding:0 1rem;color:#1f2328}h1{font-size:1.5rem}h2{font-size:1.15rem;margin-top:2rem}\
table{border-collapse:collapse;width:100%}th,td{text-align:left;padding:.35rem .6rem;\
border-bottom:1px solid #d0d7de;vertical-align:top}th{background:#f6f8fa}\
code{font:13px ui-monospace,monospace}.error{color:#cf222e}.warn{color:#9a6700}\
.clean{color:#1a7f37}.muted{color:#59636e}";

fn str_of<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or_default()
}

/// Where a finding is: its file, and its line when it has one.
fn place(finding: &Value) -> String {
    match finding["line"].as_u64() {
        Some(line) => format!("{}:{line}", str_of(finding, "file")),
        None => str_of(finding, "file").to_string(),
    }
}

/// The page of `report`, the JSON `check` printed, over the rules `about`.
pub fn page(project: &str, about: &[About], report: &Value) -> String {
    let empty = Vec::new();
    let findings = report["findings"].as_array().unwrap_or(&empty);
    let allowed = report["allowed"].as_array().unwrap_or(&empty);
    let count = |level: &str| {
        findings
            .iter()
            .filter(|f| str_of(f, "level") == level)
            .count()
    };
    let (errors, warnings) = (count("error"), count("warn"));
    let mut by_rule: BTreeMap<&str, Vec<&Value>> = BTreeMap::new();
    for finding in findings {
        by_rule
            .entry(str_of(finding, "rule"))
            .or_default()
            .push(finding);
    }
    let mut html = String::new();
    let project = escape(project);
    let _ = write!(
        html,
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <title>Architecture of {project}</title>\n<style>{STYLE}</style>\n</head>\n<body>\n\
         <h1>Architecture of {project}</h1>\n"
    );
    let state = match (errors, warnings) {
        (0, 0) => "<p class=\"clean\">No findings.</p>".to_string(),
        _ => format!(
            "<p><span class=\"error\">errors: {errors}</span>, \
             <span class=\"warn\">warnings: {warnings}</span></p>"
        ),
    };
    html.push_str(&state);
    if let Some(accepted) = report["baseline"]["accepted"].as_u64() {
        let _ = write!(
            html,
            "\n<p class=\"muted\">accepted by sugomi.baseline.json: {accepted}</p>"
        );
    }
    let _ = write!(
        html,
        "\n<h2>Rules</h2>\n<table>\n<tr><th>Rule</th><th>Kind</th><th>Level</th>\
         <th>Over</th><th>Why</th><th>Findings</th></tr>\n"
    );
    for rule in about {
        let found = by_rule.get(rule.id).map_or(0, Vec::len);
        let why = match (rule.why, rule.decision) {
            (Some(why), Some(decision)) => format!("{} ({})", escape(why), escape(decision)),
            (Some(why), None) => escape(why),
            (None, Some(decision)) => escape(decision),
            (None, None) => String::new(),
        };
        let _ = writeln!(
            html,
            "<tr><td><code>{}</code></td><td>{} {}</td><td>{}</td><td><code>{}</code></td>\
             <td>{why}</td><td>{found}</td></tr>",
            escape(rule.id),
            rule.command,
            rule.kind,
            format!("{:?}", rule.level).to_lowercase(),
            escape(&rule.scope.join(", ")),
        );
    }
    html.push_str("</table>\n");
    for (rule, findings) in &by_rule {
        let _ = write!(html, "<h2><code>{}</code></h2>\n<table>\n", escape(rule));
        for finding in findings {
            let level = str_of(finding, "level");
            let _ = writeln!(
                html,
                "<tr><td class=\"{level}\">{level}</td><td><code>{}</code></td><td>{}</td></tr>",
                escape(&place(finding)),
                escape(str_of(finding, "message")),
            );
        }
        html.push_str("</table>\n");
    }
    if !allowed.is_empty() {
        html.push_str("<h2>Allowed on purpose</h2>\n<table>\n");
        for finding in allowed {
            let _ = writeln!(
                html,
                "<tr><td><code>{}</code></td><td><code>{}</code></td><td>{}</td></tr>",
                escape(&place(finding)),
                escape(str_of(finding, "rule")),
                escape(str_of(finding, "reason")),
            );
        }
        html.push_str("</table>\n");
    }
    html.push_str("</body>\n</html>\n");
    html
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_escaped_for_an_element_or_an_attribute() {
        assert_eq!(
            escape(r#"<a href="x">'&'</a>"#),
            "&lt;a href=&quot;x&quot;&gt;&#39;&amp;&#39;&lt;/a&gt;"
        );
    }
}
