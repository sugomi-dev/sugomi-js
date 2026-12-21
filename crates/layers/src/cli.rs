//! `sugomi layers [report flags]` and `sugomi layers --help`.

use std::io::Write;
use std::path::Path;

use sugomi_core::findings::{FLAGS, Report};
use sugomi_core::graph::Graph;

use crate::check::check;
use crate::config::Layers;

pub fn usage() -> String {
    format!("usage: sugomi layers {FLAGS} | sugomi layers --help")
}

const HELP: &str = r#"sugomi layers finds the imports that go against the layers of the project, as the
"layers" section of sugomi.json declares them:

  "layers": {
    "order": [["controller", "queue"], "service", "repository", "domain", "utils"],
    "forbid": [
      { "id": "controller-uses-services", "from": "controller", "to": "repository",
        "why": "a controller goes through a service" },
      { "id": "domain-is-pure", "from": "domain", "packages": ["axios", "fs"] }
    ],
    "allow": [{ "id": "utils-alone", "from": "utils", "only": [], "packages": ["dayjs"] }],
    "reaching": [{ "id": "ui-not-db", "from": "ui", "to": "db" }],
    "cycles": [{ "id": "no-loops", "roots": "src" }],
    "ignore": ["**/__mocks__/**"]
  }

  order     the layers from the top down: a file imports the layers below its own, never one
            above; a list puts layers side by side, free to import each other. A layer is a
            folder, a file or a glob, and a file is in the most specific one that holds it.
            A file in no layer is not checked against the order.
  forbid    imports of files (to) or packages (packages, builtins as fs or node:fs) that the
            files of from may not make; exceptFrom and exceptTo leave files out
  allow     what alone the files of from may import: the files of only (and of from), and,
            when packages is given, those packages
  reaching  files that the files of from may not reach through other files, with the chain
  cycles    folders where no file may sit on an import loop
  ignore    files neither checked nor counted as imported

Every rule takes an id, a level (error, warn or off), a why and the decision it keeps, one of
the "decisions" of sugomi.json. Every import counts, an import of types only (import type, a
JSDoc import()) too, but in a rule with "includeTypeOnly": false.

  --json            print the findings as JSON
  --github          print GitHub Actions annotations
  --summary         print the count of findings by rule
  --level <level>   show only the errors, or only the warnings
  --paths <glob>    show only the findings in these files
  --since <ref>     show only the findings in the files changed since a git ref

The filters change what is shown, never the exit code: 0 without errors, 1 with them, 2 on an
error of the command."#;

/// Runs `sugomi layers <args>` in `root` and returns its exit code.
pub fn run(args: &[String], root: &Path, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    if let [arg] = args
        && arg == "--help"
    {
        let _ = writeln!(out, "{HELP}\n\n{}", usage());
        return 0;
    }
    let Some(mut report) = Report::parse(args) else {
        let _ = writeln!(err, "{}", usage());
        return 2;
    };
    let printed = Layers::load(root).and_then(|layers| {
        let findings = check(&Graph::load(root), &layers)?;
        report.rules = Some(layers.rules().into_iter().map(|r| r.id.clone()).collect());
        report.print(root, &findings, out)
    });
    printed.unwrap_or_else(|error| {
        let _ = writeln!(err, "error: {error}");
        2
    })
}
