//! The imports of the module graph that go against the layers: against the order, a rule of
//! `forbid`, `allow` or `reaching`, or that close a loop where `cycles` forbids one.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use sugomi_core::findings::{Finding, Level};
use sugomi_core::graph::Graph;

use crate::config::{Layers, Pattern, Rule, any, any_as, captured};

/// Chains longer than this are not followed: nobody reads a forty-file chain.
const LONGEST_CHAIN: usize = 12;

/// The id of the order, as a rule.
pub const ORDER: &str = "order";

/// The findings of `graph` against `layers`, by file and line; or an error when a layer of the
/// order holds no source, most likely a misspelled folder.
pub fn check(graph: &Graph, layers: &Layers) -> Result<Vec<Finding>, String> {
    let files: Vec<&String> = graph
        .modules
        .keys()
        .filter(|file| !any(&layers.ignore, file))
        .collect();
    if let Some(empty) = layers
        .order
        .iter()
        .flatten()
        .find(|layer| !files.iter().any(|file| layer.holds(file)))
    {
        return Err(format!("layers.order: {} holds no source file", empty.text));
    }
    let mut findings = Vec::new();
    for file in &files {
        let module = &graph.modules[*file];
        for (target, &type_only) in &module.imports {
            if any(&layers.ignore, target) {
                continue;
            }
            let line = module.lines[target];
            let import = Import {
                type_only,
                dynamic: module.dynamic.contains(target),
            };
            let broken = forbidding(layers, Some(&module.directives), file, target, import);
            for rule in &broken {
                findings.push(finding(
                    rule,
                    file,
                    line,
                    target,
                    format!("imports {target}"),
                ));
            }
            for (rule, message) in public_api(layers, file, target, type_only) {
                findings.push(finding(rule, file, line, target, message));
            }
            for (rule, message) in tagged(layers, file, target, type_only) {
                findings.push(finding(rule, file, line, target, message));
            }
            if let Some((rule, message)) = owned(layers, file, target, type_only) {
                findings.push(finding(rule, file, line, target, message));
            }
            if broken.is_empty()
                && let Some(message) = order(layers, file, target)
            {
                findings.push(Finding {
                    rule: ORDER.into(),
                    level: Level::Error,
                    file: (*file).clone(),
                    line: Some(line),
                    message,
                    why: None,
                    decision: None,
                    import: Some(target.clone()),
                });
            }
        }
        for (package, &(line, type_only)) in &module.package_imports {
            let import = Import {
                type_only,
                dynamic: module.dynamic.contains(package),
            };
            for rule in packages_forbidding(layers, graph, file, package, import) {
                findings.push(finding(
                    rule,
                    file,
                    line,
                    package,
                    format!("imports {package}"),
                ));
            }
        }
        for (specifier, &line) in &module.unresolved {
            let rules = (layers.forbid.iter())
                .filter(|r| on(&r.rule) && r.unresolvable)
                .filter(|r| any(&r.from, file) && !any(&r.except_from, file))
                .filter(|r| r.when.holds(&module.directives));
            for rule in rules {
                let message = format!("imports {specifier}, which resolves to no file");
                findings.push(finding(&rule.rule, file, line, specifier, message));
            }
        }
        findings.extend(allowing(layers, graph, file));
    }
    findings.extend(reaching(layers, graph));
    findings.extend(cycles(layers, graph));
    findings.sort_by(|a, b| (&a.file, a.line, &a.rule).cmp(&(&b.file, b.line, &b.rule)));
    Ok(findings)
}

fn finding(rule: &Rule, file: &str, line: u32, import: &str, message: String) -> Finding {
    Finding {
        rule: rule.id.clone(),
        level: rule.level,
        file: file.to_string(),
        line: Some(line),
        message,
        why: rule.why.clone(),
        decision: rule.decision.clone(),
        import: Some(import.to_string()),
    }
}

fn on(rule: &Rule) -> bool {
    rule.level != Level::Off
}

/// The rules of `publicApi` that refuse the import of `target` by `file`, each with what is
/// wrong.
fn public_api<'a>(
    layers: &'a Layers,
    file: &str,
    target: &str,
    type_only: bool,
) -> Vec<(&'a Rule, String)> {
    (layers.public_api.iter())
        .filter(|r| on(&r.rule) && (r.include_type_only || !type_only))
        .filter_map(|r| {
            let module = r.passed(file, target)?;
            let entry = r.entry.join(", ");
            let message = format!("imports {target}, past the public API of {module} ({entry})");
            Some((&r.rule, message))
        })
        .collect()
}

