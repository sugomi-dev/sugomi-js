//! `sugomi doctor [--strict] [--verify]`: whether the config of the project means what its
//! author thinks; and with `--verify`, whether each rule fires on a violation planted for it.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::Path;

use conventions::check::{Project, check_rule, parent};
use conventions::config::{Check, Conventions, Files, Scope};
use conventions::facts::{Export, Facts};
use layers::config::{Captured, Layers, Pattern, captured};
use sugomi_core::findings::Level;
use sugomi_core::graph::{Graph, Module};

use crate::rules::Rules;

pub const USAGE: &str = "usage: sugomi doctor [--strict] [--verify] | sugomi doctor --help";

const HELP: &str =
    "sugomi doctor checks that the config of sugomi.json means what you think: rules \
whose scope matches nothing, exceptions that except nothing, decisions no rule keeps, and the \
rules without a why once some have one.

  --strict  fail on warnings too
  --verify  plant a violation of each rule, in memory, and say whether the rule fires on it

Exit code: 2 with an error (or a rule that fires on nothing, with --verify), 1 with a warning \
under --strict, 0 otherwise.";

/// A problem of the config.
struct Problem {
    level: Level,
    subject: String,
    code: &'static str,
    message: String,
}

/// Runs `sugomi doctor <args>` in `root` and returns its exit code.
pub fn run(args: &[String], root: &Path, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let (mut strict, mut verify) = (false, false);
    for arg in args {
        match arg.as_str() {
            "--strict" => strict = true,
            "--verify" => verify = true,
            "--help" if args.len() == 1 => {
                let _ = writeln!(out, "{HELP}\n\n{USAGE}");
                return 0;
            }
            _ => {
                let _ = writeln!(err, "{USAGE}");
                return 2;
            }
        }
    }
    let rules = match Rules::load(root) {
        Ok(rules) => rules,
        Err(error) => {
            let _ = writeln!(err, "error: {error}");
            return 2;
        }
    };
    if verify {
        return verified(&rules, root, out);
    }
    let problems = diagnose(&rules, root);
    for problem in &problems {
        let level = if problem.level == Level::Error {
            "error"
        } else {
            "warning"
        };
        let _ = writeln!(
            out,
            "{level} {} [{}] {}",
            problem.subject, problem.code, problem.message
        );
    }
    let errors = problems.iter().any(|p| p.level == Level::Error);
    match problems.len() {
        0 => {
            let _ = writeln!(out, "The config is healthy.");
        }
        1 => {
            let _ = writeln!(out, "\n1 problem");
        }
        n => {
            let _ = writeln!(out, "\n{n} problems");
        }
    }
    match (errors, strict && !problems.is_empty()) {
        (true, _) => 2,
        (false, true) => 1,
        (false, false) => 0,
    }
}

fn sources(graph: &Graph, layers: &Layers) -> Vec<String> {
    let ignored = |file: &String| layers.ignore.iter().any(|p| p.holds(file));
    graph
        .modules
        .keys()
        .filter(|f| !ignored(f))
        .cloned()
        .collect()
}

fn unheld<'a>(patterns: &'a [Pattern], files: &[String]) -> Vec<&'a str> {
    (patterns.iter())
        .filter(|p| !files.iter().any(|file| p.holds(file)))
        .map(|p| p.text.as_str())
        .collect()
}

