//! The rules of every command that checks the project (layers and conventions), and the
//! decisions they keep, read once.

use std::path::Path;

use conventions::config::Conventions;
use layers::config::Layers;
use sugomi_core::decisions::Decision;
use sugomi_core::findings::{Finding, Level};

/// Whether every source must be some rule's responsibility: `closed`, or `open` (the default).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Open,
    Closed,
}

/// The `governance` of `sugomi.json`: `"closed"` makes each source no rule governs (and nothing
/// ignores) a finding of the rule `governance`; the long form gives those findings a level, so
/// a project can watch the number fall before it gates on it. A preset cannot set it.
#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
#[serde(untagged)]
pub enum Governance {
    Mode(Mode),
    Long {
        mode: Mode,
        #[serde(default)]
        level: Level,
    },
}

/// The id the findings of governance report under, which no rule may take.
pub const GOVERNANCE: &str = "governance";

/// The rules of `sugomi.json`.
pub struct Rules {
    /// The level of the findings of governance, when it is closed.
    pub governance: Option<Level>,
    pub layers: Option<Layers>,
    pub conventions: Option<Conventions>,
    /// The budgets of `metrics`.
    pub metrics: Option<Vec<crate::metrics::Rule>>,
    pub decisions: Vec<Decision>,
}

/// What a rule says about itself, whatever its command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct About<'a> {
    pub id: &'a str,
    /// `layers`, `conventions` or `metrics`.
    pub command: &'static str,
    /// `forbid`, `spec-pair`...
    pub kind: &'static str,
    pub level: Level,
    pub why: Option<&'a str>,
    pub decision: Option<&'a str>,
    /// What it governs: the files of `from`, or the directories of `roots`, as written.
    pub scope: Vec<&'a str>,
}

fn texts(patterns: &[layers::config::Pattern]) -> Vec<&str> {
    patterns.iter().map(|p| p.text.as_str()).collect()
}

fn has(root: &Path, section: &str) -> bool {
    sugomi_core::config::section(root, section).is_ok()
}

impl Rules {
    /// The rules of the `sugomi.json` at `root`; a command without its section has none.
    pub fn load(root: &Path) -> Result<Self, String> {
        let decisions = sugomi_core::decisions::load(root)?;
        let layers = has(root, "layers")
            .then(|| Layers::load(root))
            .transpose()?;
        let conventions = (has(root, "conventions"))
            .then(|| Conventions::load(root))
            .transpose()?;
        let metrics = crate::metrics::load(root)?;
        let named = (metrics.iter().flatten())
            .filter_map(|rule| Some((rule.id.as_str(), rule.decision.as_deref()?)));
        sugomi_core::decisions::check(&decisions, named)?;
        let governance = match sugomi_core::config::section(root, GOVERNANCE) {
            Ok(section) => match serde_json::from_value(section) {
                Ok(Governance::Mode(Mode::Closed)) => Some(Level::Error),
                Ok(Governance::Long {
                    mode: Mode::Closed,
                    level,
                }) => Some(level),
                Ok(_) => None,
                Err(error) => return Err(format!("invalid sugomi.json: governance: {error}")),
            },
            Err(_) => None,
        };
        let rules = Self {
            governance: governance.filter(|level| *level != Level::Off),
            layers,
            conventions,
            metrics,
            decisions,
        };
        if rules.about().iter().any(|rule| rule.id == GOVERNANCE) {
            return Err(format!(
                "invalid sugomi.json: the id `{GOVERNANCE}` is the findings of governance, and no \
                 rule may take it"
            ));
        }
        Ok(rules)
    }