/// The rules of `tagRules` that refuse the import of `target` by `file`, each with what is
/// wrong.
fn tagged<'a>(
    layers: &'a Layers,
    file: &str,
    target: &str,
    type_only: bool,
) -> Vec<(&'a Rule, String)> {
    (layers.tag_rules.iter())
        .filter(|r| on(&r.rule) && (r.include_type_only || !type_only))
        .filter_map(|r| Some((&r.rule, r.refuses(layers, file, target)?)))
        .collect()
}

/// The rule of `owners`, if it refuses the import of `target` by `file`, with what is wrong.
fn owned<'a>(
    layers: &'a Layers,
    file: &str,
    target: &str,
    type_only: bool,
) -> Option<(&'a Rule, String)> {
    let r = layers.owners.as_ref()?;
    let counts = on(&r.rule) && (r.include_type_only || !type_only);
    Some((&r.rule, r.refuses(file, target).filter(|_| counts)?))
}

/// How a file imports another, or a package.
#[derive(Clone, Copy)]
struct Import {
    type_only: bool,
    /// With `import()`.
    dynamic: bool,
}

impl Import {
    /// Whether `rule` counts it.
    fn counts(self, rule: &crate::config::ForbidRule) -> bool {
        on(&rule.rule)
            && (rule.include_type_only || !self.type_only)
            && rule.dynamic.is_none_or(|dynamic| dynamic == self.dynamic)
    }
}

/// The rules of `forbid` that refuse the import of `target` by `file`.
/// The directives of `file` are `None` when they are not known: a rule they narrow may apply.
fn forbidding<'a>(
    layers: &'a Layers,
    directives: Option<&BTreeSet<String>>,
    file: &str,
    target: &str,
    import: Import,
) -> Vec<&'a Rule> {
    layers
        .forbid
        .iter()
        .filter(|r| import.counts(r))
        .filter(|r| any(&r.from, file) && !any(&r.except_from, file))
        .filter(|r| directives.is_none_or(|directives| r.when.holds(directives)))
        .filter(|r| {
            let captured = captured(&r.from, file);
            any_as(&r.to, &captured, target) && !any_as(&r.except_to, &captured, target)
        })
        .map(|r| &r.rule)
        .collect()
}

/// The rules of `forbid` that refuse the import of `package` by `file`.
fn packages_forbidding<'a>(
    layers: &'a Layers,
    graph: &Graph,
    file: &str,
    package: &str,
    import: Import,
) -> Vec<&'a Rule> {
    let directives = &graph.modules[file].directives;
    layers
        .forbid
        .iter()
        .filter(|r| import.counts(r))
        .filter(|r| any(&r.from, file) && !any(&r.except_from, file) && r.when.holds(directives))
        .filter(|r| any(&r.packages, package))
        .map(|r| &r.rule)
        .collect()
}

/// What is wrong with the import of `target` by `file` as the order sees it: a layer above.
fn order(layers: &Layers, file: &str, target: &str) -> Option<String> {
    let (from, from_layer) = layer(layers, file)?;
    let (to, to_layer) = layer(layers, target)?;
    (to < from).then(|| {
        format!("imports {target}, above it: {from_layer} is below {to_layer} in layers.order")
    })
}

/// The imports of `file` that a rule of `allow` leaves out.
fn allowing(layers: &Layers, graph: &Graph, file: &str) -> Vec<Finding> {
    let module = &graph.modules[file];
    let mut findings = Vec::new();
    let rules = layers.allow.iter().filter(|r| on(&r.rule));
    let held = |r: &&crate::config::AllowRule| {
        any(&r.from, file) && !any(&r.except_from, file) && r.when.holds(&module.directives)
    };
    for rule in rules.filter(held) {
        let captured = captured(&rule.from, file);
        for (target, &type_only) in &module.imports {
            let counts = rule.include_type_only || !type_only;
            if counts
                && !any(&layers.ignore, target)
                && !any_as(&rule.from, &captured, target)
                && !any_as(&rule.only, &captured, target)
            {
                let message = format!("imports {target}, which allow.only leaves out");
                findings.push(finding(
                    &rule.rule,
                    file,
                    module.lines[target],
                    target,
                    message,
                ));
            }
        }
        let Some(packages) = &rule.packages else {
            continue;
        };
        for (package, &(line, type_only)) in &module.package_imports {
            if (rule.include_type_only || !type_only) && !any(packages, package) {
                let message = format!("imports {package}, which allow.packages leaves out");
                findings.push(finding(&rule.rule, file, line, package, message));
            }
        }
    }
    findings
}

