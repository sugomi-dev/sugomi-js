//! `prunr check [--json | --github] [--since <ref>]`, `prunr baseline`, `prunr init` and
//! `prunr lsp`.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::Path;

use crate::baseline;
use crate::checks::{Finding, check_with};
use crate::config::Config;
use crate::project::{FileId, Project};
use crate::report;

pub const USAGE: &str = "usage: sugomi dead [check] [--json | --github | --sarif | --codeclimate \
     | --markdown | --summary] [--production | --strict] [--since <ref>] [--workspace <dir>] \
     [--include <kinds>] [--exclude <kinds>] [--watch] \
     | sugomi dead fix [--dry-run] [--format] [--test-only] [--include <kinds>] [--exclude <kinds>] \
     | sugomi dead why <file | file:export | package> | sugomi dead baseline | sugomi dead init \
     | sugomi dead lsp";

/// How `prunr check` prints its findings.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Format {
    Human,
    Json,
    Github,
    Sarif,
    CodeClimate,
    Markdown,
    /// Counts by kind and by package (`--summary`).
    Summary,
}

/// The kinds of findings a command reports: `--include` (all when none) minus `--exclude`, both
/// comma-separated lists.
#[derive(Default)]
pub(crate) struct Kinds<'a> {
    include: Vec<&'a str>,
    exclude: Vec<&'a str>,
}

impl<'a> Kinds<'a> {
    /// Reads `--include` or `--exclude` and its value; `None` for any other argument, or when
    /// the value is missing.
    fn read(&mut self, arg: &str, args: &mut std::slice::Iter<&'a str>) -> Option<()> {
        let list = match arg {
            "--include" => &mut self.include,
            "--exclude" => &mut self.exclude,
            _ => return None,
        };
        list.extend(args.next()?.split(',').filter(|kind| !kind.is_empty()));
        Some(())
    }

    /// An error for the first kind that is not one.
    fn validate(&self) -> Result<(), String> {
        match self
            .include
            .iter()
            .chain(&self.exclude)
            .find(|k| !crate::checks::is_kind(k))
        {
            Some(kind) => Err(format!("unknown kind of finding `{kind}`")),
            None => Ok(()),
        }
    }

    fn picks(&self, kind: &str) -> bool {
        (self.include.is_empty() || self.include.contains(&kind)) && !self.exclude.contains(&kind)
    }

    /// Whether `--include` names `kind`, which turns on a kind that is off by default.
    fn names(&self, kind: &str) -> bool {
        self.include.contains(&kind)
    }
}

struct CheckOptions<'a> {
    format: Format,
    kinds: Kinds<'a>,
    /// Only report what goes to production (`--production`).
    production: bool,
    /// Hold each package to its own dependencies, in production (`--strict`).
    strict: bool,
    /// Only report findings that this git commit does not have.
    since: Option<&'a str>,
    /// Only report the findings of the package of the repository in this directory.
    workspace: Option<&'a str>,
    /// Check again after each change to the project's files (`--watch`).
    watch: bool,
}

/// The options of `prunr check`, or `None` when they are not valid.
fn check_options<'a>(args: &[&'a str]) -> Option<CheckOptions<'a>> {
    let mut options = CheckOptions {
        format: Format::Human,
        kinds: Kinds::default(),
        production: false,
        strict: false,
        since: None,
        workspace: None,
        watch: false,
    };
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let format = match *arg {
            "--json" => Format::Json,
            "--github" => Format::Github,
            "--sarif" => Format::Sarif,
            "--codeclimate" => Format::CodeClimate,
            "--markdown" => Format::Markdown,
            "--summary" => Format::Summary,
            "--workspace" => {
                options.workspace = Some(args.next()?);
                continue;
            }
            "--production" => {
                options.production = true;
                continue;
            }
            "--watch" => {
                options.watch = true;
                continue;
            }
            "--strict" => {
                options.strict = true;
                options.production = true;
                continue;
            }
            "--since" => {
                options.since = Some(args.next()?);
                continue;
            }
            arg => {
                options.kinds.read(arg, &mut args)?;
                continue;
            }
        };
        if options.format != Format::Human {
            return None;
        }
        options.format = format;
    }
    Some(options)
}

