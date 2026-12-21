//! `sugomi <command> [<args>...]`, `sugomi --help` and `sugomi --version`.

use std::io::Write;
use std::path::Path;

pub const USAGE: &str = "usage: sugomi <command> [<args>...] | sugomi --help | sugomi --version";

/// Runs `sugomi <args>` in `root`; the exit code of the command, or 2 when there is none.
pub fn run(_args: &[String], _root: &Path, _out: &mut impl Write, _err: &mut impl Write) -> u8 {
    0
}
