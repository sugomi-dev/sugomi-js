//! `sugomi baseline`: accepts the findings of every rule as they are now, in
//! `sugomi.baseline.json`, so that a check fails only on what is new.

use std::io::Write;
use std::path::Path;

use sugomi_core::baseline::{Baseline, FILE};

use crate::rules::Rules;

pub const USAGE: &str =
    "usage: sugomi baseline [--dry-run] | sugomi baseline --ratchet <ref> | sugomi baseline --help";

const HELP: &str = "sugomi baseline writes sugomi.baseline.json: the findings of every rule of \
layers and conventions as they are now, by rule and file, which the checks then leave out. Adopt \
a rule on a project that breaks it, and fail only on what is new. Run it again to drop the \
entries that no longer occur. Each entry says what its finding was; write in its note why it is \
accepted, which sugomi never writes and keeps while the entry stays.

  --dry-run         say what it would accept and drop, and write nothing
  --ratchet <ref>   fail (exit 1) when sugomi.baseline.json accepts a rule and file it did not
                    accept at the git <ref>: the debt may only shrink. Run it in CI against the
                    branch a pull request merges into.";

/// Whether the baseline at `root` accepts a rule and file that it did not at `reference`: what
/// it accepts anew, or how many it paid off and how many are left.
fn ratchet(root: &Path, reference: &str) -> Result<(u8, String), String> {
    let Some(before) = sugomi_core::baseline::at(root, reference)? else {
        return Ok((
            0,
            format!("{FILE} is new since {reference}: nothing to compare.\n"),
        ));
    };
    let now = sugomi_core::baseline::load(root)?.unwrap_or_default();
    let key = |entry: &sugomi_core::baseline::Entry| (entry.rule.clone(), entry.file.clone());
    let had: std::collections::BTreeSet<_> = before.accepted.iter().map(key).collect();
    let has: std::collections::BTreeSet<_> = now.accepted.iter().map(key).collect();
    let added: Vec<_> = has.difference(&had).collect();
    if added.is_empty() {
        let paid = had.difference(&has).count();
        let left = has.len();
        return Ok((
            0,
            format!("{FILE} did not grow since {reference}: {paid} paid off, {left} left.\n"),
        ));
    }
    let entries = match added.len() {
        1 => "1 entry was".to_string(),
        n => format!("{n} entries were"),
    };
    let mut text = format!(
        "{FILE} grew since {reference}: {entries} added. Fix a new finding rather than accept it.\n"
    );
    for (rule, file) in added {
        text.push_str(&format!("  + {rule} {file}\n"));
    }
    Ok((1, text))
}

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
        [flag, reference] if flag == "--ratchet" => {
            return match ratchet(root, reference) {
                Ok((code, text)) => {
                    let _ = write!(out, "{text}");
                    code
                }
                Err(error) => {
                    let _ = writeln!(err, "error: {error}");
                    2
                }
            };
        }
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
