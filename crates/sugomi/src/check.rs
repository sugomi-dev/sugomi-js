//! `sugomi check [--file <path> [--stdin]]`: the rules of layers and conventions at once, over
//! the project or over one file, as it is on disk or as the text a write is about to leave.

use std::io::{Read, Write};
use std::path::Path;

use conventions::check::{Project, is_source, parent};
use sugomi_core::findings::{FLAGS, Finding, Report};
use sugomi_core::graph::Graph;

use crate::rules::Rules;

pub fn usage() -> String {
    format!(
        "usage: sugomi check [--file <path> [--stdin]] [--as-of <day>] {FLAGS} | sugomi check \
         --help"
    )
}

const HELP: &str = "sugomi check runs every rule of sugomi.json, layers and conventions alike, \
and prints their findings. With --file it checks one file (its imports, and the conventions of \
the folders that hold it), with --stdin as the text on stdin, before it is written: what an \
agent's pre-write hook asks.

  --file <path>  check this file only, from the root of the project
  --stdin        read the text of the file from stdin instead of from disk";

/// What checking one file found: its findings, and the specifiers it imports that point to no
/// file, which the layers rules could not see.
pub struct Checked {
    pub findings: Vec<Finding>,
    pub unresolved: Vec<String>,
}

/// Whether a finding about `at` (a file or a folder) is about `file`: the file itself, or a
/// folder that holds it.
pub fn concerns(at: &str, file: &str) -> bool {
    at == file || file.starts_with(&format!("{at}/"))
}

/// The findings of the rules about `file`, with `text` as its contents when given.
pub fn file(rules: &Rules, root: &Path, file: &str, text: Option<&str>) -> Result<Checked, String> {
    let mut checked = Checked {
        findings: Vec::new(),
        unresolved: Vec::new(),
    };
    if let Some(layers) = &rules.layers {
        let planted: Vec<(String, String)> = text
            .map(|text| (file.to_string(), text.to_string()))
            .into_iter()
            .collect();
        let graph = Graph::load_with(root, &planted);
        let findings = layers::check::check(&graph, layers)?;
        checked
            .findings
            .extend(findings.into_iter().filter(|f| f.file == file));
        if let Some(module) = graph.modules.get(file) {
            checked.unresolved = module.unresolved.clone();
        }
    }
    if let Some(conventions) = &rules.conventions {
        let mut project = Project::load(root, &conventions.ignore);
        let on_disk = std::fs::read_to_string(root.join(file)).ok();
        if let Some(text) = text.or(on_disk.as_deref()) {
            let facts = match is_source(file) {
                true => conventions::facts::analyze(text, &root.join(file)).unwrap_or_default(),
                false => Default::default(),
            };
            project.plant(file, facts);
        }
        let findings = conventions::check::check(conventions, &project);
        checked
            .findings
            .extend(findings.into_iter().filter(|f| concerns(&f.file, file)));
    }
    checked
        .findings
        .sort_by(|a, b| (&a.file, a.line, &a.rule).cmp(&(&b.file, b.line, &b.rule)));
    Ok(checked)
}

/// `path` from the root of the project: as written when relative, or under `root` when absolute.
pub fn relative(root: &Path, path: &str) -> Result<String, String> {
    let path = Path::new(path);
    // `/x` has a root without a drive on Windows: it is no path from the root of the project.
    let inside = match path.has_root() {
        false => Some(path.to_path_buf()),
        true => (path.strip_prefix(root).ok())
            .or_else(|| path.strip_prefix(dunce::canonicalize(root).ok()?).ok())
            .map(Path::to_path_buf),
    };
    let inside = inside.ok_or_else(|| format!("{} is outside the project", path.display()))?;
    let text = inside.to_string_lossy().replace('\\', "/");
    Ok(text.strip_prefix("./").unwrap_or(&text).to_string())
}

/// Runs `sugomi check <args>` in `root`, reading `--stdin` from `input`; its exit code.
pub fn run(
    args: &[String],
    root: &Path,
    input: &mut dyn Read,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    if args == ["--help"] {
        let _ = writeln!(out, "{HELP}\n\n{}", usage());
        return 0;
    }
    let (mut target, mut stdin, mut flags) = (None, false, Vec::new());
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--file" => target = args.next().cloned(),
            "--stdin" => stdin = true,
            _ => flags.push(arg.clone()),
        }
    }
    let Ok((flags, day)) = conventions::claims::as_of(&flags) else {
        let _ = writeln!(err, "{}", usage());
        return 2;
    };
    let (Some(mut report), false) = (Report::parse(&flags), stdin && target.is_none()) else {
        let _ = writeln!(err, "{}", usage());
        return 2;
    };
    let rules = Rules::load(root).map(|mut rules| {
        if let (Some(conventions), Some(day)) = (&mut rules.conventions, day) {
            conventions.today = day;
        }
        rules
    });
    let checked = rules.and_then(|rules| match &target {
        None => {
            // Over the whole project, an entry of the baseline no finding matches is gone.
            let mut ids: Vec<String> = rules.about().iter().map(|r| r.id.to_string()).collect();
            if rules.governance.is_some() {
                ids.push(crate::rules::GOVERNANCE.into());
            }
            report.rules = Some(ids);
            Ok(Checked {
                findings: rules.findings(root)?,
                unresolved: Vec::new(),
            })
        }
        Some(target) => {
            let target = relative(root, target)?;
            let mut text = String::new();
            if stdin {
                input
                    .read_to_string(&mut text)
                    .map_err(|e| format!("stdin: {e}"))?;
            }
            if stdin {
                report.planted = Some((target.clone(), text.clone()));
            }
            file(&rules, root, &target, stdin.then_some(text.as_str()))
        }
    });
    let printed = checked.and_then(|checked| {
        for specifier in &checked.unresolved {
            let _ = writeln!(
                err,
                "note: `{specifier}` did not resolve, so the layers rules did not see it"
            );
        }
        report.print(root, &checked.findings, out)
    });
    match printed {
        Ok(code) => code,
        Err(error) => {
            let _ = writeln!(err, "error: {error}");
            2
        }
    }
}

/// The folders that hold `file`, nearest first, up to the root (`.`).
pub fn ancestors(file: &str) -> Vec<&str> {
    let mut dirs = Vec::new();
    let mut dir = parent(file);
    loop {
        dirs.push(dir);
        if dir == "." {
            return dirs;
        }
        dir = parent(dir);
    }
}
