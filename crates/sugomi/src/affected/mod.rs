//! `sugomi affected`: the files and tests of a project that a change reaches through its imports.

pub mod changes;
pub mod impact;

use std::io::Write;
use std::path::Path;

pub const USAGE: &str = "usage: sugomi affected [<file>...] [--since <ref>] [--tests] [--json] | \
sugomi affected --help";

/// Runs `sugomi affected <args>` in `root`; its exit code: 0 when it lists what a change affects,
/// 2 on an error.
pub fn run(_args: &[String], _root: &Path, _out: &mut impl Write, _err: &mut impl Write) -> u8 {
    0
}
