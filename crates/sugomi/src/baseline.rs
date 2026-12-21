//! `sugomi baseline`: accepts the findings of every rule as they are now, in
//! `sugomi.baseline.json`, so that a check fails only on what is new.

use std::io::Write;
use std::path::Path;

use sugomi_core::baseline::{Baseline, FILE};

use crate::rules::Rules;

pub const USAGE: &str = "usage: sugomi baseline | sugomi baseline --help";

const HELP: &str = "sugomi baseline writes sugomi.baseline.json: the findings of every rule of \
layers and conventions as they are now, by rule and file, which the checks then leave out. Adopt \
a rule on a project that breaks it, and fail only on what is new. Run it again to drop the \
entries that no longer occur; the note of an entry that stays is kept, so write there why it is \
accepted.";

/// Runs `sugomi baseline <args>` in `root`; its exit code.
pub fn run(args: &[String], root: &Path, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    match args {
        [] => {}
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
        baseline.write(root)?;
        Ok((baseline.accepted.len(), previous.map(|p| p.accepted.len())))
    });
    match written {
        Ok((now, before)) => {
            let before = before.map_or(String::new(), |before| format!(" (it had {before})"));
            let _ = writeln!(
                out,
                "{FILE} accepts {now} findings, by rule and file{before}."
            );
            0
        }
        Err(error) => {
            let _ = writeln!(err, "error: {error}");
            2
        }
    }
}