/// Runs the command in `root` and returns the exit code: 0 without errors, 1 with findings
/// that are errors, 2 when the check could not run.
pub fn run(args: &[String], root: &Path, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args.as_slice() {
        ["check", rest @ ..] if let Some(options) = check_options(rest) => match options.watch {
            true => {
                let changes = crate::watch::Changes::new(root, WATCH_INTERVAL);
                watch_command(root, &options, out, changes)
            }
            false => check_command(root, &options, out),
        },
        ["fix", rest @ ..] if let Some(options) = fix_options(rest) => {
            fix_command(root, &options, out)
        }
        ["baseline"] => baseline_command(root, out),
        ["why", target] => why_command(root, target, out),
        ["init"] => crate::init::init(root).map(|created| {
            let from = match &created.from {
                Some(from) => format!(" from {from}"),
                None => String::new(),
            };
            let _ = writeln!(out, "created {}{from}", crate::config::FILE_NAME);
            if !created.left_out.is_empty() {
                let left_out = created.left_out.join(", ");
                let _ = writeln!(out, "not translated (no equivalent in prunr): {left_out}");
            }
            0
        }),
        ["lsp"] => crate::lsp::run(root),
        _ => {
            let _ = writeln!(err, "{USAGE}");
            return 2;
        }
    };
    result.unwrap_or_else(|message| {
        let _ = writeln!(err, "error: {message}");
        2
    })
}

#[derive(Default)]
struct FixOptions<'a> {
    /// Say what it would fix, and change nothing (`--dry-run`).
    dry_run: bool,
    /// Run the project's formatter on the files it changed (`--format`).
    format: bool,
    /// Also remove what only tests use, and list the imports of the tests it breaks
    /// (`--test-only`).
    test_only: bool,
    kinds: Kinds<'a>,
}

/// The options of `prunr fix`, or `None` when they are not valid.
fn fix_options<'a>(args: &[&'a str]) -> Option<FixOptions<'a>> {
    let mut options = FixOptions::default();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match *arg {
            "--dry-run" => options.dry_run = true,
            "--format" => options.format = true,
            "--test-only" => options.test_only = true,
            arg => options.kinds.read(arg, &mut args)?,
        }
    }
    Some(options)
}

/// Whether a finding is reported: its kind is picked and not turned `off` in the rules (one
/// that is off by default must be turned on by them or named by `--include`), and
/// it is not only about files the `ignore` of `sugomi.json` matches.
fn reported<'a>(
    config: &'a Config,
    kinds: &'a Kinds,
    ignored: BTreeSet<crate::project::FileId>,
) -> impl Fn(&Finding) -> bool + 'a {
    move |finding| {
        let kind = finding.kind();
        let files = finding.files();
        let severity = config.rules.get(kind);
        let off_by_default = crate::checks::OFF_BY_DEFAULT.contains(&kind);
        kinds.picks(kind)
            && severity != Some(&crate::config::Severity::Off)
            && (!off_by_default || severity.is_some() || kinds.names(kind))
            && (files.is_empty() || !files.iter().all(|file| ignored.contains(*file)))
    }
}

/// Whether the findings fail the check: a stale baseline entry, or an error under the rules.
fn fails(diff: &baseline::Diff, config: &Config) -> bool {
    !diff.stale.is_empty()
        || diff
            .fresh
            .iter()
            .any(|f| !f.is_warning_under(&config.rules))
}

/// What a command reports in the project at `root`: its configuration, its graph and its
/// findings, with what the configuration turns off or ignores and what `kinds` leaves out
/// already removed, and the baseline the same way.
pub(crate) struct Analysis {
    pub config: Config,
    pub project: Project,
    pub production: BTreeSet<FileId>,
    pub tests: BTreeSet<FileId>,
    pub findings: Vec<Finding>,
    pub known: Vec<Finding>,
}

