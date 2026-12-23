//! What a check finds, whatever the command: a rule broken in a file, at a level. And how it is
//! reported, with the options every check takes: the format, and filters that narrow what is
//! shown but never the exit code.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::Path;

use globset::{Glob, GlobMatcher};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// How much a broken rule matters: an error fails the check, a warning is only shown, and a
/// rule that is off is not checked.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize, JsonSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    #[default]
    Error,
    #[serde(alias = "warning")]
    Warn,
    Off,
}

/// A rule broken in a file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Finding {
    /// The id of the rule.
    pub rule: String,
    pub level: Level,
    pub file: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    /// What is wrong: `imports service/user.js`.
    pub message: String,
    /// Why the rule exists, as its config says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// The decision the rule keeps.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decision: Option<String>,
    /// The import it blames, the file or package it names, when it blames one: the line alone
    /// can hold more than one import.
    #[serde(skip)]
    pub import: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Human,
    Json,
    Github,
    /// The count of findings by rule.
    Summary,
}

/// The options of a report.
#[derive(Debug)]
pub struct Report {
    pub format: Format,
    /// Only the findings at this level: `--level error` leaves the warnings out.
    pub level: Option<Level>,
    /// Only the findings in the files these globs match.
    pub paths: Vec<GlobMatcher>,
    /// Only the findings in the files changed since this git ref.
    pub since: Option<String>,
    /// The rules that ran, whose entries of the baseline that match nothing are reported as
    /// gone; `None` to report none.
    pub rules: Option<Vec<String>>,
    /// A file and the text that stands for it, not yet on disk: what an editor or an agent is
    /// about to write.
    pub planted: Option<(String, String)>,
}

/// The flags of a report, as `parse` reads them.
pub const FLAGS: &str = "[--json | --github | --summary] [--level error|warn] [--paths <glob>] \
                         [--since <ref>]";

impl Report {
    /// The report the flags of `args` ask for, or `None` when one is wrong.
    pub fn parse(args: &[String]) -> Option<Self> {
        let mut report = Self {
            format: Format::Human,
            level: None,
            paths: Vec::new(),
            since: None,
            rules: None,
            planted: None,
        };
        let mut formats = 0;
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--json" => (report.format, formats) = (Format::Json, formats + 1),
                "--github" => (report.format, formats) = (Format::Github, formats + 1),
                "--summary" => (report.format, formats) = (Format::Summary, formats + 1),
                "--level" => {
                    report.level = Some(match args.next()?.as_str() {
                        "error" => Level::Error,
                        "warn" | "warning" => Level::Warn,
                        _ => return None,
                    })
                }
                "--paths" => {
                    let glob = Glob::new(args.next()?).ok()?;
                    report.paths.push(glob.compile_matcher());
                }
                "--since" => report.since = Some(args.next()?.clone()),
                _ => return None,
            }
        }
        (formats <= 1).then_some(report)
    }

    /// Prints `findings` in `root` and returns the exit code: 1 when any of them, shown or
    /// not, is an error; 2 when the files changed since the ref are unknown.
    pub fn print(
        &self,
        root: &Path,
        findings: &[Finding],
        out: &mut dyn Write,
    ) -> Result<u8, String> {
        // The baseline's findings are left out of everything, the exit code included.
        let baseline = crate::baseline::load(root)?;
        // A `sugomi-allow` comment is a deliberate exception: listed apart, with its reason.
        let planted = (self.planted.as_ref()).map(|(file, text)| (file.as_str(), text.as_str()));
        let (standing, allowed) = crate::allow::split(root, findings.to_vec(), planted);
        let all = standing.as_slice();
        let kept: Vec<Finding> = (all.iter())
            .filter(|f| baseline.as_ref().is_none_or(|b| !b.accepts(f)))
            .cloned()
            .collect();
        let findings = kept.as_slice();
        let accepted = baseline.as_ref().map(|baseline| {
            let gone = (self.rules.as_ref()).map(|rules| baseline.gone(all, rules));
            (all.len() - findings.len(), gone)
        });
        let failed = findings.iter().any(|f| f.level == Level::Error);
        let changed = match &self.since {
            Some(reference) => Some(crate::changes::since(root, reference)?),
            None => None,
        };
        let shown: Vec<&Finding> = findings
            .iter()
            .filter(|f| self.level.is_none_or(|level| f.level == level))
            .filter(|f| self.paths.is_empty() || self.paths.iter().any(|p| p.is_match(&f.file)))
            .filter(|f| {
                changed
                    .as_ref()
                    .is_none_or(|changed| changed.contains(&f.file))
            })
            .collect();
        match self.format {
            Format::Human => human(&shown, out),
            Format::Json => {
                let mut json = serde_json::json!({ "findings": shown });
                if !allowed.is_empty() {
                    let allowed = (allowed.iter())
                        .map(|(finding, reason)| {
                            let mut json = serde_json::json!(finding);
                            json["reason"] = serde_json::json!(reason);
                            json
                        })
                        .collect();
                    json["allowed"] = serde_json::Value::Array(allowed);
                }
                if let Some((accepted, gone)) = accepted {
                    json["baseline"] = serde_json::json!({ "accepted": accepted, "gone": gone });
                }
                let _ = writeln!(out, "{json}");
            }
            Format::Github => github(&shown, out),
            Format::Summary => summary(&shown, out),
        }
        if self.format == Format::Github {
            for (finding, reason) in &allowed {
                let line = (finding.line).map_or(String::new(), |line| format!(",line={line}"));
                let _ = writeln!(
                    out,
                    "::notice file={}{line},title={}::{}",
                    crate::github::property(&finding.file),
                    crate::github::property(&format!("{} (allowed)", finding.rule)),
                    crate::github::data(reason)
                );
            }
        }
        if let (Format::Human | Format::Summary, false) = (self.format, allowed.is_empty()) {
            let _ = writeln!(out, "allowed on purpose: {}", allowed.len());
            for (finding, reason) in &allowed {
                let _ = writeln!(out, "  {} {} ({reason})", place(finding), finding.rule);
            }
        }
        if let (Format::Human | Format::Summary, Some((accepted, gone))) = (self.format, accepted) {
            let _ = match gone {
                Some(gone) if gone > 0 => writeln!(
                    out,
                    "accepted by {}: {accepted}; {gone} no longer occur, run `sugomi baseline` \
                     to update it",
                    crate::baseline::FILE
                ),
                _ => writeln!(out, "accepted by {}: {accepted}", crate::baseline::FILE),
            };
        }
        Ok(u8::from(failed))
    }
}

