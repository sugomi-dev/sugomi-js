//! `sugomi check --watch`: the check again each time a file of the project changes, telling
//! what it finds anew and what it no longer finds.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::Path;

use serde_json::Value;
use sugomi_core::findings::{Format, Report};

use crate::rules::Rules;

/// Checks `root` as `report` says, then again at each of `changes`, `runs` times at most; the
/// exit code of the last check.
pub fn watch(
    root: &Path,
    report: &Report,
    changes: &mut dyn Iterator<Item = ()>,
    runs: Option<usize>,
    out: &mut dyn Write,
) -> u8 {
    let (mut code, mut before) = match check(root, report, Some(out)) {
        Ok((code, shown)) => (code, shown),
        Err(error) => {
            let _ = writeln!(out, "error: {error}");
            (2, Vec::new())
        }
    };
    let mut done = 0;
    while runs.is_none_or(|runs| done < runs) {
        if changes.next().is_none() {
            break;
        }
        done += 1;
        let _ = writeln!(out);
        match check(root, report, None) {
            Ok((now, after)) => {
                told(&before, &after, out);
                (code, before) = (now, after);
            }
            Err(error) => {
                let _ = writeln!(out, "error: {error}");
                code = 2;
            }
        }
    }
    code
}

/// The exit code of a check of `root`, and the findings `report` shows, printed on `out` if
/// given.
fn check(
    root: &Path,
    report: &Report,
    out: Option<&mut dyn Write>,
) -> Result<(u8, Vec<Value>), String> {
    let findings = Rules::load(root)?.findings(root)?;
    if let Some(out) = out {
        report.print(root, &findings, out)?;
    }
    let json = Report {
        format: Format::Json,
        level: report.level,
        paths: report.paths.clone(),
        since: report.since.clone(),
        rules: None,
        planted: None,
    };
    let mut printed = Vec::new();
    let code = json.print(root, &findings, &mut printed)?;
    let mut printed: Value = serde_json::from_slice(&printed).expect("a report prints JSON");
    Ok((
        code,
        printed["findings"]
            .take()
            .as_array()
            .cloned()
            .unwrap_or_default(),
    ))
}

/// What `after` finds that `before` did not, and what it no longer finds, then its counts.
fn told(before: &[Value], after: &[Value], out: &mut dyn Write) {
    let fixed: Vec<&Value> = before.iter().filter(|f| !after.contains(f)).collect();
    let new: Vec<&Value> = after.iter().filter(|f| !before.contains(f)).collect();
    let errors = after.iter().filter(|f| f["level"] == "error").count();
    let counts = format!("errors: {errors}, warnings: {}", after.len() - errors);
    if fixed.is_empty() && new.is_empty() {
        let _ = writeln!(out, "no change: {counts}");
        return;
    }
    for finding in fixed {
        let _ = writeln!(out, "fixed: {}", line(finding));
    }
    let mut explained = BTreeSet::new();
    for finding in new {
        let _ = writeln!(out, "new: {}", line(finding));
        if let Some(why) = finding["why"].as_str()
            && explained.insert(finding["rule"].as_str())
        {
            let _ = writeln!(out, "  why: {why}");
        }
    }
    let _ = writeln!(out, "{counts}");
}