/// The imports of each file, those of types only when `type_only` counts, but those of ignored
/// files.
fn edges(layers: &Layers, graph: &Graph, type_only: bool) -> BTreeMap<String, BTreeSet<String>> {
    graph
        .modules
        .iter()
        .filter(|(file, _)| !any(&layers.ignore, file))
        .map(|(file, module)| {
            let targets = module
                .imports
                .iter()
                .filter(|&(target, &types)| (type_only || !types) && !any(&layers.ignore, target));
            let targets = targets.map(|(target, _)| target.clone()).collect();
            (file.clone(), targets)
        })
        .collect()
}

/// The shortest chains from `start`, of at most `LONGEST_CHAIN` files, to each file it reaches.
fn chains(
    edges: &BTreeMap<String, BTreeSet<String>>,
    start: &str,
    stop: &dyn Fn(&str) -> bool,
) -> BTreeMap<String, Vec<String>> {
    let mut chains: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut queue = VecDeque::from([vec![start.to_string()]]);
    while let Some(chain) = queue.pop_front() {
        if chain.len() == LONGEST_CHAIN {
            continue;
        }
        let last = &chain[chain.len() - 1];
        if chain.len() > 1 && stop(last) {
            continue;
        }
        for next in edges.get(last).into_iter().flatten() {
            if next != start && !chains.contains_key(next) {
                let mut longer = chain.clone();
                longer.push(next.clone());
                chains.insert(next.clone(), longer.clone());
                queue.push_back(longer);
            }
        }
    }
    chains
}

/// The files of a rule of `reaching` that reach a file they may not, through files between.
fn reaching(layers: &Layers, graph: &Graph) -> Vec<Finding> {
    let mut findings = Vec::new();
    for rule in layers.reaching.iter().filter(|r| on(&r.rule)) {
        let edges = edges(layers, graph, rule.include_type_only);
        let starts = edges
            .keys()
            .filter(|file| any(&rule.from, file) && !any(&rule.except_from, file))
            .filter(|file| rule.when.holds(&graph.modules[file.as_str()].directives));
        // The files a start may not reach depend only on what its path captures: the starts that
        // capture the same share them, and the files that lead to none of them.
        let mut by_capture: BTreeMap<_, Vec<&String>> = BTreeMap::new();
        for file in starts {
            by_capture
                .entry(captured(&rule.from, file))
                .or_default()
                .push(file);
        }
        for (captured, starts) in by_capture {
            let forbidden = |target: &str| {
                any_as(&rule.to, &captured, target) && !any_as(&rule.except_to, &captured, target)
            };
            let edges = leading(&edges, &forbidden);
            // A chain ends at the first file it may not reach: past it, the import to blame is
            // that file's own, and a direct import of it is forbid's finding, not this one.
            for file in starts {
                for (target, chain) in chains(&edges, file, &forbidden) {
                    if chain.len() > 2 && forbidden(&target) {
                        let line = graph.modules[file].lines[&chain[1]];
                        let message = format!("reaches {target}: {}", chain.join(" → "));
                        findings.push(finding(&rule.rule, file, line, &chain[1], message));
                    }
                }
            }
        }
    }
    findings
}

/// `edges` with only the imports that may begin a chain to a `forbidden` file: of one, or of a
/// file that reaches one through files that are not. A chain through any other file finds
/// nothing, so the shortest chains to the forbidden files stay the same, and are found without
/// walking the rest of the graph from every start.
fn leading(
    edges: &BTreeMap<String, BTreeSet<String>>,
    forbidden: &dyn Fn(&str) -> bool,
) -> BTreeMap<String, BTreeSet<String>> {
    let mut back: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (file, targets) in edges {
        for target in targets {
            back.entry(target).or_default().push(file);
        }
    }
    let banned: BTreeSet<&str> = back
        .keys()
        .copied()
        .filter(|file| forbidden(file))
        .collect();
    let mut leads: BTreeSet<&str> = BTreeSet::new();
    let mut queue: VecDeque<&str> = banned.iter().copied().collect();
    while let Some(file) = queue.pop_front() {
        for &importer in &back[file] {
            if !banned.contains(importer) && leads.insert(importer) && back.contains_key(importer) {
                queue.push_back(importer);
            }
        }
    }
    edges
        .iter()
        .map(|(file, targets)| {
            let kept = targets.iter().filter(|target| {
                banned.contains(target.as_str()) || leads.contains(target.as_str())
            });
            (file.clone(), kept.cloned().collect())
        })
        .collect()
}