pub(crate) fn analysis(root: &Path, kinds: &Kinds, strict: bool) -> Result<Analysis, String> {
    let config = Config::load(root).map_err(|e| e.to_string())?;
    let (project, production, tests) = graph(root, &config)?;
    let mut findings = check_with(&project, &production, &tests, strict);
    let mut known = match &config.baseline {
        Some(path) => baseline::read(&root.join(path))?,
        None => Vec::new(),
    };
    {
        let keep = reported(&config, kinds, project.matching(&config.ignored_files())?);
        findings.retain(&keep);
        known.retain(&keep);
    }
    Ok(Analysis {
        config,
        project,
        production,
        tests,
        findings,
        known,
    })
}

fn check_command(root: &Path, options: &CheckOptions, out: &mut dyn Write) -> Result<u8, String> {
    options.kinds.validate()?;
    let Analysis {
        config,
        project,
        production,
        mut findings,
        mut known,
        ..
    } = analysis(root, &options.kinds, options.strict)?;
    if options.production {
        let keep = crate::checks::in_production(&project, &production);
        findings.retain(&keep);
        known.retain(&keep);
    }
    if let Some(dir) = options.workspace {
        let dir = match dir.trim_start_matches("./").trim_end_matches('/') {
            "." => "",
            dir => dir,
        };
        if !project.workspaces.iter().any(|w| w.dir == dir) {
            return Err(format!("unknown workspace `{dir}`"));
        }
        findings.retain(|finding| finding.workspace(&project) == dir);
        known.retain(|finding| finding.workspace(&project) == dir);
    }
    let mut diff = baseline::diff(findings, &known);
    if let Some(base) = options.since {
        let before = findings_at(root, base, &config, options.strict)?;
        diff.fresh.retain(|finding| !before.contains(finding));
    }
    let (fresh, stale, rules) = (&diff.fresh, &diff.stale, &config.rules);
    let text = match options.format {
        Format::Human => report::human(fresh, stale, rules),
        Format::Json => report::json(fresh, stale),
        Format::Github => report::github(fresh, stale, &project, rules),
        Format::Sarif => report::sarif(fresh, stale, &project, rules),
        Format::CodeClimate => report::codeclimate(fresh, stale, &project, rules),
        Format::Markdown => report::markdown(fresh, stale, &project, rules),
        Format::Summary => report::counts(fresh, stale, &project, rules),
    };
    let _ = out.write_all(text.as_bytes());
    Ok(u8::from(fails(&diff, &config)))
}

/// How many rounds `prunr fix` makes at most: removing code can leave more code unused.
const FIX_ROUNDS: usize = 10;

/// How often `prunr check --watch` looks at the project's files.
const WATCH_INTERVAL: std::time::Duration = std::time::Duration::from_millis(300);

/// `prunr check`, then again after each of the `changes`, the reports separated by a blank
/// line. An error (a `sugomi.json` being edited) is reported and the watch goes on.
fn watch_command(
    root: &Path,
    options: &CheckOptions,
    out: &mut dyn Write,
    changes: impl Iterator<Item = ()>,
) -> Result<u8, String> {
    watch_round(root, options, out);
    for () in changes {
        let _ = writeln!(out);
        watch_round(root, options, out);
    }
    Ok(0)
}

fn watch_round(root: &Path, options: &CheckOptions, out: &mut dyn Write) {
    if let Err(message) = check_command(root, options, out) {
        let _ = writeln!(out, "error: {message}");
    }
}