fn diagnose(rules: &Rules, root: &Path) -> Vec<Problem> {
    let mut problems = Vec::new();
    let mut warn = |subject: &str, code, message: String| {
        problems.push(Problem {
            level: Level::Warn,
            subject: subject.to_string(),
            code,
            message,
        })
    };
    if let Some(layers) = &rules.layers {
        let files = sources(&Graph::load(root), layers);
        let scopes = (layers.forbid.iter().map(|r| (&r.rule, &r.from, "from")))
            .chain(layers.allow.iter().map(|r| (&r.rule, &r.from, "from")))
            .chain(layers.reaching.iter().map(|r| (&r.rule, &r.from, "from")))
            .chain(layers.cycles.iter().map(|r| (&r.rule, &r.roots, "roots")))
            .chain(
                layers
                    .public_api
                    .iter()
                    .map(|r| (&r.rule, &r.modules, "modules")),
            )
            .chain(layers.tag_rules.iter().map(|r| (&r.rule, &r.from, "tag")));
        for (rule, scope, field) in scopes {
            if unheld(scope, &files).len() == scope.len() {
                let message = format!("{field} matches no source file");
                warn(&rule.id, "scope-matches-nothing", message);
            }
        }
        let excepts = (layers.forbid.iter())
            .flat_map(|r| [(&r.rule, &r.except_from), (&r.rule, &r.except_to)])
            .chain(layers.allow.iter().map(|r| (&r.rule, &r.except_from)))
            .chain(
                layers
                    .reaching
                    .iter()
                    .flat_map(|r| [(&r.rule, &r.except_from), (&r.rule, &r.except_to)]),
            )
            .chain(layers.owners.iter().map(|r| (&r.rule, &r.shared)));
        for (rule, except) in excepts {
            for text in unheld(except, &files) {
                warn(
                    &rule.id,
                    "except-matches-nothing",
                    format!("`{text}` matches no source file"),
                );
            }
        }
    }
    if let Some(conventions) = &rules.conventions {
        let project = Project::load(root, &conventions.ignore);
        for rule in &conventions.rules {
            if !project.dirs().iter().any(|dir| rule.roots.holds(dir)) {
                warn(
                    &rule.id,
                    "scope-matches-nothing",
                    "roots select no directory".into(),
                );
            }
            let accepted = sugomi_core::baseline::load(root).ok().flatten();
            let accepts = |id: &str| {
                (accepted.iter().flat_map(|b| &b.accepted)).any(|entry| entry.rule == id)
            };
            if matches!(rule.check, Check::Frozen) && !accepts(&rule.id) {
                warn(
                    &rule.id,
                    "frozen-with-nothing-accepted",
                    "the baseline accepts none of its files, so each of today's is a finding: run \
                     `sugomi baseline`"
                        .into(),
                );
            }
            let except = match &rule.check {
                Check::CallObligation { except, .. } | Check::NoPassthrough { except, .. } => {
                    except
                }
                Check::Pair { ignore, .. } | Check::Mirror { ignore, .. } => ignore,
                _ => continue,
            };
            for text in except.unmatched(project.files().iter()) {
                warn(
                    &rule.id,
                    "except-matches-nothing",
                    format!("`{text}` matches no file"),
                );
            }
        }
    }
    let about = rules.about();
    let without: Vec<&str> = about
        .iter()
        .filter(|r| r.why.is_none())
        .map(|r| r.id)
        .collect();
    if !without.is_empty() && without.len() < about.len() {
        let message = format!(
            "{} rules have no why: {}",
            without.len(),
            without.join(", ")
        );
        warn("rules", "rules-without-a-reason", message);
    }
    let files: Vec<String> = sugomi_core::walk::files(root)
        .iter()
        .filter_map(|path| path.strip_prefix(root).ok())
        .map(|path| path.to_string_lossy().replace('\\', "/"))
        .collect();
    let ids: BTreeSet<&str> = about.iter().map(|r| r.id).collect();
    let declared: BTreeSet<&str> = rules.decisions.iter().map(|d| d.id.as_str()).collect();
    for decision in &rules.decisions {
        let kept = about
            .iter()
            .any(|r| r.decision == Some(decision.id.as_str()));
        let unenforceable = decision.why_not_enforceable.is_some()
            || decision.enforcement.as_deref() == Some("none");
        if !kept && !unenforceable {
            let message = "no rule keeps it, and whyNotEnforceable does not say why".to_string();
            warn(&decision.id, "decision-kept-by-nothing", message);
        }
        if !decision.scope.is_empty() {
            let matches = match (Scope::new(&decision.scope), Files::new(&decision.scope)) {
                (Ok(dirs), Ok(globs)) => files
                    .iter()
                    .any(|file| globs.holds(file) || dirs.holds(parent(file))),
                _ => false,
            };
            match (matches, &decision.not_yet) {
                (false, None) => warn(
                    &decision.id,
                    "decision-scope-matches-nothing",
                    "scope matches no file".into(),
                ),
                (true, Some(not_yet)) => warn(
                    &decision.id,
                    "scope-no-longer-empty",
                    format!("scope matches files now, and notYet still says: {not_yet}"),
                ),
                _ => {}
            }
        }
    }
    for decision in &rules.decisions {
        for alternative in &decision.alternatives {
            if let Some(rule) = alternative
                .refused_by
                .as_deref()
                .filter(|r| !ids.contains(r))
            {
                problems.push(Problem {
                    level: Level::Error,
                    subject: decision.id.clone(),
                    code: "unknown-refused-by",
                    message: format!(
                        "`{}` is refused by `{rule}`, which is no rule",
                        alternative.option
                    ),
                });
            }
        }
        for superseded in (decision.supersedes.iter()).filter(|d| !declared.contains(d.as_str())) {
            problems.push(Problem {
                level: Level::Error,
                subject: decision.id.clone(),
                code: "unknown-supersedes",
                message: format!("supersedes `{superseded}`, which decisions does not declare"),
            });
        }
    }
    problems
}

