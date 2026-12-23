//! The findings of the conventions in a project.

use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::LazyLock;

use rayon::prelude::*;
use regex::Regex;
use sugomi_core::findings::{Finding, Level};
use sugomi_core::graph::Graph;

use crate::config::{Check, Conventions, Files, Rule};
use crate::facts::{Facts, analyze};

const SOURCES: &[&str] = &["js", "jsx", "ts", "tsx", "mjs", "cjs", "mts", "cts"];

/// The files and folders of a project, and what is read of them, once.
pub struct Project {
    root: PathBuf,
    files: BTreeSet<String>,
    dirs: BTreeSet<String>,
    /// The facts read from disk, shared by the forks of a project.
    facts: Rc<RefCell<BTreeMap<String, Option<Rc<Facts>>>>>,
    graph: Rc<OnceCell<Graph>>,
    /// The facts of the files planted in this project alone.
    planted: BTreeMap<String, Rc<Facts>>,
    /// The text of the files planted in this project alone.
    texts: BTreeMap<String, String>,
}

/// The folder of `path`: `.` at the root.
pub fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or(".", |(parent, _)| parent)
}

/// The last name of `path`.
pub fn name(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, name)| name)
}

/// `name` in the folder `dir`.
pub fn join(dir: &str, name: &str) -> String {
    if dir == "." {
        name.to_string()
    } else {
        format!("{dir}/{name}")
    }
}

/// Whether `file` is JavaScript or TypeScript source, not a declaration.
pub fn is_source(file: &str) -> bool {
    let extension = name(file).rsplit_once('.').map(|(_, ext)| ext);
    extension.is_some_and(|ext| SOURCES.contains(&ext)) && !file.contains(".d.")
}

/// Whether `file` is an `index` that gathers a folder.
pub fn is_barrel(file: &str) -> bool {
    name(file)
        .split_once('.')
        .is_some_and(|(stem, _)| stem == "index")
}

/// The paths of `paths` under `dir`, every one for the root: sorted, they sit side by side.
fn under<'a>(paths: &'a BTreeSet<String>, dir: &str) -> Box<dyn Iterator<Item = &'a String> + 'a> {
    if dir == "." {
        return Box::new(paths.iter());
    }
    let prefix = format!("{dir}/");
    let from = prefix.clone();
    Box::new((paths.range::<String, _>(from..)).take_while(move |path| path.starts_with(&prefix)))
}

impl Project {
    /// The files of `root` that `ignore` does not hold, with their folders.
    pub fn load(root: &Path, ignore: &Files) -> Self {
        let files: BTreeSet<String> = sugomi_core::walk::files(root)
            .iter()
            .filter_map(|path| path.strip_prefix(root).ok())
            .map(|path| path.to_string_lossy().replace('\\', "/"))
            .filter(|file| !ignore.holds(file))
            .collect();
        let mut dirs = BTreeSet::from([".".to_string()]);
        for file in &files {
            let mut dir = parent(file);
            while dir != "." && dirs.insert(dir.to_string()) {
                dir = parent(dir);
            }
        }
        Self {
            root: root.to_path_buf(),
            files,
            dirs,
            facts: Default::default(),
            graph: Default::default(),
            planted: BTreeMap::new(),
            texts: BTreeMap::new(),
        }
    }

    /// The text of `file`, as planted or on disk.
    fn text(&self, file: &str) -> Option<String> {
        (self.texts.get(file).cloned())
            .or_else(|| std::fs::read_to_string(self.root.join(file)).ok())
    }

    fn child_dirs<'a>(&'a self, dir: &'a str) -> impl Iterator<Item = &'a String> {
        under(&self.dirs, dir).filter(move |d| *d != "." && parent(d) == dir)
    }

    fn child_files<'a>(&'a self, dir: &'a str) -> impl Iterator<Item = &'a String> {
        under(&self.files, dir).filter(move |f| parent(f) == dir)
    }

    /// The facts of `file`; none when it cannot be read or parsed.
    fn facts(&self, file: &str) -> Option<Rc<Facts>> {
        if let Some(facts) = self.planted.get(file) {
            return Some(facts.clone());
        }
        let mut cache = self.facts.borrow_mut();
        cache
            .entry(file.to_string())
            .or_insert_with(|| read(&self.root, file).map(Rc::new))
            .clone()
    }

