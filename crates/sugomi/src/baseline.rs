//! `sugomi baseline`: accepts the findings of every rule as they are now, in
//! `sugomi.baseline.json`, so that a check fails only on what is new.

use std::io::Write;
use std::path::Path;

use sugomi_core::baseline::{Baseline, FILE};

use crate::rules::Rules;

pub const USAGE: &str = "usage: sugomi baseline [--dry-run] | sugomi baseline --help";

const HELP: &str = "sugomi baseline writes sugomi.baseline.json: the findings of every rule of \
layers and conventions as they are now, by rule and file, which the checks then leave out. Adopt \
a rule on a project that breaks it, and fail only on what is new. Run it again to drop the \
entries that no longer occur. Each entry says what its finding was; write in its note why it is \
accepted, which sugomi never writes and keeps while the entry stays.

  --dry-run  say what it would accept and drop, and write nothing";

/// What writing `next` over `previous` would accept anew and drop, one entry a line.
fn changes(next: &Baseline, previous: &Baseline) -> String {
    let key = |entry: &sugomi_core::baseline::Entry| (entry.rule.clone(), entry.file.clone());
    let had: std::collections::BTreeSet<_> = previous.accepted.iter().map(key).collect();
    let has: std::collections::BTreeSet<_> = next.accepted.iter().map(key).collect();
    let added: Vec<_> = has.difference(&had).collect();
    let dropped: Vec<_> = had.difference(&has).collect();
    let mut text = format!(
        "{FILE} would accept {} findings, and drop {}",
        next.accepted.len(),
        dropped.len()
    );
    if added.is_empty() && dropped.is_empty() {
        text.push_str(": it is up to date.\n");
        return text;
    }
    text.push_str(":\n");
    for (sign, entries) in [("+", added), ("-", dropped)] {
        for (rule, file) in entries {
            text.push_str(&format!("  {sign} {rule} {file}\n"));
        }
    }
    text
}

/// Runs `sugomi baseline <args>` in `root`; its exit code.
pub fn run(args: &[String], root: &Path, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let dry = args == ["--dry-run"];
    match args {
        [] => {}
        [_] if dry => {}
        [arg] if arg == "--help" => {
            let _ = writeln!(out, "{HELP}\n\n{USAGE}");
            return 0;
        }
        _ => {
            let _ = writeln!(err, "{USAGE}");
            return 2;
        }
    }
    let written = Rules::load(root).and_then(|rules| {
        let findings = rules.findings(root)?;
        let previous = sugomi_core::baseline::load(root)?;
        let baseline = Baseline::of(&findings, previous.as_ref());
        if dry {
            return Ok(Err(changes(&baseline, &previous.unwrap_or_default())));
        }
        baseline.write(root)?;
        let unnoted = (baseline.accepted.iter())
            .filter(|entry| {
                entry
                    .note
                    .as_deref()
                    .is_none_or(|note| note.trim().is_empty())
            })
            .count();
        Ok(Ok((
            baseline.accepted.len(),
            previous.map(|p| p.accepted.len()),
            unnoted,
        )))
    });
    match written {
        Ok(Err(changes)) => {
            let _ = write!(out, "{changes}");
            0
        }
        Ok(Ok((now, before, unnoted))) => {
            let before = before.map_or(String::new(), |before| format!(" (it had {before})"));
            let unnoted = match unnoted {
                0 => String::new(),
                1 => "; 1 has no note: write in each why it is accepted".into(),
                n => format!("; {n} have no note: write in each why it is accepted"),
            };
            let _ = writeln!(
                out,
                "{FILE} accepts {now} findings, by rule and file{before}{unnoted}."
            );
            0
        }
        Err(error) => {
            let _ = writeln!(err, "error: {error}");
            2
        }
    }
}