/// Where a finding is: `file:line`, or the file alone.
fn place(finding: &Finding) -> String {
    match finding.line {
        Some(line) => format!("{}:{line}", finding.file),
        None => finding.file.clone(),
    }
}

/// The rule and the decision it keeps: `domain-no-io, ADR-014`.
fn source(finding: &Finding) -> String {
    match &finding.decision {
        Some(decision) => format!("{}, {decision}", finding.rule),
        None => finding.rule.clone(),
    }
}

fn counts(findings: &[&Finding]) -> String {
    let errors = findings.iter().filter(|f| f.level == Level::Error).count();
    format!("errors: {errors}, warnings: {}", findings.len() - errors)
}

/// One line by finding, the warnings marked, and the reason of a rule at its first finding
/// only: a rule broken a hundred times would print its reason a hundred times.
fn human(findings: &[&Finding], out: &mut dyn Write) {
    if findings.is_empty() {
        let _ = writeln!(out, "No findings.");
        return;
    }
    let mut explained = std::collections::BTreeSet::new();
    for finding in findings {
        let warning = if finding.level == Level::Warn {
            "warning: "
        } else {
            ""
        };
        let _ = writeln!(
            out,
            "{warning}{} {} ({})",
            place(finding),
            finding.message,
            source(finding)
        );
        if let Some(why) = &finding.why
            && explained.insert(&finding.rule)
        {
            let _ = writeln!(out, "  why: {why}");
        }
    }
    let _ = writeln!(out, "\n{}", counts(findings));
}

fn github(findings: &[&Finding], out: &mut dyn Write) {
    for finding in findings {
        let command = if finding.level == Level::Warn {
            "warning"
        } else {
            "error"
        };
        let line = finding
            .line
            .map(|line| format!(",line={line}"))
            .unwrap_or_default();
        let why = finding
            .why
            .as_ref()
            .map(|why| format!(": {why}"))
            .unwrap_or_default();
        let _ = writeln!(
            out,
            "::{command} file={}{line},title={}::{}",
            crate::github::property(&finding.file),
            crate::github::property(&source(finding)),
            crate::github::data(&format!("{}{why}", finding.message))
        );
    }
}