    /// Reads the facts of `files` that are not read yet, side by side: parsing is most of the
    /// time of a check, and each file is parsed alone.
    fn read_facts<'a>(&self, files: impl IntoIterator<Item = &'a String>) {
        let unread: Vec<&String> = {
            let cache = self.facts.borrow();
            let unread = files.into_iter();
            unread
                .filter(|file| !self.planted.contains_key(*file) && !cache.contains_key(*file))
                .collect()
        };
        let root = &self.root;
        let read: Vec<(String, Option<Facts>)> = unread
            .par_iter()
            .map(|file| ((*file).clone(), read(root, file)))
            .collect();
        let mut cache = self.facts.borrow_mut();
        for (file, facts) in read {
            cache.insert(file, facts.map(Rc::new));
        }
    }

    fn graph(&self) -> &Graph {
        self.graph.get_or_init(|| Graph::load(&self.root))
    }

    /// The files a package.json points at: `main`, `module`, `types`, `exports`.
    fn entrypoints(&self) -> BTreeSet<String> {
        let mut entrypoints = BTreeSet::new();
        for manifest in self.files.iter().filter(|f| name(f) == "package.json") {
            let text = std::fs::read_to_string(self.root.join(manifest)).unwrap_or_default();
            let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else {
                continue;
            };
            let mut targets = Vec::new();
            for field in ["main", "module", "types", "typings", "exports"] {
                strings(&json[field], &mut targets);
            }
            for target in targets {
                entrypoints.insert(join(parent(manifest), target.trim_start_matches("./")));
            }
        }
        entrypoints
    }
}

fn strings(value: &serde_json::Value, found: &mut Vec<String>) {
    match value {
        serde_json::Value::String(text) => found.push(text.clone()),
        serde_json::Value::Object(map) => map.values().for_each(|v| strings(v, found)),
        serde_json::Value::Array(list) => list.iter().for_each(|v| strings(v, found)),
        _ => {}
    }
}

struct Report<'a> {
    rule: &'a Rule,
    findings: Vec<Finding>,
}

impl Report<'_> {
    fn add(&mut self, file: &str, line: Option<u32>, message: String) {
        self.at(self.rule.level, file, line, message);
    }

    fn at(&mut self, level: Level, file: &str, line: Option<u32>, message: String) {
        self.findings.push(Finding {
            rule: self.rule.id.clone(),
            level,
            file: file.to_string(),
            line,
            message,
            why: self.rule.why.clone(),
            decision: self.rule.decision.clone(),
            import: None,
        });
    }
}

/// The facts of `file` under `root`; none when it cannot be read or parsed.
fn read(root: &Path, file: &str) -> Option<Facts> {
    let path = root.join(file);
    let source = std::fs::read_to_string(&path).ok()?;
    analyze(&source, &path).ok()
}

/// Whether a rule of `check` reads what the files it judges declare, export or call.
fn reads_facts(check: &Check) -> bool {
    !matches!(
        check,
        Check::Structure { .. }
            | Check::Presence { .. }
            | Check::Pair { .. }
            | Check::Mirror { .. }
            | Check::Frozen
    )
}

/// The findings of `conventions` in `project`, by file.
pub fn check(conventions: &Conventions, project: &Project) -> Vec<Finding> {
    let rules = (conventions.rules.iter()).filter(|rule| rule.level != Level::Off);
    let read = rules
        .filter(|rule| reads_facts(&rule.check))
        .flat_map(|rule| {
            (project.dirs.iter())
                .filter(|dir| rule.roots.holds(dir))
                .flat_map(|dir| project.child_files(dir))
        });
    project.read_facts(read.filter(|file| is_source(file)).collect::<BTreeSet<_>>());
    let mut findings: Vec<Finding> = (conventions.rules.iter())
        .filter(|rule| rule.level != Level::Off)
        .flat_map(|rule| check_rule(conventions, rule, project))
        .collect();
    findings.sort_by(|a, b| (&a.file, a.line, &a.rule).cmp(&(&b.file, b.line, &b.rule)));
    findings
}

/// Whether the structure rules of `conventions` leave the directory `dir` out.
pub fn skipped(conventions: &Conventions, dir: &str) -> bool {
    let name = name(dir);
    (conventions.skip_prefixes.iter()).any(|prefix| name.starts_with(prefix.as_str()))
        || conventions.skip_globs.holds(dir)
}

