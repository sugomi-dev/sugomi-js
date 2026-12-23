//! `sugomi check [--file <path> [--stdin]]`: the rules of layers and conventions at once, over
//! the project or over one file, as it is on disk or as the text a write is about to leave.

use std::io::{Read, Write};
use std::path::Path;

use conventions::check::{Project, is_source, parent};
use sugomi_core::findings::{FLAGS, Finding, Format, Report};
use sugomi_core::graph::Graph;

use crate::rules::Rules;

pub fn usage() -> String {
    format!(
        "usage: sugomi check [--file <path> [--stdin] | --html <file>] [--as-of <day>] {FLAGS} | \
         sugomi check --watch [--level error|warn] [--paths <glob>] [--since <ref>] | sugomi \
         check --help"
    )
}

const HELP: &str = "sugomi check runs every rule of sugomi.json, layers and conventions alike, \
and prints their findings. With --file it checks one file (its imports, the conventions of the \
folders that hold it, and the budgets its imports push a module over), with --stdin as the text on stdin, before it is written: what an \
agent's pre-write hook asks.

  --file <path>  check this file only, from the root of the project
  --stdin        read the text of the file from stdin instead of from disk
  --html <file>  also write the rules and their findings as a page for a human: no script, and
                 no contract (--json is)
  --watch        check the project, then again each time one of its files changes, printing
                 what the change finds anew (new:) and no longer finds (fixed:); it stops
                 when sugomi.json is gone, or with Ctrl-C";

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
    let planted: Vec<(String, String)> = text
        .map(|text| (file.to_string(), text.to_string()))
        .into_iter()
        .collect();
    let graph = (rules.layers.is_some() || rules.metrics.is_some())
        .then(|| Graph::load_with(root, &planted));
    if let (Some(budgets), Some(graph)) = (&rules.metrics, &graph) {
        // The coupling the file adds: the write against the project as it is, or the file on
        // disk against the project as it would be without the file's imports.
        let before = match text {
            Some(_) => Graph::load(root),
            None => Graph::load_with(root, &[(file.to_string(), String::new())]),
        };
        (checked.findings).extend(crate::metrics::grown(&before, graph, budgets));
    }
    if let (Some(layers), Some(graph)) = (&rules.layers, &graph) {
        let findings = layers::check::check(graph, layers)?;
        checked
            .findings
            .extend(findings.into_iter().filter(|f| f.file == file));
        if let Some(module) = graph.modules.get(file) {
            checked.unresolved = module.unresolved.keys().cloned().collect();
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
            .map(Path::to_path_buf)
            .or_else(|| {
                // Through a symbolic link (on macOS /var is /private/var), compared where the
                // links lead.
                let root = dunce::canonicalize(root).ok()?;
                let path = canonical(path)?;
                Some(path.strip_prefix(root).ok()?.to_path_buf())
            }),
    };
    let inside = inside.ok_or_else(|| format!("{} is outside the project", path.display()))?;
    let text = inside.to_string_lossy().replace('\\', "/");
    Ok(text.strip_prefix("./").unwrap_or(&text).to_string())
}

/// `path` with its symbolic links resolved, as far as it exists: a file not written yet is
/// resolved through its folders.
fn canonical(path: &Path) -> Option<std::path::PathBuf> {
    path.ancestors().find_map(|dir| {
        let real = dunce::canonicalize(dir).ok()?;
        let rest = path.strip_prefix(dir).ok()?;
        Some(match rest.as_os_str().is_empty() {
            true => real,
            false => real.join(rest),
        })
    })
}

/// How often a watch looks for a change of the files.
const WATCH_INTERVAL: std::time::Duration = std::time::Duration::from_millis(300);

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
    let (mut target, mut stdin, mut html, mut flags) = (None, false, None, Vec::new());
    // How many changes a watch checks before it stops, for a test: a watch is endless.
    let (mut watch, mut runs) = (false, Ok(None));
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--file" => target = args.next().cloned(),
            "--stdin" => stdin = true,
            "--html" => html = Some(args.next().cloned()),
            "--watch" => watch = true,
            "--watch-runs" => runs = args.next().map(|n| n.parse::<usize>()).transpose(),
            _ => flags.push(arg.clone()),
        }
    }
    let Ok((flags, day)) = conventions::claims::as_of(&flags) else {
        let _ = writeln!(err, "{}", usage());
        return 2;
    };
    let html = match html {
        Some(Some(file)) if target.is_none() => Some(file),
        None => None,
        _ => {
            let _ = writeln!(err, "{}", usage());
            return 2;
        }
    };
    let (Some(mut report), false) = (Report::parse(&flags), stdin && target.is_none()) else {
        let _ = writeln!(err, "{}", usage());
        return 2;
    };
    if watch || runs != Ok(None) {
        let alone = target.is_none() && html.is_none() && day.is_none();
        let (true, true, Ok(runs)) = (watch && alone, report.format == Format::Human, runs) else {
            let _ = writeln!(err, "{}", usage());
            return 2;
        };
        let mut changes = prunr::watch::Changes::new(root, WATCH_INTERVAL);
        return crate::watch::watch(root, &report, &mut changes, runs, out);
    }
    let rules = Rules::load(root).map(|mut rules| {
        if let (Some(conventions), Some(day)) = (&mut rules.conventions, day) {
            conventions.today = day;
        }
        rules
    });
    let checked = rules
        .as_ref()
        .map_err(Clone::clone)
        .and_then(|rules| match &target {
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
                file(rules, root, &target, stdin.then_some(text.as_str()))
            }
        });
    let printed = checked.and_then(|checked| {
        for specifier in &checked.unresolved {
            let _ = writeln!(
                err,
                "note: `{specifier}` did not resolve, so the layers rules did not see it"
            );
        }
        let code = report.print(root, &checked.findings, out)?;
        if let (Some(file), Ok(rules)) = (&html, &rules) {
            report.format = sugomi_core::findings::Format::Json;
            let mut json = Vec::new();
            report.print(root, &checked.findings, &mut json)?;
            let json = serde_json::from_slice(&json).expect("check prints JSON");
            let name = (dunce::canonicalize(root).ok())
                .and_then(|root| Some(root.file_name()?.to_string_lossy().to_string()))
                .unwrap_or(String::from("."));
            let page = crate::html::page(&name, &rules.about(), &json);
            std::fs::write(root.join(file), page).map_err(|e| format!("{file}: {e}"))?;
        }
        Ok(code)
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