/// The files of a rule of `cycles` that sit on an import loop, each with the shortest loop
/// back to itself: a loop has no owner, and every file on it is reported.
fn cycles(layers: &Layers, graph: &Graph) -> Vec<Finding> {
    let mut findings = Vec::new();
    for rule in layers.cycles.iter().filter(|r| on(&r.rule)) {
        // A loop is reported when every file on it may be: one of viaOnly, none of viaNot.
        let inside = |file: &String| {
            any(&rule.roots, file)
                && (rule.via_only.is_empty() || any(&rule.via_only, file))
                && !any(&rule.via_not, file)
        };
        let edges: BTreeMap<String, BTreeSet<String>> =
            edges(layers, graph, rule.include_type_only)
                .into_iter()
                .filter(|(file, _)| inside(file))
                .map(|(file, targets)| (file, targets.into_iter().filter(inside).collect()))
                .collect();
        let groups = sugomi_core::cycles::cyclic(&edges);
        for file in groups.iter().filter(|group| group.len() > 1).flatten() {
            // Every file of a group reaches itself back through one of its imports.
            let shortest = edges[file]
                .iter()
                .filter_map(|next| {
                    let mut chain = chains(&edges, next, &|_| false).remove(file)?;
                    chain.insert(0, file.clone());
                    Some(chain)
                })
                .min_by_key(Vec::len);
            if let Some(chain) = shortest {
                let line = graph.modules[file].lines[&chain[1]];
                let message = format!("sits on an import loop: {}", chain.join(" → "));
                findings.push(finding(&rule.rule, file, line, &chain[1], message));
            }
        }
    }
    findings
}

/// Why `file` may not import `target`, a file: the rule that refuses it and what is wrong. An
/// ignored file, or one in no layer, may import what no rule forbids. The import is taken to
/// bring values, not types only.
pub fn verdict(layers: &Layers, file: &str, target: &str) -> Option<(String, String)> {
    if any(&layers.ignore, file) || any(&layers.ignore, target) {
        return None;
    }
    let import = Import {
        type_only: false,
        dynamic: false,
    };
    if let Some(rule) = forbidding(layers, None, file, target, import).first() {
        let why = rule
            .why
            .clone()
            .unwrap_or_else(|| format!("imports {target}"));
        return Some((rule.id.clone(), why));
    }
    let refusing = public_api(layers, file, target, false).into_iter();
    let refusing = refusing.chain(tagged(layers, file, target, false));
    if let Some((rule, message)) = refusing.chain(owned(layers, file, target, false)).next() {
        return Some((rule.id.clone(), rule.why.clone().unwrap_or(message)));
    }
    if let Some(rule) = layers.allow.iter().find(|r| {
        on(&r.rule)
            && any(&r.from, file)
            && !any(&r.except_from, file)
            && !any_as(&r.from, &captured(&r.from, file), target)
            && !any_as(&r.only, &captured(&r.from, file), target)
    }) {
        let why = (rule.rule.why.clone()).unwrap_or_else(|| "allow.only leaves it out".into());
        return Some((rule.rule.id.clone(), why));
    }
    order(layers, file, target).map(|message| (ORDER.to_string(), message))
}

/// A rule that applies to a file, and what it refuses.
#[derive(Debug, PartialEq, Eq)]
pub struct Applying<'a> {
    pub rule: &'a Rule,
    /// `forbid`, `allow`, `reaching`, `cycles`, `publicApi`, `tagRules` or `owners`.
    pub kind: &'static str,
    /// What it refuses, or for `allow` what alone it lets in; packages included.
    pub paths: Vec<&'a str>,
    /// The directives that narrow it, if any do.
    pub when: Option<&'a crate::config::When>,
}

/// What a file may import: its layer, the layers it may import (its own level and the ones
/// below), and the rules that apply to it.
#[derive(Debug, PartialEq, Eq)]
pub struct Allowance<'a> {
    pub layer: Option<&'a str>,
    pub may_import: Vec<&'a str>,
    pub rules: Vec<Applying<'a>>,
}

fn texts<'a>(patterns: impl IntoIterator<Item = &'a Pattern>) -> Vec<&'a str> {
    patterns.into_iter().map(|p| p.text.as_str()).collect()
}