/// What planting a violation of a rule found.
enum Verdict {
    Fires(String),
    Silent(String),
    Unverified(String),
}

impl Verdict {
    /// What planting `how` found, as the check `fired` or not.
    fn of(fired: bool, how: String) -> Self {
        match fired {
            true => Verdict::Fires(how),
            false => Verdict::Silent(how),
        }
    }
}

fn verified(rules: &Rules, root: &Path, out: &mut dyn Write) -> u8 {
    let mut verdicts: Vec<(String, Verdict)> = Vec::new();
    if let Some(layers) = &rules.layers {
        let mut graph = Graph::load(root);
        for rule in layers.rules() {
            verdicts.push((rule.id.clone(), plant_layers(layers, &rule.id, &mut graph)));
        }
    }
    if let Some(conventions) = &rules.conventions {
        // Read once: each rule plants in a fork, which shares what was read.
        let project = Project::load(root, &conventions.ignore);
        for index in 0..conventions.rules.len() {
            let rule = &conventions.rules[index];
            verdicts.push((
                rule.id.clone(),
                plant_conventions(conventions, index, &project),
            ));
        }
    }
    if let Some(budgets) = &rules.metrics {
        let mut graph = Graph::load(root);
        for rule in budgets {
            verdicts.push((rule.id.clone(), plant_budget(rule, &mut graph)));
        }
    }
    let (mut fires, mut silent, mut unverified) = (0, 0, 0);
    for (id, verdict) in &verdicts {
        let line = match verdict {
            Verdict::Fires(how) => {
                fires += 1;
                format!("✓ {id}: fires on {how}")
            }
            Verdict::Silent(how) => {
                silent += 1;
                format!("✗ {id}: silent on {how}")
            }
            Verdict::Unverified(why) => {
                unverified += 1;
                format!("? {id}: not verified: {why}")
            }
        };
        let _ = writeln!(out, "{line}");
    }
    let _ = writeln!(
        out,
        "\n{fires} enforce something, {silent} enforce nothing, {unverified} not verified"
    );
    if silent > 0 { 2 } else { 0 }
}

const PLANTED: &str = "sugomi-planted";