/// The count of findings of each rule, the most broken first.
fn summary(findings: &[&Finding], out: &mut dyn Write) {
    let mut by_rule: BTreeMap<(&str, Level), usize> = BTreeMap::new();
    for finding in findings {
        *by_rule.entry((&finding.rule, finding.level)).or_default() += 1;
    }
    let mut rules: Vec<_> = by_rule.into_iter().collect();
    rules.sort_by(|(a, an), (b, bn)| bn.cmp(an).then(a.cmp(b)));
    for ((rule, level), count) in rules {
        let level = if level == Level::Warn {
            " (warning)"
        } else {
            ""
        };
        let _ = writeln!(out, "{count:>5}  {rule}{level}");
    }
    let _ = writeln!(out, "\n{}", counts(findings));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finding(rule: &str, level: Level, file: &str, line: Option<u32>) -> Finding {
        Finding {
            rule: rule.into(),
            level,
            file: file.into(),
            line,
            message: format!("breaks {rule}"),
            why: (rule != "plain").then(|| format!("{rule} matters")),
            decision: (rule == "kept").then(|| "ADR-1".into()),
            import: None,
        }
    }

    fn findings() -> Vec<Finding> {
        vec![
            finding("kept", Level::Error, "src/a.js", Some(3)),
            finding("kept", Level::Error, "src/b.js", Some(1)),
            finding("loose", Level::Warn, "lib/c.js", None),
            finding("plain", Level::Error, "lib/d.js", Some(2)),
        ]
    }

    fn report(args: &[&str]) -> Option<Report> {
        let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        Report::parse(&args)
    }

    fn print(args: &[&str], findings: &[Finding]) -> (u8, String) {
        let mut out = Vec::new();
        let dir = tempfile::tempdir().unwrap();
        let code = report(args)
            .unwrap()
            .print(dir.path(), findings, &mut out)
            .unwrap();
        (code, String::from_utf8(out).unwrap())
    }

    #[test]
    fn a_human_report_gives_each_finding_its_rule_and_each_rule_its_reason_once() {
        assert_eq!(
            print(&[], &findings()),
            (
                1,
                "src/a.js:3 breaks kept (kept, ADR-1)\n  why: kept matters\n\
                 src/b.js:1 breaks kept (kept, ADR-1)\n\
                 warning: lib/c.js breaks loose (loose)\n  why: loose matters\n\
                 lib/d.js:2 breaks plain (plain)\n\
                 \nerrors: 3, warnings: 1\n"
                    .into()
            )
        );
        assert_eq!(print(&[], &[]), (0, "No findings.\n".into()));
    }

    #[test]
    fn warnings_alone_do_not_fail() {
        let warnings = vec![finding("loose", Level::Warn, "a.js", None)];
        assert_eq!(print(&[], &warnings).0, 0);
    }

    #[test]
    fn filters_narrow_what_is_shown_but_not_the_exit_code() {
        assert_eq!(
            print(&["--level", "warn"], &findings()),
            (1, "warning: lib/c.js breaks loose (loose)\n  why: loose matters\n\nerrors: 0, warnings: 1\n".into())
        );
        let (code, out) = print(&["--paths", "src/**", "--level", "error"], &findings());
        assert_eq!(code, 1);
        assert!(out.ends_with("errors: 2, warnings: 0\n"), "{out}");
        assert_eq!(
            print(&["--paths", "nothing/**"], &findings()),
            (1, "No findings.\n".into())
        );
    }

    #[test]
    fn since_keeps_the_findings_of_the_files_changed_since_a_ref() {
        let dir = crate::changes::tests::repository(&[("src/a.js", "")]);
        std::fs::write(dir.path().join("src/a.js"), "changed").unwrap();
        let mut out = Vec::new();
        let code = report(&["--since", "HEAD", "--summary"])
            .unwrap()
            .print(dir.path(), &findings(), &mut out)
            .unwrap();
        assert_eq!(code, 1);
        assert_eq!(
            String::from_utf8(out).unwrap(),
            "    1  kept\n\nerrors: 1, warnings: 0\n"
        );
        let error =
            report(&["--since", "nope"])
                .unwrap()
                .print(dir.path(), &findings(), &mut Vec::new());
        assert!(error.unwrap_err().contains("nope"));
    }

    #[test]
    fn json_lists_every_field_of_the_findings_shown() {
        let (_, out) = print(&["--json", "--level", "warn"], &findings());
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&out).unwrap(),
            serde_json::json!({ "findings": [{
                "rule": "loose", "level": "warn", "file": "lib/c.js", "message": "breaks loose", "why": "loose matters"
            }] })
        );
    }

    #[test]
    fn github_annotates_each_finding_at_its_level() {
        let (_, out) = print(&["--github"], &findings()[1..]);
        assert_eq!(
            out,
            "::error file=src/b.js,line=1,title=kept%2C ADR-1::breaks kept: kept matters\n\
             ::warning file=lib/c.js,title=loose::breaks loose: loose matters\n\
             ::error file=lib/d.js,line=2,title=plain::breaks plain\n"
        );
    }

    #[test]
    fn the_summary_counts_the_findings_of_each_rule() {
        let (_, out) = print(&["--summary"], &findings());
        assert_eq!(
            out,
            "    2  kept\n    1  loose (warning)\n    1  plain\n\nerrors: 3, warnings: 1\n"
        );
    }

    #[test]
    fn wrong_flags_are_no_report() {
        for args in [
            &["--json", "--github"][..],
            &["--level"],
            &["--level", "info"],
            &["--paths"],
            &["--paths", "a["],
            &["--since"],
            &["--nope"],
        ] {
            assert!(report(args).is_none(), "{args:?}");
        }
        assert_eq!(
            report(&["--level", "warning"]).unwrap().level,
            Some(Level::Warn)
        );
    }

    #[test]
    fn levels_are_read_as_the_config_writes_them() {
        for (text, level) in [
            ("\"error\"", Level::Error),
            ("\"warn\"", Level::Warn),
            ("\"warning\"", Level::Warn),
            ("\"off\"", Level::Off),
        ] {
            assert_eq!(serde_json::from_str::<Level>(text).unwrap(), level);
        }
    }
}
