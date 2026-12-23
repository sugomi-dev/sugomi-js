//! `// sugomi-allow: reason` and `// sugomi-allow <rule>: reason`: the line after the comment is
//! a deliberate exception, with its reason where the next reader finds it. No reason, no
//! exception: a marker with nothing after the colon allows nothing. An allowed finding is never
//! hidden: reports list it apart, with its reason.

use std::path::Path;

use crate::findings::Finding;

/// The marker.
pub const MARKER: &str = "sugomi-allow";

/// The reason the comment above `line` (counted from 1) of `text` gives to allow `rule` there.
pub fn reason(text: &str, line: u32, rule: &str) -> Option<String> {
    let above = text.lines().nth((line as usize).checked_sub(2)?)?;
    let after = &above[above.find(MARKER)? + MARKER.len()..];
    let (named, reason) = after.split_once(':')?;
    let named = named.trim();
    let reason = (reason.trim())
        .trim_end_matches("*/}")
        .trim_end_matches("*/")
        .trim();
    (!reason.is_empty() && (named.is_empty() || named == rule)).then(|| reason.to_string())
}

/// `findings` split into those that stand and those a comment allows, with its reason. The text
/// of a file is `planted` when it names it, else what is on disk.
pub fn split(
    root: &Path,
    findings: Vec<Finding>,
    planted: Option<(&str, &str)>,
) -> (Vec<Finding>, Vec<(Finding, String)>) {
    let mut texts = std::collections::BTreeMap::new();
    let (mut stand, mut allowed) = (Vec::new(), Vec::new());
    for finding in findings {
        let why = finding.line.and_then(|line| {
            let text = texts
                .entry(finding.file.clone())
                .or_insert_with(|| match planted {
                    Some((file, text)) if file == finding.file => text.to_string(),
                    _ => std::fs::read_to_string(root.join(&finding.file)).unwrap_or_default(),
                });
            reason(text, line, &finding.rule)
        });
        match why {
            Some(why) => allowed.push((finding, why)),
            None => stand.push(finding),
        }
    }
    (stand, allowed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::findings::Level;

    #[test]
    fn a_marker_with_a_reason_allows_the_line_after_it() {
        let text = "// sugomi-allow: the SDK ships no types\nimport a;\n\
                    // sugomi-allow pure: going away in Q3\nimport b;\n\
                    // sugomi-allow:\nimport c;\n\
                    {/* sugomi-allow: jsx */}\nimport d;\n\
                    /* sugomi-allow other: no */\nimport e;";
        assert_eq!(
            reason(text, 2, "pure").as_deref(),
            Some("the SDK ships no types")
        );
        assert_eq!(reason(text, 4, "pure").as_deref(), Some("going away in Q3"));
        assert_eq!(reason(text, 6, "pure"), None, "no reason, no exception");
        assert_eq!(reason(text, 8, "pure").as_deref(), Some("jsx"));
        assert_eq!(reason(text, 10, "pure"), None, "it names another rule");
        assert_eq!(reason(text, 1, "pure"), None);
        assert_eq!(reason(text, 3, "pure"), None);
        assert_eq!(reason("// sugomi-allow no colon\nx", 2, "pure"), None);
    }

    #[test]
    fn split_reads_the_planted_text_or_the_file() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.ts"), "// sugomi-allow: disk\nx").unwrap();
        let finding = |file: &str, line| Finding {
            rule: "r".into(),
            level: Level::Error,
            file: file.into(),
            line,
            message: "m".into(),
            why: None,
            decision: None,
            import: None,
        };
        let findings = vec![
            finding("a.ts", Some(2)),
            finding("a.ts", None),
            finding("b.ts", Some(2)),
            finding("gone.ts", Some(2)),
        ];
        let planted = Some(("b.ts", "// sugomi-allow: planted\nx"));
        let (stand, allowed) = split(dir.path(), findings, planted);
        assert_eq!(stand, [finding("a.ts", None), finding("gone.ts", Some(2))]);
        assert_eq!(
            allowed,
            [
                (finding("a.ts", Some(2)), "disk".to_string()),
                (finding("b.ts", Some(2)), "planted".to_string())
            ]
        );
    }
}