/// Plants imports of files outside the first module of `rule`, or by them, until it passes
/// the first maximum of the budget: Ce, Ca, then instability.
fn plant_budget(rule: &crate::metrics::Rule, graph: &mut Graph) -> Verdict {
    use crate::metrics::{module, rows};
    if rule.level == Level::Off {
        return Verdict::Unverified("it is off".into());
    }
    if rule.modules == "." && rule.depth == 0 {
        return Verdict::Unverified("the project is one module, with nothing outside it".into());
    }
    let level = Some(rule.level_of_modules());
    let all = rows(graph, &rule.modules, level);
    let Some(row) = all.iter().min_by(|a, b| a.module.cmp(&b.module)) else {
        return Verdict::Unverified("modules holds no source".into());
    };
    let over = |max: usize, value: usize| (max + 1).saturating_sub(value).max(1);
    let (outward, count) = match (rule.max_ce, rule.max_ca, rule.max_instability) {
        (Some(max), ..) => (true, over(max, row.ce)),
        (None, Some(max), _) => (false, over(max, row.ca)),
        (None, None, max) => {
            let max = max.expect("a budget sets a maximum");
            if max >= 1.0 {
                return Verdict::Unverified(format!(
                    "no module can pass a maxInstability of {max}"
                ));
            }
            let unstable = |k: usize| (row.ce + k) as f64 > max * (row.ca + row.ce + k) as f64;
            (
                true,
                (1..).find(|&k| unstable(k)).expect("instability nears 1"),
            )
        }
    };
    let file = (graph.modules.keys())
        .find(|file| module(file, level) == row.module)
        .expect("a module holds a file")
        .clone();
    let planted: Vec<String> = (0..count).map(|i| format!("{PLANTED}/{i}.ts")).collect();
    for other in &planted {
        match outward {
            true => {
                let module = graph.modules.get_mut(&file).expect("a file of the graph");
                module.imports.insert(other.clone(), false);
            }
            false => {
                let mut module = Module::default();
                module.imports.insert(file.clone(), false);
                graph.modules.insert(other.clone(), module);
            }
        }
    }
    let fired = (crate::metrics::check(graph, std::slice::from_ref(rule)).iter())
        .any(|finding| finding.file == row.module);
    graph.modules.retain(|file, _| !planted.contains(file));
    let module = graph.modules.get_mut(&file).expect("a file of the graph");
    module.imports.retain(|target, _| !planted.contains(target));
    let files = if count == 1 { "file" } else { "files" };
    let how = match outward {
        true => format!("`{}` importing {count} {files} outside it", row.module),
        false => format!("`{}` imported by {count} {files} outside it", row.module),
    };
    Verdict::of(fired, how)
}

/// A path that `patterns` hold, made from the first of them: the folder or file itself, or a
/// glob with its wildcards filled in.
fn example(patterns: &[Pattern], file: &str) -> Option<String> {
    patterns.iter().find_map(|pattern| {
        let text = (pattern.text.replace("**/", "").replace("**", PLANTED))
            .replace('*', PLANTED)
            .replace('?', "x");
        [
            text.clone(),
            format!("{}/{file}", text.trim_end_matches('/')),
        ]
        .into_iter()
        .find(|candidate| pattern.holds(candidate) && conventions::check::is_source(candidate))
    })
}

/// A source of the graph the patterns hold and the exceptions do not, else an example of them.
/// A file of `from` to plant an import in or to import, other than `not`: one that `except` and
/// the files layers ignores leave in, since a violation there would say nothing of the rule.
/// The captures of the rule stand for what `captured` names: the folders of the file that imports.
fn importer(
    layers: &Layers,
    graph: &Graph,
    (from, except): (&[Pattern], &[Pattern]),
    captured: &Captured,
    not: &str,
) -> Option<String> {
    let held = |file: &String| {
        file != not
            && from.iter().any(|p| p.holds_as(captured, file))
            && !except.iter().any(|p| p.holds_as(captured, file))
            && !layers.ignore.iter().any(|p| p.holds(file))
    };
    (graph.modules.keys().find(|file| held(file)).cloned())
        .or_else(|| example(from, &format!("{PLANTED}.ts")).filter(|file| held(file)))
}