/// A finding as the report prints it: `warning: file:line message (rule, decision)`.
fn line(finding: &Value) -> String {
    let warning = match finding["level"] == "warn" {
        true => "warning: ",
        false => "",
    };
    let place = match finding["line"].as_u64() {
        Some(line) => format!("{}:{line}", finding["file"].as_str().unwrap_or_default()),
        None => finding["file"].as_str().unwrap_or_default().to_string(),
    };
    let source = match finding["decision"].as_str() {
        Some(decision) => format!(
            "{}, {decision}",
            finding["rule"].as_str().unwrap_or_default()
        ),
        None => finding["rule"].as_str().unwrap_or_default().to_string(),
    };
    let message = finding["message"].as_str().unwrap_or_default();
    format!("{warning}{place} {message} ({source})")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(root: &Path, path: &str, text: &str) {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// A project whose domain may not import its service, clean.
    fn project() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "sugomi.json",
            r#"{ "layers": { "forbid": [
                { "id": "pure", "from": "domain", "to": "service", "why": "the domain is pure" },
                { "id": "lazy", "from": "domain", "to": "util", "level": "warn" }
            ] } }"#,
        );
        write(dir.path(), "domain/a.ts", "");
        write(dir.path(), "service/b.ts", "");
        write(dir.path(), "util/c.ts", "");
        dir
    }

    /// What watching `root` prints, each batch of events made by a change of `edits` first.
    fn watched(root: &Path, edits: &[(&str, &str)], runs: Option<usize>) -> (u8, String) {
        let mut edits = edits.iter();
        let mut changes = std::iter::from_fn(|| {
            let (path, text) = edits.next()?;
            write(root, path, text);
            Some(())
        });
        let report = Report::parse(&[]).unwrap();
        let mut out = Vec::new();
        let code = watch(root, &report, &mut changes, runs, &mut out);
        (code, String::from_utf8(out).unwrap())
    }

    #[test]
    fn it_reports_once_then_what_each_change_finds_anew_and_no_longer_finds() {
        let dir = project();
        let (code, out) = watched(
            dir.path(),
            &[
                ("domain/a.ts", "import '../service/b';\nimport '../util/c';"),
                ("README.md", "no change"),
                ("domain/a.ts", "// pure again\nimport '../util/c';"),
            ],
            None,
        );
        assert_eq!(code, 0);
        assert_eq!(
            out,
            "No findings.\n\
             \n\
             new: domain/a.ts:1 imports service/b.ts (pure)\n\
             \x20 why: the domain is pure\n\
             new: warning: domain/a.ts:2 imports util/c.ts (lazy)\n\
             errors: 1, warnings: 1\n\
             \n\
             no change: errors: 1, warnings: 1\n\
             \n\
             fixed: domain/a.ts:1 imports service/b.ts (pure)\n\
             errors: 0, warnings: 1\n"
        );
    }

    #[test]
    fn it_stops_after_its_runs_with_the_code_of_the_last_check() {
        let dir = project();
        let import = "import '../service/b';";
        let edits = [("domain/a.ts", import), ("domain/a.ts", "never written")];
        let (code, out) = watched(dir.path(), &edits, Some(1));
        assert_eq!(code, 1);
        assert_eq!(
            out,
            "No findings.\n\
             \n\
             new: domain/a.ts:1 imports service/b.ts (pure)\n\
             \x20 why: the domain is pure\n\
             errors: 1, warnings: 0\n"
        );
        let text = std::fs::read_to_string(dir.path().join("domain/a.ts")).unwrap();
        assert_eq!(text, import);
    }

    #[test]
    fn a_config_that_breaks_is_told_and_watching_goes_on_until_it_is_fixed() {
        let dir = project();
        let edits = [
            ("sugomi.json", "{"),
            ("sugomi.json", r#"{ "layers": { "forbid": [] } }"#),
        ];
        let (code, out) = watched(dir.path(), &edits, None);
        assert_eq!(code, 0);
        assert!(out.starts_with("No findings.\n\nerror: "), "{out}");
        assert!(
            out.ends_with("\n\nno change: errors: 0, warnings: 0\n"),
            "{out}"
        );
        // Broken from the start: the first check tells it, and the last one's code is 2.
        write(dir.path(), "sugomi.json", "{");
        let (code, out) = watched(dir.path(), &[("sugomi.json", "{")], None);
        assert_eq!(code, 2);
        assert!(out.starts_with("error: "), "{out}");
        assert_eq!(out.matches("error: ").count(), 2, "{out}");
    }

    #[test]
    fn a_finding_is_told_as_the_report_prints_it_with_its_decision_and_without_a_line() {
        let finding = serde_json::json!({
            "rule": "readme", "level": "error", "file": "domain", "message": "has no README.md",
            "decision": "ADR-1"
        });
        assert_eq!(line(&finding), "domain has no README.md (readme, ADR-1)");
    }
}