/// The findings of one rule of `conventions` in `project`.
pub fn check_rule(conventions: &Conventions, rule: &Rule, project: &Project) -> Vec<Finding> {
    let skipped = |dir: &str| skipped(conventions, dir);
    {
        let mut report = Report {
            rule,
            findings: Vec::new(),
        };
        // A rule whatever imports narrow sees the files that import one of them, and the
        // directories holding such a file. An import that does not resolve imports nothing.
        let importing = |file: &str| {
            !rule.narrowed()
                || project.graph().modules.get(file).is_some_and(|module| {
                    module.imports.keys().any(|t| rule.when_importing.holds(t))
                        || (module.packages.iter())
                            .any(|p| rule.when_importing_packages.contains(p))
                })
        };
        let about_dirs = matches!(rule.check, Check::Structure { .. } | Check::Presence { .. });
        let holding = |dir: &str| under(&project.files, dir).any(|f| importing(f));
        let dirs = (project.dirs.iter())
            .filter(|dir| rule.roots.holds(dir))
            .filter(|dir| !about_dirs || !rule.narrowed() || holding(dir));
        // The files the package.json files point at, read once for every directory.
        let entrypoints = match &rule.check {
            Check::NoPassthrough {
                allow_package_entrypoints: true,
                ..
            } => project.entrypoints(),
            _ => BTreeSet::new(),
        };
        for dir in dirs {
            match &rule.check {
                Check::Structure { .. } if skipped(dir) => {}
                Check::Structure {
                    allowed,
                    warn,
                    subfolder_patterns,
                    filename_patterns,
                } => {
                    for child in project.child_dirs(dir).filter(|child| !skipped(child)) {
                        let child_name = name(child);
                        let listed = |list: &[String]| list.iter().any(|n| n == child_name);
                        if listed(warn) {
                            let message = "is a subfolder only tolerated here".to_string();
                            report.at(Level::Warn, child, None, message);
                            continue;
                        }
                        let patterned = subfolder_patterns.iter().any(|p| p.is_match(child_name));
                        let free = allowed.is_none() && subfolder_patterns.is_empty();
                        if !(free || patterned || allowed.as_deref().is_some_and(listed)) {
                            let mut expected: Vec<String> =
                                allowed.iter().flatten().cloned().collect();
                            expected.extend(subfolder_patterns.iter().map(|p| format!("/{p}/")));
                            let expected = match expected.is_empty() {
                                true => "none".to_string(),
                                false => expected.join(", "),
                            };
                            let message =
                                format!("is not a subfolder {dir} may hold: expected {expected}");
                            report.add(child, None, message);
                        }
                    }
                    if let Some(patterns) = filename_patterns {
                        for file in project.child_files(dir) {
                            if !patterns.iter().any(|p| p.is_match(name(file))) {
                                let message = format!("is not a file name {dir} may hold");
                                report.add(file, None, message);
                            }
                        }
                    }
                }
                Check::Presence {
                    require,
                    require_any,
                    forbid,
                } => {
                    let held: BTreeSet<&str> = project.child_files(dir).map(|f| name(f)).collect();
                    for required in require.iter().filter(|r| !held.contains(r.as_str())) {
                        report.add(dir, None, format!("misses {required}"));
                    }
                    for pattern in require_any {
                        if !held.iter().any(|file| pattern.is_match(file)) {
                            report.add(dir, None, format!("has no file matching /{pattern}/"));
                        }
                    }
                    for forbidden in forbid.iter().filter(|f| held.contains(f.as_str())) {
                        report.add(&join(dir, forbidden), None, "may not be here".into());
                    }
                }
                Check::SpecPair {
                    subfolders,
                    markers,
                    spec_dirs,
                    skip_type_only,
                    non_empty,
                    ignore,
                } => {
                    let units: BTreeSet<&String> = subfolders
                        .iter()
                        .flat_map(|sub| -> Box<dyn Iterator<Item = &String>> {
                            if sub == "." {
                                return Box::new(project.child_files(dir));
                            }
                            let sub = join(dir, sub.trim_end_matches('/'));
                            Box::new(under(&project.files, &sub).collect::<Vec<_>>().into_iter())
                        })
                        .collect();
                    for file in units {
                        let is_unit = is_source(file)
                            && !is_barrel(file)
                            && spec_of(file, markers).is_none()
                            && !ignore.holds(file);
                        if !is_unit
                            || (*skip_type_only
                                && project.facts(file).is_some_and(|f| f.type_only()))
                        {
                            continue;
                        }
                        let (stem, extension) = name(file)
                            .rsplit_once('.')
                            .expect("a source has an extension");
                        let places = std::iter::once(parent(file).to_string())
                            .chain(spec_dirs.iter().map(|d| join(parent(file), d)));
                        let spec = places
                            .flat_map(|place| project.child_files_owned(&place).into_iter())
                            .find(|candidate| spec_of(candidate, markers).as_deref() == Some(stem));
                        match spec {
                            None => {
                                let expected = format!("{stem}.{}.{extension}", markers[0]);
                                report.add(file, None, format!("has no spec: expected {expected}"));
                            }
                            Some(spec)
                                if *non_empty
                                    && !project.facts(&spec).is_some_and(|f| f.tests()) =>
                            {
                                report.add(
                                    file,
                                    None,
                                    format!("has a spec with no it() or test(): {spec}"),
                                );
                            }
                            Some(_) => {}
                        }
                    }
                }
                Check::Naming {
                    file_pattern,
                    dir_pattern,
                    kinds,
                    name: template,
                    annotations,
                    ignore,
                } => {
                    let dir_groups = match dir_pattern {
                        None => Some(BTreeMap::new()),
                        Some(pattern) => groups(pattern, name(dir)),
                    };
                    let Some(dir_groups) = dir_groups else {
                        continue;
                    };
                    for file in project.child_files(dir) {
                        if !is_source(file) || is_barrel(file) || ignore.holds(file) {
                            continue;
                        }
                        let Some(mut values) = groups(file_pattern, name(file)) else {
                            continue;
                        };
                        values.extend(dir_groups.clone());
                        let wanted = render(template, &values);
                        let Some(facts) = project.facts(file) else {
                            continue;
                        };
                        let Some(export) = facts.exports.iter().find(|e| e.name == wanted) else {
                            report.add(file, None, format!("exports no {wanted}"));
                            continue;
                        };
                        let any = kinds
                            .iter()
                            .any(|k| k == "any" || export.tags.contains(k.as_str()));
                        if !any {
                            let tags: Vec<&str> = export.tags.iter().copied().collect();
                            let message = format!(
                                "exports {wanted} as {}, not {}",
                                tags.join(" "),
                                kinds.join(" or ")
                            );
                            report.add(file, None, message);
                            continue;
                        }
                        if let Some(annotations) = annotations {
                            let wanted_types: Vec<String> = annotations
                                .iter()
                                .map(|a| render(a, &values).split_whitespace().collect())
                                .collect();
                            if !export.annotations.iter().any(|a| wanted_types.contains(a)) {
                                let message = format!(
                                    "exports {wanted} without the annotation {}",
                                    wanted_types.join(" or ")
                                );
                                report.add(file, None, message);
                            }
                        }
                    }
                }
                Check::CallObligation {
                    file_pattern,
                    symbol,
                    imported_from,
                    except,
                } => {
                    for file in project.child_files(dir) {
                        if !is_source(file)
                            || !file_pattern.as_ref().is_none_or(|p| p.is_match(name(file)))
                            || except.holds(file)
                        {
                            continue;
                        }
                        let Some(facts) = project.facts(file) else {
                            continue;
                        };
                        let first = symbol.split('.').next().unwrap_or_default();
                        if let Some(from) = imported_from
                            && facts.imports.get(first) != Some(from)
                        {
                            report.add(file, None, format!("does not import {first} from {from}"));
                        } else if !facts.calls.contains_key(symbol) {
                            report.add(file, None, format!("never calls {symbol}"));
                        }
                    }
                }
                Check::NoPassthrough {
                    forms,
                    allow_partial,
                    allow_package_entrypoints,
                    except,
                } => {
                    for file in project.child_files(dir) {
                        // A barrel is the entry of its folder, as the file a package.json
                        // points at is the entry of its package: forwarding is its job.
                        let entry = *allow_package_entrypoints
                            && (entrypoints.contains(file) || is_barrel(file));
                        if !is_source(file) || except.holds(file) || entry {
                            continue;
                        }
                        let Some(facts) = project.facts(file) else {
                            continue;
                        };
                        let forwards: Vec<String> = facts
                            .exports
                            .iter()
                            .filter_map(|e| {
                                let form = e.forward.filter(|f| forms.iter().any(|w| w == f))?;
                                Some(format!("{} ({form})", e.name))
                            })
                            .collect();
                        if forwards.is_empty() {
                            continue;
                        }
                        if !allow_partial {
                            report.add(file, None, format!("forwards {}", forwards.join(", ")));
                        } else if forwards.len() == facts.exports.len() {
                            report.add(
                                file,
                                None,
                                format!("only forwards: {}", forwards.join(", ")),
                            );
                        }
                    }
                }
                // Answered after the directories, once for the whole project.
                Check::CallMatchesExport { .. } => {}
                Check::Pair { .. } | Check::Mirror { .. } => {
                    for file in project.child_files(dir) {
                        let Some(companion) = companion(rule, file) else {
                            continue;
                        };
                        if !project.files.contains(&companion) && !project.dirs.contains(&companion)
                        {
                            let what = match rule.check {
                                Check::Pair { .. } => "companion",
                                _ => "counterpart",
                            };
                            report.add(file, None, format!("has no {what} {companion}"));
                        }
                    }
                }
                Check::Frontmatter {
                    file_pattern,
                    claims,
                } => {
                    for file in project.child_files(dir) {
                        if !file_pattern.is_match(name(file)) {
                            continue;
                        }
                        let text = project.text(file).unwrap_or_default();
                        match crate::claims::frontmatter(&text) {
                            Ok(Some(declared)) => {
                                for (line, message) in
                                    crate::claims::judge(claims, &declared, name(dir))
                                {
                                    report.add(file, line, message);
                                }
                            }
                            Ok(None) => report.add(file, None, "has no frontmatter".into()),
                            Err(why) => {
                                let message = format!("has a frontmatter that is not YAML: {why}");
                                report.add(file, None, message);
                            }
                        }
                    }
                }
                Check::Metadata { claims, deadline } => {
                    let today = crate::claims::day(&conventions.today);
                    for file in project.child_files(dir).filter(|f| is_source(f)) {
                        let text = project.text(file).unwrap_or_default();
                        let (declared, below) = crate::claims::header(&text);
                        for (line, message) in crate::claims::judge(claims, &declared, name(dir)) {
                            report.add(file, line, message);
                        }
                        let asked = (claims.require.iter())
                            .chain(claims.one_of.keys())
                            .chain(claims.equals.keys())
                            .chain(deadline);
                        let asked: BTreeSet<&String> = asked.collect();
                        for claim in below.iter().filter(|c| asked.contains(&c.key)) {
                            let message = format!(
                                "declares `{}` below the first statement, where it is not read",
                                claim.key
                            );
                            report.add(file, Some(claim.line), message);
                        }
                        for claim in declared.iter().filter(|c| deadline.contains(&c.key)) {
                            let (key, value) = (&claim.key, &claim.value);
                            match (crate::claims::day(value), today) {
                                (None, _) => report.add(
                                    file,
                                    Some(claim.line),
                                    format!(
                                        "declares `{key}` as `{value}`, not a day as YYYY-MM-DD"
                                    ),
                                ),
                                (Some(due), Some(today)) if due < today => report.add(
                                    file,
                                    Some(claim.line),
                                    format!("`{key}` was `{value}`, {} days ago", today - due),
                                ),
                                _ => {}
                            }
                        }
                    }
                }
                Check::ExportShape {
                    forbid_default,
                    max_exports,
                    must_return,
                } => {
                    for file in project.child_files(dir).filter(|f| is_source(f)) {
                        let Some(facts) = project.facts(file) else {
                            continue;
                        };
                        let named_default = facts.exports.iter().any(|e| e.name == "default");
                        if *forbid_default && (facts.default.is_some() || named_default) {
                            report.add(file, facts.default, "exports a default".into());
                        }
                        let runtime = (facts.exports.iter())
                            .filter(|e| !e.tags.iter().all(|t| ["type", "interface"].contains(t)))
                            .count()
                            + usize::from(facts.default.is_some());
                        if let Some(max) = max_exports
                            && runtime > *max
                        {
                            let message =
                                format!("exports {runtime} runtime names, more than {max}");
                            report.add(file, None, message);
                        }
                        if must_return.is_empty() {
                            continue;
                        }
                        for export in facts.exports.iter().filter(|e| e.callable) {
                            let wanted = || {
                                let list: Vec<String> =
                                    must_return.iter().map(|p| format!("/{p}/")).collect();
                                list.join(" or ")
                            };
                            match &export.returns {
                                None => report.add(
                                    file,
                                    None,
                                    format!(
                                        "exports {} with no return type: expected {}",
                                        export.name,
                                        wanted()
                                    ),
                                ),
                                Some(returns)
                                    if !must_return.iter().any(|p| p.is_match(returns)) =>
                                {
                                    report.add(
                                        file,
                                        None,
                                        format!(
                                            "exports {} returning {returns}, not {}",
                                            export.name,
                                            wanted()
                                        ),
                                    );
                                }
                                Some(_) => {}
                            }
                        }
                    }
                }
                Check::Frozen => {
                    for file in project.child_files(dir) {
                        report.add(file, None, "is new in a frozen directory".into());
                    }
                }
                Check::Chokepoint {
                    file_pattern,
                    callee,
                    renders,
                    imported_from,
                    only_in,
                } => {
                    for file in project.child_files(dir) {
                        if !is_source(file)
                            || !file_pattern.as_ref().is_none_or(|p| p.is_match(name(file)))
                            || only_in.holds(parent(file))
                        {
                            continue;
                        }
                        let Some(facts) = project.facts(file) else {
                            continue;
                        };
                        for capability in callee {
                            let first = capability.trim_start_matches("new ").split('.').next();
                            if let Some(from) = imported_from
                                && facts.imports.get(first.unwrap_or_default()) != Some(from)
                            {
                                continue;
                            }
                            let used =
                                facts.calls.iter().chain(&facts.reads).filter(|(name, _)| {
                                    *name == capability
                                        || name
                                            .strip_prefix(capability.as_str())
                                            .is_some_and(|r| r.starts_with('.'))
                                });
                            if let Some((used, line)) = used.min_by_key(|(_, line)| **line) {
                                report.add(file, Some(*line), format!("uses {used}"));
                            }
                        }
                        for element in renders {
                            if let Some(line) = facts.renders.get(element) {
                                report.add(file, Some(*line), format!("renders <{element}>"));
                            }
                        }
                    }
                }
            }
        }
        if let Check::CallMatchesExport {
            callee,
            argument,
            declared_in,
            report_uncalled,
        } = &rule.check
        {
            // Neither half lives in one directory.
            let held = |file: &&String| rule.roots.holds(parent(file)) && is_source(file);
            let mut calls = Vec::new();
            for file in project.files.iter().filter(held) {
                for (called, args, line) in project.facts(file).iter().flat_map(|f| &f.named) {
                    if let (true, Some(Some(name))) = (called == callee, args.get(*argument)) {
                        calls.push((file.clone(), *line, name.clone()));
                    }
                }
            }
            let mut declared: BTreeMap<String, String> = BTreeMap::new();
            let declaring = (project.files.iter()).filter(|f| declared_in.holds(f) && is_source(f));
            for file in declaring {
                for export in project.facts(file).iter().flat_map(|f| &f.exports) {
                    declared.entry(export.name.clone()).or_insert(file.clone());
                }
            }
            for (file, line, name) in &calls {
                if !declared.contains_key(name) {
                    let message = format!("calls {callee}(\"{name}\"), which nothing exports");
                    report.add(file, Some(*line), message);
                }
            }
            if *report_uncalled {
                for (name, file) in &declared {
                    if !calls.iter().any(|(_, _, called)| called == name) {
                        report.add(
                            file,
                            None,
                            format!("exports {name}, which no {callee} calls"),
                        );
                    }
                }
            }
        }
        if !about_dirs {
            report.findings.retain(|finding| importing(&finding.file));
        }
        report.findings
    }
}