fn fix_command(root: &Path, options: &FixOptions, out: &mut dyn Write) -> Result<u8, String> {
    let (dry_run, kinds) = (options.dry_run, &options.kinds);
    kinds.validate()?;
    let formatter = match options.format {
        true => Some(
            crate::format::find(root)
                .ok_or("--format needs Biome or Prettier installed in node_modules".to_string())?,
        ),
        false => None,
    };
    let mut changed_files = BTreeSet::new();
    let config = Config::load(root).map_err(|e| e.to_string())?;
    let known = match &config.baseline {
        Some(path) => baseline::read(&root.join(path))?,
        None => Vec::new(),
    };
    let verb = if dry_run { "would fix" } else { "fixed" };
    let mut fixed_any = false;
    let mut broken = BTreeSet::new();
    for _ in 0..FIX_ROUNDS {
        let (project, mut findings) = analyze(root, &config, false)?;
        findings.retain(reported(
            &config,
            kinds,
            project.matching(&config.ignored_files())?,
        ));
        let fresh = baseline::diff(findings, &known).fresh;
        let plan = crate::fix::plan(&project, &fresh, options.test_only);
        if plan.fixed.is_empty() {
            break;
        }
        for finding in &plan.fixed {
            let _ = writeln!(out, "{verb} {}", report::line(finding));
        }
        if options.test_only {
            broken.extend(crate::fix::broken(&project, &plan));
        }
        if dry_run {
            review(out, "the imports they would lose", &broken);
            return Ok(0);
        }
        for file in &plan.delete {
            let path = root.join(file);
            changed(&path, std::fs::remove_file(&path))?;
        }
        for (file, text) in &plan.files {
            let path = root.join(file);
            changed(&path, std::fs::write(&path, text))?;
            changed_files.insert(file.to_string());
        }
        for (manifest, text) in &plan.manifests {
            let path = root.join(manifest);
            changed(&path, std::fs::write(&path, text))?;
            changed_files.insert(manifest.to_string());
        }
        fixed_any = true;
    }
    if let Some(formatter) = &formatter {
        let files: Vec<String> = changed_files
            .into_iter()
            .filter(|file| root.join(file).is_file())
            .collect();
        crate::format::run("node", formatter, root, &files)?;
    }
    review(out, "the imports they lost", &broken);
    if fixed_any {
        let _ = writeln!(out);
    }
    let (project, mut findings) = analyze(root, &config, false)?;
    let keep = reported(&config, kinds, project.matching(&config.ignored_files())?);
    findings.retain(&keep);
    let diff = baseline::diff(
        findings,
        &known.into_iter().filter(&keep).collect::<Vec<_>>(),
    );
    let text = report::human(&diff.fresh, &diff.stale, &config.rules);
    let _ = out.write_all(text.as_bytes());
    Ok(u8::from(fails(&diff, &config)))
}

/// The imports of tests that `prunr fix --test-only` breaks, for whoever reviews the fix.
fn review(out: &mut dyn Write, title: &str, broken: &BTreeSet<String>) {
    if broken.is_empty() {
        return;
    }
    let _ = writeln!(out, "\ntests to review, {title}:");
    for import in broken {
        let _ = writeln!(out, "  {import}");
    }
}

/// The result of changing the file at `path`, with the path in the error.
fn changed(path: &Path, result: std::io::Result<()>) -> Result<(), String> {
    result.map_err(|e| format!("{}: {e}", path.display()))
}

fn baseline_command(root: &Path, out: &mut dyn Write) -> Result<u8, String> {
    let config = Config::load(root).map_err(|e| e.to_string())?;
    let (project, mut findings) = analyze(root, &config, false)?;
    let kinds = Kinds::default();
    findings.retain(reported(
        &config,
        &kinds,
        project.matching(&config.ignored_files())?,
    ));
    let Some(path) = &config.baseline else {
        return Err(format!(
            "set baseline in {} to use sugomi dead baseline",
            crate::config::FILE_NAME
        ));
    };
    let count = baseline::write(&root.join(path), &findings, &config.rules)?;
    let _ = writeln!(out, "wrote {path}: {count} findings");
    Ok(0)
}

