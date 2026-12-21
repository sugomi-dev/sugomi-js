//! `sugomi explain <id>`: what a rule or a decision is for, what it governs, and what it finds.

use std::io::Write;
use std::path::Path;

use crate::rules::Rules;

pub const USAGE: &str = "usage: sugomi explain <rule or decision id> | sugomi explain --help";

const HELP: &str = "sugomi explain says what a rule of layers or conventions is for (its why and \
the decision it keeps), what it governs, and what it finds now; or, for a decision, what it \
chose, what it rejected, and what each rule that keeps it finds.";

/// Runs `sugomi explain <args>` in `root` and returns its exit code.
pub fn run(args: &[String], root: &Path, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let id = match args {
        [arg] if arg == "--help" => {
            let _ = writeln!(out, "{HELP}\n\n{USAGE}");
            return 0;
        }
        [id] if !id.starts_with('-') => id,
        _ => {
            let _ = writeln!(err, "{USAGE}");
            return 2;
        }
    };
    let explained = Rules::load(root).and_then(|rules| {
        let findings = rules.findings(root)?;
        let about = rules.about();
        let count = |rule: &str| findings.iter().filter(|f| f.rule == rule).count();
        if let Some(rule) = about.iter().find(|r| r.id == id) {
            let level = format!("{:?}", rule.level).to_lowercase();
            let _ = writeln!(out, "{} ({} {}), {level}", rule.id, rule.command, rule.kind);
            if let Some(why) = rule.why {
                let _ = writeln!(out, "  why: {why}");
            }
            if let Some(decision) = rule.decision {
                let title = rules
                    .decisions
                    .iter()
                    .find(|d| d.id == decision)
                    .map(|d| d.title.as_str());
                let _ = writeln!(out, "  keeps {decision}: {}", title.unwrap_or_default());
            }
            let _ = writeln!(out, "  governs: {}", rule.scope.join(", "));
            let found: Vec<_> = findings.iter().filter(|f| f.rule == id.as_str()).collect();
            let _ = writeln!(out, "  finds {}:", found.len());
            for finding in found {
                let place = finding
                    .line
                    .map_or(finding.file.clone(), |l| format!("{}:{l}", finding.file));
                let _ = writeln!(out, "    {place} {}", finding.message);
            }
            return Ok(());
        }
        let decision = (rules.decisions.iter())
            .find(|d| d.id == *id)
            .ok_or_else(|| format!("sugomi.json has no rule or decision `{id}`"))?;
        let _ = writeln!(out, "{}  {}", decision.id, decision.title);
        if let Some(why) = &decision.why {
            let _ = writeln!(out, "  why: {why}");
        }
        for alternative in &decision.alternatives {
            let _ = writeln!(
                out,
                "  rejected: {}: {}",
                alternative.option, alternative.why_not
            );
        }
        let keeping: Vec<_> = about
            .iter()
            .filter(|r| r.decision == Some(id.as_str()))
            .collect();
        if keeping.is_empty() {
            let why = decision
                .why_not_enforceable
                .as_deref()
                .unwrap_or("nothing says why");
            let _ = writeln!(out, "  no rule keeps it: {why}");
        }
        for rule in keeping {
            let _ = writeln!(
                out,
                "  kept by {} ({} {}): {} findings",
                rule.id,
                rule.command,
                rule.kind,
                count(rule.id)
            );
        }
        Ok(())
    });
    match explained {
        Ok(()) => 0,
        Err(error) => {
            let _ = writeln!(err, "error: {error}");
            2
        }
    }
}
