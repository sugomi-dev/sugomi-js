//! The rules of every command that checks the project (layers and conventions), and the
//! decisions they keep, read once.

use std::path::Path;

use conventions::config::Conventions;
use layers::config::Layers;
use sugomi_core::decisions::Decision;
use sugomi_core::findings::{Finding, Level};

/// The rules of `sugomi.json`.
pub struct Rules {
    pub layers: Option<Layers>,
    pub conventions: Option<Conventions>,
    pub decisions: Vec<Decision>,
}

/// What a rule says about itself, whatever its command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct About<'a> {
    pub id: &'a str,
    /// `layers` or `conventions`.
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
        Ok(Self {
            layers,
            conventions,
            decisions,
        })
    }

    /// Every rule, layers first.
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
        rules
    }

    /// The findings of every rule in `root`.
    pub fn findings(&self, root: &Path) -> Result<Vec<Finding>, String> {
        let mut findings = Vec::new();
        if let Some(layers) = &self.layers {
            let graph = sugomi_core::graph::Graph::load(root);
            findings.extend(layers::check::check(&graph, layers)?);
        }
        if let Some(conventions) = &self.conventions {
            let project = conventions::check::Project::load(root, &conventions.ignore);
            findings.extend(conventions::check::check(conventions, &project));
        }
        findings.sort_by(|a, b| (&a.file, a.line, &a.rule).cmp(&(&b.file, b.line, &b.rule)));
        Ok(findings)
    }
}
