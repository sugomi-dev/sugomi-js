//! `sugomi mcp`: the tools of sugomi as a Model Context Protocol server, on stdio.

use std::io::{BufRead, Write};
use std::path::Path;

pub const USAGE: &str = "";

pub const PROTOCOL_VERSIONS: &[&str] = &[""];

pub fn serve(_root: &Path, _input: impl BufRead, _output: &mut impl Write) {}