    /// Every rule: layers, conventions, then metrics.
    pub fn about(&self) -> Vec<About<'_>> {
        let mut rules = Vec::new();
        if let Some(layers) = &self.layers {
            let kinds = (layers
                .forbid
                .iter()
                .map(|r| (&r.rule, "forbid", texts(&r.from))))
            .chain(
                layers
                    .allow
                    .iter()
                    .map(|r| (&r.rule, "allow", texts(&r.from))),
            )
            .chain(
                layers
                    .reaching
                    .iter()
                    .map(|r| (&r.rule, "reaching", texts(&r.from))),
            )
            .chain(
                layers
                    .cycles
                    .iter()
                    .map(|r| (&r.rule, "cycles", texts(&r.roots))),
            )
            .chain((layers.public_api.iter()).map(|r| (&r.rule, "publicApi", texts(&r.modules))))
            .chain((layers.tag_rules.iter()).map(|r| (&r.rule, "tagRules", texts(&r.from))))
            .chain(
                (layers.owners.iter())
                    .map(|r| (&r.rule, "owners", vec![r.codeowners.path.as_str()])),
            );
            for (rule, kind, scope) in kinds {
                rules.push(About {
                    id: &rule.id,
                    command: "layers",
                    kind,
                    level: rule.level,
                    why: rule.why.as_deref(),
                    decision: rule.decision.as_deref(),
                    scope,
                });
            }
        }
        for rule in self.conventions.iter().flat_map(|c| &c.rules) {
            rules.push(About {
                id: &rule.id,
                command: "conventions",
                kind: rule.check.kind(),
                level: rule.level,
                why: rule.why.as_deref(),
                decision: rule.decision.as_deref(),
                scope: rule.roots.text.iter().map(String::as_str).collect(),
            });
        }
        for rule in self.metrics.iter().flatten() {
            rules.push(About {
                id: &rule.id,
                command: "metrics",
                kind: "budget",
                level: rule.level,
                why: rule.why.as_deref(),
                decision: rule.decision.as_deref(),
                scope: vec![rule.modules.as_str()],
            });
        }
        rules
    }

    /// Whether some rule governs `file`, or an ignore leaves it out on purpose.
    pub fn governs(&self, file: &str) -> bool {
        let dirs = crate::check::ancestors(file);
        let layers = self.layers.iter().any(|layers| {
            let any = |patterns: &[layers::config::Pattern]| layers::config::any(patterns, file);
            any(&layers.ignore)
                || layers.order.iter().any(|level| any(level))
                || layers.forbid.iter().any(|r| any(&r.from))
                || layers.allow.iter().any(|r| any(&r.from))
                || layers.reaching.iter().any(|r| any(&r.from))
                || layers.cycles.iter().any(|r| any(&r.roots))
                || layers.public_api.iter().any(|r| any(&r.modules))
                || layers.tags.iter().any(|(path, _)| path.holds(file))
                || (layers.owners.iter()).any(|r| r.codeowners.owners(file).is_some())
        });
        let conventions = self.conventions.iter().any(|conventions| {
            conventions.ignore.holds(file)
                || (conventions.rules.iter())
                    .any(|rule| dirs.iter().any(|dir| rule.roots.holds(dir)))
        });
        let metrics = (self.metrics.iter().flatten())
            .any(|rule| rule.modules == "." || crate::check::concerns(&rule.modules, file));
        layers || conventions || metrics
    }

    /// The findings of every rule in `root`.
    pub fn findings(&self, root: &Path) -> Result<Vec<Finding>, String> {
        let mut findings = Vec::new();
        let graph = (self.layers.is_some() || self.governance.is_some() || self.metrics.is_some())
            .then(|| sugomi_core::graph::Graph::load(root));
        if let (Some(layers), Some(graph)) = (&self.layers, &graph) {
            findings.extend(layers::check::check(graph, layers)?);
        }
        if let (Some(level), Some(graph)) = (self.governance, &graph) {
            for file in graph.modules.keys().filter(|file| !self.governs(file)) {
                findings.push(Finding {
                    rule: GOVERNANCE.into(),
                    level,
                    file: file.clone(),
                    line: None,
                    message: "is governed by no rule".into(),
                    why: Some(
                        "governance is closed: each source is some rule's responsibility, or \
                         ignored on purpose"
                            .into(),
                    ),
                    decision: None,
                    import: None,
                });
            }
        }
        if let (Some(budgets), Some(graph)) = (&self.metrics, &graph) {
            findings.extend(crate::metrics::check(graph, budgets));
        }
        if let Some(conventions) = &self.conventions {
            let project = conventions::check::Project::load(root, &conventions.ignore);
            findings.extend(conventions::check::check(conventions, &project));
        }
        findings.sort_by(|a, b| (&a.file, a.line, &a.rule).cmp(&(&b.file, b.line, &b.rule)));
        Ok(findings)
    }
}