/// What `file` may import; nothing to say of an ignored file, nor of the layers of one in none.
pub fn allowance<'a>(layers: &'a Layers, file: &str) -> Allowance<'a> {
    if any(&layers.ignore, file) {
        return Allowance {
            layer: None,
            may_import: Vec::new(),
            rules: Vec::new(),
        };
    }
    let layer = layer(layers, file);
    let may_import = layer.map_or_else(Vec::new, |(level, _)| {
        texts(layers.order[level..].iter().flatten())
    });
    let applies = |rule: &Rule, from: &[Pattern], except: &[Pattern]| {
        on(rule) && any(from, file) && !any(except, file)
    };
    let mut rules = Vec::new();
    for r in &layers.forbid {
        if applies(&r.rule, &r.from, &r.except_from) {
            let paths = texts(r.to.iter().chain(&r.packages));
            rules.push(Applying {
                rule: &r.rule,
                kind: "forbid",
                paths,
                when: Some(&r.when),
            });
        }
    }
    for r in &layers.allow {
        if applies(&r.rule, &r.from, &r.except_from) {
            let paths = texts(r.only.iter().chain(r.packages.iter().flatten()));
            rules.push(Applying {
                rule: &r.rule,
                kind: "allow",
                paths,
                when: Some(&r.when),
            });
        }
    }
    for r in &layers.reaching {
        if applies(&r.rule, &r.from, &r.except_from) {
            rules.push(Applying {
                rule: &r.rule,
                kind: "reaching",
                paths: texts(&r.to),
                when: Some(&r.when),
            });
        }
    }
    for r in &layers.cycles {
        if applies(&r.rule, &r.roots, &[]) {
            rules.push(Applying {
                rule: &r.rule,
                kind: "cycles",
                paths: texts(&r.roots),
                when: None,
            });
        }
    }
    // A module's public API binds every file outside it.
    for r in layers.public_api.iter().filter(|r| on(&r.rule)) {
        rules.push(Applying {
            rule: &r.rule,
            kind: "publicApi",
            paths: texts(&r.modules),
            when: None,
        });
    }
    for r in &layers.tag_rules {
        if applies(&r.rule, &r.from, &[]) {
            let only = r.only.iter().flatten();
            rules.push(Applying {
                rule: &r.rule,
                kind: "tagRules",
                paths: only.chain(&r.not).map(String::as_str).collect(),
                when: None,
            });
        }
    }
    // The owners of a file bind it to the files of its own owners and the shared ones.
    for r in layers.owners.iter().filter(|r| on(&r.rule)) {
        if let Some(owners) = r.codeowners.owners(file) {
            rules.push(Applying {
                rule: &r.rule,
                kind: "owners",
                paths: owners
                    .iter()
                    .map(String::as_str)
                    .chain(texts(&r.shared))
                    .collect(),
                when: None,
            });
        }
    }
    Allowance {
        layer: layer.map(|(_, layer)| layer),
        may_import,
        rules,
    }
}

/// The level of the order of `file` and its layer: the most specific that holds it. An ignored
/// file is in none.
pub fn layer<'a>(layers: &'a Layers, file: &str) -> Option<(usize, &'a str)> {
    if any(&layers.ignore, file) {
        return None;
    }
    layers
        .order
        .iter()
        .enumerate()
        .flat_map(|(level, layers)| layers.iter().map(move |layer| (level, layer)))
        .filter(|(_, layer)| layer.holds(file))
        .max_by_key(|(_, layer)| layer.text.len())
        .map(|(level, layer)| (level, layer.text.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graph(edges: &[(&str, &[&str])]) -> BTreeMap<String, BTreeSet<String>> {
        let targets = |to: &[&str]| to.iter().map(|t| t.to_string()).collect();
        edges
            .iter()
            .map(|(from, to)| (from.to_string(), targets(to)))
            .collect()
    }

    #[test]
    fn leading_keeps_only_the_imports_that_lead_to_a_forbidden_file() {
        // a → b → x is a chain to the forbidden x, and a → c → d leads nowhere, so c loses
        // nothing but a loses c. z → y → x leads back to x, so x keeps its import of z.
        let edges = graph(&[
            ("a", &["b", "c"]),
            ("b", &["x"]),
            ("c", &["d"]),
            ("d", &[]),
            ("x", &["z"]),
            ("y", &["x"]),
            ("z", &["y"]),
        ]);
        let forbidden = |file: &str| file == "x";
        let kept = leading(&edges, &forbidden);
        let expected = graph(&[
            ("a", &["b"]),
            ("b", &["x"]),
            ("c", &[]),
            ("d", &[]),
            ("x", &["z"]),
            ("y", &["x"]),
            ("z", &["y"]),
        ]);
        assert_eq!(kept, expected);
        // The chains to the forbidden files, the only ones reaching reports, stay the same.
        let to_forbidden = |edges| {
            let mut chains = chains(edges, "a", &forbidden);
            chains.retain(|target, _| forbidden(target));
            chains
        };
        assert_eq!(to_forbidden(&kept), to_forbidden(&edges));
    }
}