impl Project {
    /// The directories of the project, `.` first.
    pub fn dirs(&self) -> &BTreeSet<String> {
        &self.dirs
    }

    /// The files of the project.
    pub fn files(&self) -> &BTreeSet<String> {
        &self.files
    }

    /// The files directly in `dir`.
    pub fn files_in(&self, dir: &str) -> Vec<String> {
        self.child_files_owned(dir)
    }

    /// A copy to plant in, which shares what this one read from disk: the facts of its files,
    /// and its graph.
    pub fn fork(&self) -> Self {
        Self {
            root: self.root.clone(),
            files: self.files.clone(),
            dirs: self.dirs.clone(),
            facts: self.facts.clone(),
            graph: self.graph.clone(),
            planted: self.planted.clone(),
            texts: self.texts.clone(),
        }
    }

    /// Adds `file`, whose facts are `facts`, as if it were written.
    pub fn plant(&mut self, file: &str, facts: Facts) {
        self.files.insert(file.to_string());
        let mut dir = parent(file);
        while dir != "." && self.dirs.insert(dir.to_string()) {
            dir = parent(dir);
        }
        self.planted.insert(file.to_string(), Rc::new(facts));
    }

    /// Adds `file`, whose text is `text`, as if it were written: for the rules that read the
    /// text rather than the facts.
    pub fn plant_text(&mut self, file: &str, text: &str) {
        self.plant(file, Facts::default());
        self.texts.insert(file.to_string(), text.to_string());
    }

