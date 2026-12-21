//! `sugomi conventions [report flags]` and `sugomi conventions --help`.

use std::io::Write;
use std::path::Path;

use sugomi_core::findings::{FLAGS, Report};

use crate::check::{Project, check};
use crate::config::Conventions;

pub fn usage() -> String {
    format!("usage: sugomi conventions [--as-of <day>] {FLAGS} | sugomi conventions --help")
}

const HELP: &str = r#"sugomi conventions checks the conventions of the project that are not about imports, as
the "conventions" section of sugomi.json declares them:

  "conventions": {
    "skipDirs": { "prefixes": ["_"] },
    "ignore": ["**/build/**"],
    "rules": [
      { "type": "structure", "id": "entity-shape", "roots": "src/domain/*",
        "allowedSubfolders": ["calcs", "types"], "warnSubfolders": ["services"] },
      { "type": "presence", "roots": "packages/*", "require": ["package.json"] },
      { "type": "spec-pair", "roots": "src/domain/*", "subfolders": ["calcs"],
        "specMarkers": ["unit.spec"], "skipTypeOnly": true, "requireNonEmptySpec": true },
      { "type": "naming", "roots": "src/repositories/*", "dirPattern": "^(?<entity>\\w+)$",
        "filePattern": "^(?<action>[a-z-]+)\\.ts$",
        "mustExport": { "kind": ["function", "arrow"],
                        "name": "{{pascal(entity)}}{{pascal(action)}}Repository" } },
      { "type": "call-obligation", "roots": "src/http/**", "filePattern": "^(get|post)\\.ts$",
        "mustCall": { "symbol": "useCaseRoute", "importedFrom": "./use-case-route" } },
      { "type": "no-passthrough", "roots": "src/**" },
      { "type": "chokepoint", "roots": "src/**", "callee": ["process.env"],
        "onlyIn": "src/config" }
    ]
  }

A rule governs the directories its roots select: src/* is each folder of src, src/** is src
and every folder under it.

  structure        the folders (allowedSubfolders, subfolderPatterns, warnSubfolders) and the
                   files (filenamePatterns) a directory may hold; skipDirs leaves folders out
  presence         the files a directory must hold (require, requireAny) and may not (forbid)
  spec-pair        each source file of subfolders has a spec: <name>.<marker>.<ext>, beside
                   it or in specDirs
  naming           each file a filePattern matches exports the name mustExport makes of the
                   groups of filePattern and dirPattern, of a kind, with an annotation
  call-obligation  each file calls mustCall.symbol, imported from mustCall.importedFrom;
                   whenImporting narrows it to the files that import some files
  no-passthrough   no file only forwards another module (reexport, alias, wrapper)
  chokepoint       only the directories of onlyIn use callee or render renders

Every rule takes an id, a level (error, warn or off), a why and the decision it keeps, one of
the "decisions" of sugomi.json.

  --json            print the findings as JSON
  --github          print GitHub Actions annotations
  --summary         print the count of findings by rule
  --level <level>   show only the errors, or only the warnings
  --paths <glob>    show only the findings in these files
  --since <ref>     show only the findings in the files changed since a git ref
  --as-of <day>     count the deadlines of metadata from this day, YYYY-MM-DD, not today in UTC

The filters change what is shown, never the exit code: 0 without errors, 1 with them, 2 on an
error of the command."#;

/// Runs `sugomi conventions <args>` in `root` and returns its exit code.
pub fn run(args: &[String], root: &Path, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    if let [arg] = args
        && arg == "--help"
    {
        let _ = writeln!(out, "{HELP}\n\n{}", usage());
        return 0;
    }
    let parsed = crate::claims::as_of(args).ok();
    let Some((Some(mut report), day)) = parsed.map(|(args, day)| (Report::parse(&args), day))
    else {
        let _ = writeln!(err, "{}", usage());
        return 2;
    };
    let printed = Conventions::load(root).and_then(|mut conventions| {
        if let Some(day) = day {
            conventions.today = day;
        }
        let findings = check(&conventions, &Project::load(root, &conventions.ignore));
        report.rules = Some(conventions.rules.iter().map(|r| r.id.clone()).collect());
        report.print(root, &findings, out)
    });
    printed.unwrap_or_else(|error| {
        let _ = writeln!(err, "error: {error}");
        2
    })
}