fn plant_layers(layers: &Layers, id: &str, graph: &mut Graph) -> Verdict {
    let none = Captured::new();
    let mut edges: Vec<(String, String)> = Vec::new();
    let mut package: Option<(String, String)> = None;
    // A specifier planted that resolves to nothing, and whether the import is made with import().
    let mut unresolved: Option<(String, String)> = None;
    let mut dynamic = false;
    if let Some(rule) = layers.forbid.iter().find(|r| r.rule.id == id) {
        let Some(from) = importer(layers, graph, (&rule.from, &rule.except_from), &none, "") else {
            return Verdict::Unverified("from holds no file to plant an import in".into());
        };
        dynamic = rule.dynamic == Some(true);
        match (rule.to.first(), rule.packages.first()) {
            (Some(_), _) => {
                let captured = captured(&rule.from, &from);
                let to = importer(layers, graph, (&rule.to, &rule.except_to), &captured, "");
                let Some(to) = to else {
                    return Verdict::Unverified("to holds no file to import".into());
                };
                edges.push((from, to));
            }
            (None, Some(name)) => {
                let name = name.text.replace('*', PLANTED);
                package = Some((from, name));
            }
            (None, None) if rule.unresolvable => unresolved = Some((from, format!("./{PLANTED}"))),
            (None, None) => return Verdict::Unverified("it names nothing to forbid".into()),
        }
    } else if let Some(rule) = layers.allow.iter().find(|r| r.rule.id == id) {
        let Some(from) = importer(layers, graph, (&rule.from, &rule.except_from), &none, "") else {
            return Verdict::Unverified("from holds no file to plant an import in".into());
        };
        edges.push((from, format!("{PLANTED}/outside.ts")));
    } else if let Some(rule) = layers.public_api.iter().find(|r| r.rule.id == id) {
        // A file planted inside a module that is no entry, imported from outside every module.
        let module = (graph.modules.keys()).find_map(|file| rule.module_of(file));
        let Some(module) = module else {
            return Verdict::Unverified("modules hold no file to plant an import of".into());
        };
        let target = format!("{module}/{PLANTED}.ts");
        let from = format!("{PLANTED}/outside.ts");
        if rule.passed(&from, &target).is_none() {
            return Verdict::Unverified("every file of the module is an entry".into());
        }
        edges.push((from, target));
    } else if let Some(rule) = layers.owners.as_ref().filter(|r| r.rule.id == id) {
        // Two sources of different owners, the second not shared.
        let files: Vec<&String> = (graph.modules.keys())
            .filter(|file| !layers.ignore.iter().any(|p| p.holds(file)))
            .collect();
        let pair = (files.iter()).find_map(|from| {
            let to = files.iter().find(|to| rule.refuses(from, to).is_some())?;
            Some(((*from).clone(), (*to).clone()))
        });
        let Some(pair) = pair else {
            return Verdict::Unverified(
                "no two files of different owners to plant an import in".into(),
            );
        };
        edges.push(pair);
    } else if let Some(rule) = layers.tag_rules.iter().find(|r| r.rule.id == id) {
        // A file of the tag importing one the rule refuses: a source, or a file of no tag.
        let ignored = |file: &String| layers.ignore.iter().any(|p| p.holds(file));
        let files: Vec<String> = (graph.modules.keys().cloned())
            .chain([format!("{PLANTED}/outside.ts")])
            .filter(|file| !ignored(file))
            .collect();
        let pair = (files.iter()).find_map(|from| {
            let to = files
                .iter()
                .find(|to| rule.refuses(layers, from, to).is_some())?;
            Some((from.clone(), to.clone()))
        });
        let Some(pair) = pair else {
            return Verdict::Unverified(
                "no file of the tag may import one the rule refuses".into(),
            );
        };
        edges.push(pair);
    } else if let Some(rule) = layers.reaching.iter().find(|r| r.rule.id == id) {
        let from = importer(layers, graph, (&rule.from, &rule.except_from), &none, "");
        // A file reaching itself is no chain: the end is another file.
        let to = (from.as_deref()).and_then(|from| {
            let captured = captured(&rule.from, from);
            importer(layers, graph, (&rule.to, &rule.except_to), &captured, from)
        });
        let (Some(from), Some(to)) = (from, to) else {
            return Verdict::Unverified("from or to holds no file to plant a chain in".into());
        };
        let middle = format!("{PLANTED}/middle.ts");
        edges.extend([(from, middle.clone()), (middle, to)]);
    } else {
        let rule = layers
            .cycles
            .iter()
            .find(|r| r.rule.id == id)
            .expect("a rule of layers");
        let ignored = |file: &String| layers.ignore.iter().any(|p| p.holds(file));
        if rule.via_only.is_empty() {
            let a = example(&rule.roots, &format!("{PLANTED}-a.ts"));
            let a = a.filter(|a| !ignored(a) && !rule.via_not.iter().any(|p| p.holds(a)));
            let Some(a) = a else {
                return Verdict::Unverified("roots hold no folder to plant a loop in".into());
            };
            let b = format!("{}/{PLANTED}-b.ts", parent(&a));
            edges.extend([(a.clone(), b.clone()), (b, a)]);
        } else {
            // A reported loop passes only through files of viaOnly: two of them close one.
            let held = |file: &&String| {
                rule.roots.iter().any(|p| p.holds(file))
                    && rule.via_only.iter().any(|p| p.holds(file))
                    && !rule.via_not.iter().any(|p| p.holds(file))
                    && !ignored(file)
            };
            let files: Vec<&String> = graph.modules.keys().filter(held).take(2).collect();
            let [a, b] = files[..] else {
                return Verdict::Unverified(
                    "viaOnly holds no two files to plant a loop through".into(),
                );
            };
            edges.extend([(a.clone(), b.clone()), (b.clone(), a.clone())]);
        }
    }
    let with = if dynamic { " with import()" } else { "" };
    let description = match (&package, &unresolved, edges.as_slice()) {
        (_, Some((from, specifier)), _) => {
            format!("`{from}` importing `{specifier}`, which resolves to no file")
        }
        (Some((from, name)), _, _) => format!("`{from}` importing `{name}`{with}"),
        (None, _, [(from, to)]) => format!("`{from}` importing `{to}`{with}"),
        (None, _, edges) => {
            let chain: Vec<&str> = std::iter::once(edges[0].0.as_str())
                .chain(edges.iter().map(|(_, to)| to.as_str()))
                .collect();
            format!("`{}`", chain.join(" → "))
        }
    };
    // Plant, check, and put the graph back as it was.
    let touched: BTreeSet<String> = (edges.iter())
        .flat_map(|(a, b)| [a.clone(), b.clone()])
        .chain(
            package
                .iter()
                .chain(&unresolved)
                .map(|(from, _)| from.clone()),
        )
        .collect();
    let saved: Vec<(String, Option<Module>)> = (touched.iter())
        .map(|file| (file.clone(), graph.modules.remove(file)))
        .collect();
    for (file, module) in &saved {
        let mut copy = Module::default();
        if let Some(module) = module {
            copy.imports = module.imports.clone();
            copy.lines = module.lines.clone();
            copy.package_imports = module.package_imports.clone();
            copy.unresolved = module.unresolved.clone();
            copy.dynamic = module.dynamic.clone();
        }
        graph.modules.insert(file.clone(), copy);
    }
    for (from, to) in &edges {
        let module = graph.modules.get_mut(from).expect("planted");
        module.imports.insert(to.clone(), false);
        module.lines.insert(to.clone(), 1);
        if dynamic {
            module.dynamic.insert(to.clone());
        }
    }
    if let Some((from, name)) = &package {
        let module = graph.modules.get_mut(from).expect("planted");
        module.package_imports.insert(name.clone(), (1, false));
        if dynamic {
            module.dynamic.insert(name.clone());
        }
    }
    if let Some((from, specifier)) = &unresolved {
        let module = graph.modules.get_mut(from).expect("planted");
        module.unresolved.insert(specifier.clone(), 1);
    }
    let fired = layers::check::check(graph, &layers.only(id))
        .map(|findings| {
            findings
                .iter()
                .any(|f| f.rule == id && touched.contains(&f.file))
        })
        .unwrap_or(false);
    for (file, module) in saved {
        graph.modules.remove(&file);
        if let Some(module) = module {
            graph.modules.insert(file, module);
        }
    }
    Verdict::of(fired, description)
}

