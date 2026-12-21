//! `sugomi layers [--json | --github]` and `sugomi layers --help`.

use std::io::Write;
use std::path::Path;

use sugomi_core::github;
use sugomi_core::graph::Graph;

use crate::check::{Forbidden, check};
use crate::config::Layers;

pub const USAGE: &str = "usage: sugomi layers [--json | --github] | sugomi layers --help";

const HELP: &str = r#"sugomi layers finds the imports that go against the layers of the project, as the
"layers" section of sugomi.json declares them:

  "layers": {
    "order": [["controller", "queue"], "service", "repository", "domain", "utils"],
    "forbid": [
      { "from": "controller", "to": "repository", "reason": "a controller goes through a service" }
    ],
    "ignore": ["**/__mocks__/**"]
  }

  order   the layers from the top down: a file imports the layers below its own, never one
          above; a list puts layers side by side, free to import each other. A layer is a
          folder, a file or a glob, and a file is in the most specific one that holds it.
          A file in no layer is not checked.
  forbid  imports the order allows that the project forbids, with their reason; except lists
          the files a rule leaves out
  ignore  files neither checked nor counted as imported

Every import counts, an import of types only (import type, a JSDoc import()) too.

  --json    print the forbidden imports as JSON
  --github  print GitHub Actions annotations

Exit code: 0 without forbidden imports, 1 with them, 2 on an error."#;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Format {
    Human,
    Json,
    Github,
}

/// Runs `sugomi layers <args>` in `root` and returns its exit code.
pub fn run(args: &[String], root: &Path, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let format = match args {
        [] => Format::Human,
        [arg] if arg == "--json" => Format::Json,
        [arg] if arg == "--github" => Format::Github,
        [arg] if arg == "--help" => {
            let _ = writeln!(out, "{HELP}\n\n{USAGE}");
            return 0;
        }
        _ => {
            let _ = writeln!(err, "{USAGE}");
            return 2;
        }
    };
    let forbidden = Layers::load(root).and_then(|layers| check(&Graph::load(root), &layers));
    match forbidden {
        Ok(forbidden) => {
            report(&forbidden, format, out);
            u8::from(!forbidden.is_empty())
        }
        Err(error) => {
            let _ = writeln!(err, "error: {error}");
            2
        }
    }
}

fn report(forbidden: &[Forbidden], format: Format, out: &mut dyn Write) {
    let text = |f: &Forbidden| format!("{} imports {}: {}", f.file, f.imports, f.reason);
    match format {
        Format::Human if forbidden.is_empty() => {
            let _ = writeln!(out, "No forbidden imports.");
        }
        Format::Human => {
            for f in forbidden {
                let _ = writeln!(
                    out,
                    "{}:{} imports {}: {}",
                    f.file, f.line, f.imports, f.reason
                );
            }
            let s = if forbidden.len() == 1 { "" } else { "s" };
            let _ = writeln!(out, "\n{} forbidden import{s}", forbidden.len());
        }
        Format::Json => {
            let json = serde_json::json!({ "forbidden": forbidden });
            let _ = writeln!(out, "{json}");
        }
        Format::Github => {
            for f in forbidden {
                let _ = writeln!(
                    out,
                    "::error file={},line={},title=layers::{}",
                    github::property(&f.file),
                    f.line,
                    github::data(&text(f))
                );
            }
        }
    }
}