fn why_command(root: &Path, target: &str, out: &mut dyn Write) -> Result<u8, String> {
    let config = Config::load(root).map_err(|e| e.to_string())?;
    let (project, production, tests) = graph(root, &config)?;
    let target = target.trim_start_matches("./");
    let answer = crate::why::why(&project, &production, &tests, target)?;
    let _ = out.write_all(answer.as_bytes());
    Ok(0)
}

/// The project at `root`, with its production and test entries under `config`.
fn graph(
    root: &Path,
    config: &Config,
) -> Result<(Project, BTreeSet<FileId>, BTreeSet<FileId>), String> {
    let mut project = Project::load_with(root, &config.plugins).map_err(|e| e.to_string())?;
    project.ignore_packages(&config.dependencies.ignore);
    for (dir, workspace) in &config.workspaces {
        let dir = dir.trim_end_matches('/');
        if !project.ignore_packages_in(dir, &workspace.dependencies.ignore) {
            return Err(format!(
                "unknown workspace `{dir}` in {}",
                crate::config::FILE_NAME
            ));
        }
    }
    project.report_used_in_file = config.exports.report_used_in_file;
    project.test_support = project.matching(&config.test_support_files())?;
    let mut production = project.entries(&config.production_entries())?;
    production.extend(project.production_files.iter().cloned());
    // TypeScript reads the files that declare types for a module or the global scope by itself.
    let ambient = project.files.iter().filter(|(_, file)| file.facts.ambient);
    production.extend(ambient.map(|(id, _)| id.clone()));
    let mut tests = project.entries(&config.test_entries())?;
    tests.extend(project.test_files.iter().cloned());
    Ok((project, production, tests))
}

/// The project at `root` and its findings under `config`, `strict` or not.
fn analyze(root: &Path, config: &Config, strict: bool) -> Result<(Project, Vec<Finding>), String> {
    let (project, production, tests) = graph(root, config)?;
    let findings = check_with(&project, &production, &tests, strict);
    Ok((project, findings))
}

/// The findings the project at `root` had at the git commit `base`, under the same `config`.
/// The commit is checked out in a temporary worktree, which shares the project's
/// `node_modules`. A project that did not exist then had no findings.
fn findings_at(
    root: &Path,
    base: &str,
    config: &Config,
    strict: bool,
) -> Result<Vec<Finding>, String> {
    let toplevel = git(root, &["rev-parse", "--show-toplevel"])
        .map_err(|e| format!("--since needs a git repository: {e}"))?;
    let toplevel = sugomi_core::resolve::canonical(Path::new(toplevel.trim()));
    let relative = sugomi_core::resolve::canonical(root)
        .strip_prefix(&toplevel)
        .expect("the project is inside its repository")
        .to_path_buf();
    // One worktree per call: checks that run at the same time in one process share its id.
    static CHECKOUTS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let call = CHECKOUTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let worktree = std::env::temp_dir().join(format!("prunr-since-{}-{call}", std::process::id()));
    let checkout = worktree.to_string_lossy().to_string();
    git(
        &toplevel,
        &["worktree", "add", "--detach", "--quiet", &checkout, base],
    )
    .map_err(|e| format!("cannot check out {base}: {e}"))?;
    let project = worktree.join(relative);
    let modules = root.join("node_modules");
    #[cfg(unix)]
    if modules.is_dir() && project.is_dir() {
        let _ = std::os::unix::fs::symlink(&modules, project.join("node_modules"));
    }
    #[cfg(not(unix))]
    let _ = modules;
    let findings = if project.is_dir() {
        analyze(&project, config, strict).map(|(_, findings)| findings)
    } else {
        Ok(Vec::new())
    };
    let _ = git(&toplevel, &["worktree", "remove", "--force", &checkout]);
    findings
}

/// Runs git in `dir`: its output, or its error message.
fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let output = std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .map_err(|e| e.to_string())?;
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim().to_string();
    if output.status.success() {
        Ok(text(&output.stdout))
    } else {
        Err(text(&output.stderr))
    }
}