fn exporting(name: &str, forward: Option<&'static str>) -> Facts {
    Facts {
        exports: vec![Export {
            name: name.to_string(),
            tags: BTreeSet::from(["const"]),
            annotations: Vec::new(),
            forward,
            callable: false,
            returns: None,
        }],
        ..Facts::default()
    }
}

/// Plants `text` in the first of `candidates` where the rule then finds something new, else
/// in the first; the file it planted in.
fn planted_text(
    project: &mut Project,
    candidates: &[String],
    text: &str,
    new: &dyn Fn(&Project) -> bool,
) -> Option<String> {
    let fires = |file: &&String| {
        let mut planted = project.fork();
        planted.plant_text(file, text);
        new(&planted)
    };
    let file = candidates
        .iter()
        .find(fires)
        .or(candidates.first())?
        .clone();
    project.plant_text(&file, text);
    Some(file)
}

fn plant_conventions(conventions: &Conventions, index: usize, base: &Project) -> Verdict {
    let rule = &conventions.rules[index];
    let mut project = base.fork();
    // What the project breaks already: a rule fires on a planted violation when it finds
    // something new.
    let before = check_rule(conventions, rule, base);
    let new = |project: &Project| {
        (check_rule(conventions, rule, project).iter()).any(|finding| !before.contains(finding))
    };
    let dirs: Vec<String> = (project.dirs().iter())
        .filter(|dir| rule.roots.holds(dir))
        .cloned()
        .collect();
    let Some(dir) = dirs.first().cloned() else {
        return Verdict::Unverified("roots select no directory to plant in".into());
    };
    let at = |name: &str| conventions::check::join(&dir, name);
    let covered = |pattern: &Option<regex::Regex>| {
        (dirs.iter())
            .flat_map(|dir| project.files_in(dir))
            .find(|file| {
                conventions::check::is_source(file)
                    && pattern
                        .as_ref()
                        .is_none_or(|p| p.is_match(conventions::check::name(file)))
            })
    };
    let description = match &rule.check {
        Check::Structure {
            allowed,
            subfolder_patterns,
            filename_patterns,
            ..
        } => {
            if let Some(dir) = dirs
                .iter()
                .find(|d| !conventions::check::skipped(conventions, d))
                && (allowed.is_some() || !subfolder_patterns.is_empty())
            {
                let file = conventions::check::join(dir, &format!("{PLANTED}-folder/{PLANTED}.ts"));
                project.plant(&file, Facts::default());
                format!("the folder `{}`", parent(&file))
            } else if filename_patterns.is_some() {
                let file = at(&format!("{PLANTED}.planted"));
                project.plant(&file, Facts::default());
                format!("the file `{file}`")
            } else {
                return Verdict::Unverified("it constrains nothing".into());
            }
        }
        Check::Presence {
            require, forbid, ..
        } => match (require.first(), forbid.first()) {
            (Some(required), _) => {
                project.remove(&at(required));
                format!("`{dir}` without `{required}`")
            }
            (None, Some(forbidden)) => {
                project.plant(&at(forbidden), Facts::default());
                format!("`{}`", at(forbidden))
            }
            (None, None) => {
                for file in project.files_in(&dir) {
                    project.remove(&file);
                }
                format!("`{dir}` emptied")
            }
        },
        Check::SpecPair { subfolders, .. } => {
            let folder = match subfolders[0].as_str() {
                "." => dir.clone(),
                sub => at(sub),
            };
            let file = conventions::check::join(&folder, &format!("{PLANTED}.ts"));
            project.plant(&file, exporting("planted", None));
            format!("`{file}` with no spec")
        }
        Check::Naming { file_pattern, .. } => {
            let Some(file) = covered(&Some(file_pattern.clone()))
                .filter(|file| !conventions::check::is_barrel(file))
            else {
                return Verdict::Unverified("no file of its roots matches filePattern".into());
            };
            project.plant(&file, Facts::default());
            format!("`{file}` exporting nothing")
        }
        Check::CallObligation { file_pattern, .. } => {
            // The first file the rule is about (whenImporting may leave some out) that, calling
            // nothing, it fires on.
            let candidates: Vec<String> = (dirs.iter())
                .flat_map(|dir| project.files_in(dir))
                .filter(|file| {
                    conventions::check::is_source(file)
                        && (file_pattern.as_ref())
                            .is_none_or(|p| p.is_match(conventions::check::name(file)))
                })
                .collect();
            let Some(first) = candidates.first() else {
                return Verdict::Unverified("no file of its roots matches filePattern".into());
            };
            let fires = |file: &String| {
                let mut planted = project.fork();
                planted.plant(file, Facts::default());
                new(&planted)
            };
            let file = candidates.iter().find(|file| fires(file)).unwrap_or(first);
            project.plant(file, Facts::default());
            format!("`{file}` calling nothing")
        }
        Check::NoPassthrough { forms, .. } => {
            let file = at(&format!("{PLANTED}.ts"));
            let form = ["reexport", "alias", "wrapper"]
                .into_iter()
                .find(|f| forms.iter().any(|w| w == f));
            project.plant(&file, exporting("planted", form));
            format!("`{file}` only forwarding")
        }
        Check::Pair { .. } | Check::Mirror { .. } => {
            let found = (dirs.iter())
                .flat_map(|dir| project.files_in(dir))
                .find_map(|file| Some((conventions::check::companion(rule, &file)?, file)));
            let Some((companion, file)) = found else {
                return Verdict::Unverified("no file of its roots matches filePattern".into());
            };
            project.remove(&companion);
            format!("`{file}` without `{companion}`")
        }
        Check::Frontmatter { file_pattern, .. } => {
            let candidates: Vec<String> = (dirs.iter())
                .flat_map(|dir| project.files_in(dir))
                .filter(|file| file_pattern.is_match(conventions::check::name(file)))
                .collect();
            let Some(file) = planted_text(&mut project, &candidates, "", &new) else {
                return Verdict::Unverified("no file of its roots matches filePattern".into());
            };
            format!("`{file}` with no frontmatter")
        }
        Check::Metadata { claims, deadline } => {
            let text = match (claims.one_of.keys().next(), deadline.first()) {
                _ if !claims.require.is_empty() || !claims.equals.is_empty() => String::new(),
                (Some(key), _) => format!("// sugomi-{key}: {PLANTED}\n"),
                (None, Some(key)) => format!("// sugomi-{key}: 1970-01-01\n"),
                (None, None) => return Verdict::Unverified("it asks nothing".into()),
            };
            let mut candidates: Vec<String> = (dirs.iter())
                .flat_map(|dir| project.files_in(dir))
                .filter(|file| conventions::check::is_source(file))
                .collect();
            candidates.push(at(&format!("{PLANTED}.ts")));
            let file = planted_text(&mut project, &candidates, &text, &new).expect("a candidate");
            format!(
                "`{file}` declaring {}",
                if text.is_empty() {
                    "nothing"
                } else {
                    text.trim()
                }
            )
        }
        Check::ExportShape {
            forbid_default,
            max_exports,
            must_return,
        } => {
            let mut facts = Facts::default();
            let what = match (forbid_default, max_exports, must_return.is_empty()) {
                (true, _, _) => {
                    facts.default = Some(1);
                    "a default".to_string()
                }
                (false, Some(max), _) => {
                    for index in 0..=*max {
                        facts
                            .exports
                            .extend(exporting(&format!("planted{index}"), None).exports);
                    }
                    format!("{} names", max + 1)
                }
                (false, None, false) => {
                    let mut function = exporting("planted", None);
                    function.exports[0].callable = true;
                    facts.exports = function.exports;
                    "a function with no return type".to_string()
                }
                (false, None, true) => return Verdict::Unverified("it constrains nothing".into()),
            };
            let file = at(&format!("{PLANTED}.ts"));
            project.plant(&file, facts);
            format!("`{file}` exporting {what}")
        }
        Check::Frozen => {
            let file = at(&format!("{PLANTED}.ts"));
            project.plant(&file, Facts::default());
            format!("`{file}` added")
        }
        Check::CallMatchesExport {
            callee, argument, ..
        } => {
            let file = at(&format!("{PLANTED}.ts"));
            let mut args = vec![None; *argument];
            args.push(Some(PLANTED.to_string()));
            let facts = Facts {
                named: vec![(callee.clone(), args, 1)],
                ..Facts::default()
            };
            project.plant(&file, facts);
            format!("`{file}` calling {callee}(\"{PLANTED}\")")
        }
        Check::Chokepoint {
            file_pattern,
            callee,
            renders,
            only_in,
            ..
        } => {
            let Some(dir) = dirs.iter().find(|d| !only_in.holds(d)) else {
                return Verdict::Unverified("every directory of its roots is in onlyIn".into());
            };
            let Some(file) = [format!("{PLANTED}.ts"), format!("{PLANTED}.tsx")]
                .into_iter()
                .find(|name| file_pattern.as_ref().is_none_or(|p| p.is_match(name)))
                .map(|name| conventions::check::join(dir, &name))
            else {
                return Verdict::Unverified("filePattern matches no name it can plant".into());
            };
            let mut facts = Facts::default();
            match (callee.first(), renders.first()) {
                (Some(callee), _) => {
                    facts.calls.insert(callee.clone(), 1);
                }
                (None, Some(element)) => {
                    facts.renders.insert(element.clone(), 1);
                }
                (None, None) => return Verdict::Unverified("it guards nothing".into()),
            }
            project.plant(&file, facts);
            format!("`{file}` using it")
        }
    };
    Verdict::of(new(&project), description)
}