    /// Takes `file` away, as if it were deleted.
    pub fn remove(&mut self, file: &str) {
        self.files.remove(file);
    }

    fn child_files_owned(&self, dir: &str) -> Vec<String> {
        self.child_files(dir).cloned().collect()
    }
}

/// The companion a pair or a mirror rule asks of `file`, or `None` when it asks none.
pub fn companion(rule: &Rule, file: &str) -> Option<String> {
    let dir = parent(file);
    match &rule.check {
        Check::Pair { ignore, .. } | Check::Mirror { ignore, .. } if ignore.holds(file) => None,
        Check::Pair {
            file_pattern,
            must_exist,
            ..
        } if file_pattern.is_match(name(file)) => {
            // A companion above the root of the project puts the file outside the rule.
            normal(&join(dir, must_exist))
        }
        Check::Mirror {
            file_pattern,
            must_exist,
            ..
        } => {
            let mut values = groups(file_pattern, name(file))?;
            values.insert("dirname".into(), name(dir).to_string());
            values.insert("subpath".into(), rule.roots.subpath(dir));
            normal(&render(must_exist, &values))
        }
        _ => None,
    }
}

/// `path` without `.` and `..`, or `None` when it climbs above the root.
fn normal(path: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// The stem of the unit `file` is a spec of, by one of `markers`: `a` for `a.unit.spec.ts`.
fn spec_of(file: &str, markers: &[String]) -> Option<String> {
    let (stem, extension) = name(file).rsplit_once('.')?;
    if !SOURCES.contains(&extension) {
        return None;
    }
    markers.iter().find_map(|marker| {
        if stem == marker {
            return Some(String::new());
        }
        stem.strip_suffix(marker.as_str())?
            .strip_suffix('.')
            .map(str::to_string)
    })
}

/// The named groups `pattern` captures in `text`, or `None` when it does not match.
fn groups(pattern: &Regex, text: &str) -> Option<BTreeMap<String, String>> {
    let captures = pattern.captures(text)?;
    Some(
        pattern
            .capture_names()
            .flatten()
            .filter_map(|group| {
                Some((
                    group.to_string(),
                    captures.name(group)?.as_str().to_string(),
                ))
            })
            .collect(),
    )
}

/// The words of a name: `fetch-by-id` and `FetchById` are `fetch`, `by`, `id`.
fn words(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    for part in text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|p| !p.is_empty())
    {
        let chars: Vec<char> = part.chars().collect();
        let mut word = String::new();
        for (i, &c) in chars.iter().enumerate() {
            let next_lower = chars.get(i + 1).is_some_and(|n| n.is_lowercase());
            let previous = i.checked_sub(1).map(|p| chars[p]);
            let boundary = c.is_uppercase()
                && previous.is_some_and(|p| {
                    p.is_lowercase() || p.is_numeric() || (p.is_uppercase() && next_lower)
                });
            if boundary && !word.is_empty() {
                words.push(std::mem::take(&mut word));
            }
            word.push(c);
        }
        words.push(word);
    }
    words
}

