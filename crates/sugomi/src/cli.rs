//! `sugomi <command> [<args>...]`, `sugomi --help` and `sugomi --version`.

use std::io::Write;
use std::path::Path;

pub const USAGE: &str = "usage: sugomi <command> [<args>...] | sugomi --help | sugomi --version";

const HELP: &str = "sugomi reads the module graph of a JavaScript or TypeScript project: every \
require() and import, CommonJS and ESM alike, resolved as Node.js and TypeScript do.

Commands:
  affected  the files and tests a change reaches through the imports

Run sugomi <command> --help for the options of a command.";

/// Runs `sugomi <args>` in `root`; the exit code of the command, or 2 when there is none.
pub fn run(
    args: &[String],
    root: &Path,
    _color: bool,
    out: &mut impl Write,
    err: &mut impl Write,
) -> u8 {
    match args {
        [arg] if arg == "--help" => {
            let _ = writeln!(out, "{HELP}\n\n{USAGE}");
            0
        }
        [arg] if arg == "--version" => {
            let _ = writeln!(out, "sugomi {}", env!("CARGO_PKG_VERSION"));
            0
        }
        [command, args @ ..] if command == "affected" => crate::affected::run(args, root, out, err),
        [command, ..] if !command.starts_with("--") => {
            let _ = writeln!(err, "sugomi: no command {command}\n{USAGE}");
            2
        }
        _ => {
            let _ = writeln!(err, "{USAGE}");
            2
        }
    }
}