fn capitalized(word: &str) -> String {
    let lower = word.to_lowercase();
    let mut chars = lower.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// `value` in the case `case`.
pub fn transform(case: &str, value: &str) -> String {
    let words = words(value);
    let lower: Vec<String> = words.iter().map(|w| w.to_lowercase()).collect();
    match case {
        "pascal" => words.iter().map(|w| capitalized(w)).collect(),
        "camel" => words
            .iter()
            .enumerate()
            .map(|(i, w)| {
                if i == 0 {
                    w.to_lowercase()
                } else {
                    capitalized(w)
                }
            })
            .collect(),
        "kebab" => lower.join("-"),
        "snake" => lower.join("_"),
        "constant" => lower.join("_").to_uppercase(),
        "upper" => value.to_uppercase(),
        "lower" => value.to_lowercase(),
        _ => value.to_string(),
    }
}

/// The template's `{{group}}` and `{{case(group)}}`, filled with `values`.
pub fn render(template: &str, values: &BTreeMap<String, String>) -> String {
    // Compiled once: a template is rendered for every file a naming rule judges.
    static PLACEHOLDER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\{\{\s*(?:(\w+)\(\s*(\w+)\s*\)|(\w+))\s*\}\}").expect("a valid regex")
    });
    PLACEHOLDER
        .replace_all(template, |captures: &regex::Captures| {
            let case = captures.get(1).map_or("raw", |c| c.as_str());
            let group = captures
                .get(2)
                .or(captures.get(3))
                .expect("a group")
                .as_str();
            transform(case, values.get(group).map_or("", String::as_str))
        })
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn under_holds_the_paths_of_a_folder_and_not_of_its_namesakes() {
        let paths: BTreeSet<String> = ["a.ts", "ab/x.ts", "a/b/c.ts", "a/d.ts", "b.ts"]
            .into_iter()
            .map(String::from)
            .collect();
        let under = |dir| under(&paths, dir).map(String::as_str).collect::<Vec<_>>();
        assert_eq!(under("a"), ["a/b/c.ts", "a/d.ts"]);
        assert_eq!(
            under("."),
            ["a.ts", "a/b/c.ts", "a/d.ts", "ab/x.ts", "b.ts"]
        );
        assert!(under("c").is_empty());
    }

    #[test]
    fn paths_split_into_folder_and_name() {
        assert_eq!((parent("a/b/c.ts"), name("a/b/c.ts")), ("a/b", "c.ts"));
        assert_eq!((parent("c.ts"), name("c.ts")), (".", "c.ts"));
        assert_eq!(
            (join(".", "a"), join("x", "a")),
            ("a".to_string(), "x/a".to_string())
        );
        assert!(
            is_source("a/b.tsx")
                && !is_source("a/b.d.ts")
                && !is_source("README.md")
                && !is_source("Makefile")
        );
    }

    #[test]
    fn a_spec_names_its_unit_by_a_marker() {
        let markers = ["spec".to_string(), "unit.spec".to_string()];
        assert_eq!(spec_of("a/user.spec.ts", &markers), Some("user".into()));
        assert_eq!(
            spec_of("user.unit.spec.tsx", &markers[1..]),
            Some("user".into())
        );
        assert_eq!(spec_of("spec.js", &markers), Some(String::new()));
        assert_eq!(spec_of("user.spec.helper.ts", &markers), None);
        assert_eq!(spec_of("user.ts", &markers), None);
        assert_eq!(spec_of("userspec.ts", &markers), None);
        assert_eq!(spec_of("user.spec.md", &markers), None);
        assert_eq!(spec_of("spec", &markers), None);
    }

    #[test]
    fn names_change_case_word_by_word() {
        for (case, expected) in [
            ("pascal", "FetchByIdHttpServer2"),
            ("camel", "fetchByIdHttpServer2"),
            ("kebab", "fetch-by-id-http-server2"),
            ("snake", "fetch_by_id_http_server2"),
            ("constant", "FETCH_BY_ID_HTTP_SERVER2"),
            ("upper", "FETCH-BY-IDHTTPSERVER2"),
            ("lower", "fetch-by-idhttpserver2"),
            ("raw", "fetch-by-IdHTTPServer2"),
        ] {
            assert_eq!(
                transform(case, "fetch-by-IdHTTPServer2"),
                expected,
                "{case}"
            );
        }
        assert_eq!(transform("pascal", "consumerUnit"), "ConsumerUnit");
        assert_eq!(transform("pascal", "v2Api"), "V2Api");
        assert_eq!(transform("pascal", ""), "");
    }

    #[test]
    fn a_template_is_filled_with_the_groups() {
        let values = BTreeMap::from([
            ("entity".to_string(), "Order".to_string()),
            ("action".to_string(), "fetch-by-id".to_string()),
        ]);
        assert_eq!(
            render(
                "{{pascal(entity)}}{{ pascal( action ) }}Repository{{action}}{{missing}}",
                &values
            ),
            "OrderFetchByIdRepositoryfetch-by-id"
        );
    }
}
