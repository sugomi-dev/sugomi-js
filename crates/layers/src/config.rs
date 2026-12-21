//! The `layers` section of `sugomi.json`: the order of the layers from the top down, and the
//! rules on imports: what is forbidden, what alone is allowed, what may not be reached even
//! through other files, and where import loops are forbidden.

use std::path::Path;

use globset::{Glob, GlobMatcher};
use schemars::JsonSchema;
use serde::Deserialize;
use sugomi_core::findings::Level;

/// The configuration of `sugomi layers`.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[schemars(rename = "Layers")]
pub struct Config {
    /// The layers from the top down: a file imports the layers below its own, never one above.
    /// A layer is a folder or a file (`service`, `utils/logger.js`) or a glob; a list puts
    /// layers side by side, free to import each other. A file is in the most specific layer
    /// that holds it, and a file in none is not checked against the order.
    #[serde(default)]
    pub order: Vec<Paths>,
    /// Imports the project forbids: of files (`to`) or of packages (`packages`).
    #[serde(default)]
    pub forbid: Vec<Forbid>,
    /// What alone some files may import: anything else is forbidden, even what does not
    /// exist yet.
    #[serde(default)]
    pub allow: Vec<Allow>,
    /// Files that may not reach others even through files in between.
    #[serde(default)]
    pub reaching: Vec<Reaching>,
    /// Folders where no file may sit on an import loop.
    #[serde(default)]
    pub cycles: Vec<Cycles>,
    /// Files neither checked nor counted as imported: `**/__mocks__/**`.
    #[serde(default)]
    pub ignore: Vec<String>,
}

/// One folder, file or glob, or a list of them.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Paths {
    One(String),
    Many(Vec<String>),
}

impl Default for Paths {
    fn default() -> Self {
        Self::Many(Vec::new())
    }
}

impl Paths {
    pub fn list(&self) -> &[String] {
        match self {
            Self::One(path) => std::slice::from_ref(path),
            Self::Many(paths) => paths,
        }
    }
}

/// A rule: what it says about itself (`id`, `level`, `why`, `decision`), then its fields.
macro_rules! rule {
    ($(#[$meta:meta])* $name:ident { $($fields:tt)* }) => {
        $(#[$meta])*
        #[derive(Debug, Deserialize, JsonSchema)]
        #[serde(deny_unknown_fields, rename_all = "camelCase")]
        pub struct $name {
            /// How the report names it; `forbid[0]` and so on when it has none.
            #[serde(default)]
            pub id: Option<String>,
            #[serde(default)]
            pub level: Level,
            /// Why the rule exists, as the report shows it.
            #[serde(default)]
            pub why: Option<String>,
            /// The decision of `decisions` the rule keeps.
            #[serde(default)]
            pub decision: Option<String>,
            $($fields)*
        }

        impl $name {
            fn rule(&self, kind: &str, index: usize) -> Rule {
                Rule {
                    id: self.id.clone().unwrap_or_else(|| format!("{kind}[{index}]")),
                    level: self.level,
                    why: self.why.clone(),
                    decision: self.decision.clone(),
                }
            }
        }
    };
}

rule! {
    /// Imports from the files of `from` to the files of `to`, or of the packages of `packages`,
    /// are forbidden; but in the files of `exceptFrom`, and of the files of `exceptTo`.
    Forbid {
        pub from: Paths,
        #[serde(default)]
        pub to: Paths,
        /// Packages (`axios`, which holds `axios/lib/x`) and builtins (`fs` or `node:fs`).
        #[serde(default)]
        pub packages: Vec<String>,
        #[serde(default)]
        pub except_from: Vec<String>,
        #[serde(default)]
        pub except_to: Vec<String>,
        /// Whether an import of types only counts.
        #[serde(default = "yes")]
        pub include_type_only: bool,
        /// Only the files of `from` that open with one of these directives: `use client`.
        #[serde(default)]
        pub when_declaring: Vec<String>,
        /// Only the files of `from` that open with none of these directives.
        #[serde(default)]
        pub when_not_declaring: Vec<String>,
    }
}

rule! {
    /// The files of `from` import only the files of `only` (and the files of `from` itself), and,
    /// when `packages` is given, only those packages.
    Allow {
        pub from: Paths,
        #[serde(default)]
        pub only: Paths,
        #[serde(default)]
        pub packages: Option<Vec<String>>,
        #[serde(default)]
        pub except_from: Vec<String>,
        #[serde(default = "yes")]
        pub include_type_only: bool,
        #[serde(default)]
        pub when_declaring: Vec<String>,
        #[serde(default)]
        pub when_not_declaring: Vec<String>,
    }
}

rule! {
    /// The files of `from` may not reach the files of `to` through other files; a direct import
    /// is the job of `forbid`.
    Reaching {
        pub from: Paths,
        pub to: Paths,
        #[serde(default)]
        pub except_from: Vec<String>,
        #[serde(default)]
        pub except_to: Vec<String>,
        #[serde(default = "yes")]
        pub include_type_only: bool,
        #[serde(default)]
        pub when_declaring: Vec<String>,
        #[serde(default)]
        pub when_not_declaring: Vec<String>,
    }
}

rule! {
    /// No file of `roots` sits on an import loop.
    Cycles {
        pub roots: Paths,
        #[serde(default = "yes")]
        pub include_type_only: bool,
    }
}

fn yes() -> bool {
    true
}

/// A glob, or else a name that holds itself and what is under it (`service` holds
/// `service/user.js`, `axios` holds `axios/lib/x`).
#[derive(Clone, Debug)]
pub struct Pattern {
    /// As written, without a leading `./` or a trailing `/`.
    pub text: String,
    glob: Option<GlobMatcher>,
}

impl Pattern {
    fn new(text: &str) -> Result<Self, String> {
        let text = text
            .trim_start_matches("./")
            .trim_end_matches('/')
            .to_string();
        let glob = if text.contains(['*', '?', '[', '{']) {
            let glob = Glob::new(&text).map_err(|_| format!("invalid glob `{text}`"))?;
            Some(glob.compile_matcher())
        } else {
            None
        };
        Ok(Self { text, glob })
    }

    pub fn holds(&self, file: &str) -> bool {
        match &self.glob {
            Some(glob) => glob.is_match(file),
            None => file
                .strip_prefix(&self.text)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/')),
        }
    }
}

/// Whether one of `patterns` holds `file`.
pub fn any(patterns: &[Pattern], file: &str) -> bool {
    patterns.iter().any(|pattern| pattern.holds(file))
}

fn patterns(paths: &[String]) -> Result<Vec<Pattern>, String> {
    paths.iter().map(|path| Pattern::new(path)).collect()
}

/// Packages, a builtin under its `node:` name.
fn packages(names: &[String]) -> Result<Vec<Pattern>, String> {
    let names: Vec<String> = names
        .iter()
        .map(|name| sugomi_core::resolve::builtin_name(name))
        .collect();
    patterns(&names)
}

/// What a compiled rule says about itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub id: String,
    pub level: Level,
    pub why: Option<String>,
    pub decision: Option<String>,
}

/// The directives a file must open with (any of `declaring`) and may not (any of
/// `not_declaring`) for a rule to see it as one of its `from`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct When {
    pub declaring: Vec<String>,
    pub not_declaring: Vec<String>,
}

impl When {
    fn new(declaring: &[String], not_declaring: &[String]) -> Self {
        Self {
            declaring: declaring.to_vec(),
            not_declaring: not_declaring.to_vec(),
        }
    }

    /// Whether a file that opens with `directives` is one the rule sees.
    pub fn holds(&self, directives: &std::collections::BTreeSet<String>) -> bool {
        (self.declaring.is_empty() || self.declaring.iter().any(|d| directives.contains(d)))
            && !self.not_declaring.iter().any(|d| directives.contains(d))
    }
}

/// A rule of `forbid`, compiled.
#[derive(Clone, Debug)]
pub struct ForbidRule {
    pub rule: Rule,
    pub when: When,
    pub from: Vec<Pattern>,
    pub to: Vec<Pattern>,
    pub packages: Vec<Pattern>,
    pub except_from: Vec<Pattern>,
    pub except_to: Vec<Pattern>,
    pub include_type_only: bool,
}

/// A rule of `allow`, compiled.
#[derive(Clone, Debug)]
pub struct AllowRule {
    pub rule: Rule,
    pub when: When,
    pub from: Vec<Pattern>,
    pub only: Vec<Pattern>,
    pub packages: Option<Vec<Pattern>>,
    pub except_from: Vec<Pattern>,
    pub include_type_only: bool,
}

/// A rule of `reaching`, compiled.
#[derive(Clone, Debug)]
pub struct ReachingRule {
    pub rule: Rule,
    pub when: When,
    pub from: Vec<Pattern>,
    pub to: Vec<Pattern>,
    pub except_from: Vec<Pattern>,
    pub except_to: Vec<Pattern>,
    pub include_type_only: bool,
}

/// A rule of `cycles`, compiled.
#[derive(Clone, Debug)]
pub struct CyclesRule {
    pub rule: Rule,
    pub roots: Vec<Pattern>,
    pub include_type_only: bool,
}

/// The `layers` section, compiled.
#[derive(Clone, Debug)]
pub struct Layers {
    /// The layers from the top down, those side by side together.
    pub order: Vec<Vec<Pattern>>,
    pub forbid: Vec<ForbidRule>,
    pub allow: Vec<AllowRule>,
    pub reaching: Vec<ReachingRule>,
    pub cycles: Vec<CyclesRule>,
    pub ignore: Vec<Pattern>,
}

impl Layers {
    /// These layers with the rule `id` alone, and no order: what checking that rule needs.
    pub fn only(&self, id: &str) -> Self {
        Self {
            order: Vec::new(),
            forbid: self
                .forbid
                .iter()
                .filter(|r| r.rule.id == id)
                .cloned()
                .collect(),
            allow: self
                .allow
                .iter()
                .filter(|r| r.rule.id == id)
                .cloned()
                .collect(),
            reaching: self
                .reaching
                .iter()
                .filter(|r| r.rule.id == id)
                .cloned()
                .collect(),
            cycles: self
                .cycles
                .iter()
                .filter(|r| r.rule.id == id)
                .cloned()
                .collect(),
            ignore: self.ignore.clone(),
        }
    }

    /// Reads the `layers` section of the `sugomi.json` at `root`, and checks that its rules
    /// keep decisions it declares.
    pub fn load(root: &Path) -> Result<Self, String> {
        let section =
            sugomi_core::config::section(root, "layers").map_err(|error| error.to_string())?;
        let invalid = |reason: String| format!("invalid sugomi.json: layers: {reason}");
        let config: Config =
            serde_json::from_value(section).map_err(|error| invalid(error.to_string()))?;
        let layers = Self::compile(&config).map_err(invalid)?;
        let rules = layers.rules();
        let named = rules
            .iter()
            .filter_map(|rule| Some((rule.id.as_str(), rule.decision.as_deref()?)));
        sugomi_core::decisions::check(&sugomi_core::decisions::load(root)?, named)?;
        Ok(layers)
    }

    /// Every rule, with what it says about itself.
    pub fn rules(&self) -> Vec<&Rule> {
        let forbid = self.forbid.iter().map(|r| &r.rule);
        let allow = self.allow.iter().map(|r| &r.rule);
        let reaching = self.reaching.iter().map(|r| &r.rule);
        let cycles = self.cycles.iter().map(|r| &r.rule);
        forbid.chain(allow).chain(reaching).chain(cycles).collect()
    }

    fn compile(config: &Config) -> Result<Self, String> {
        let order = config
            .order
            .iter()
            .map(|level| patterns(level.list()))
            .collect::<Result<_, _>>()?;
        let forbid = (config.forbid.iter().enumerate())
            .map(|(index, rule)| {
                Ok(ForbidRule {
                    rule: rule.rule("forbid", index),
                    when: When::new(&rule.when_declaring, &rule.when_not_declaring),
                    from: patterns(rule.from.list())?,
                    to: patterns(rule.to.list())?,
                    packages: packages(&rule.packages)?,
                    except_from: patterns(&rule.except_from)?,
                    except_to: patterns(&rule.except_to)?,
                    include_type_only: rule.include_type_only,
                })
            })
            .collect::<Result<_, String>>()?;
        let allow = (config.allow.iter().enumerate())
            .map(|(index, rule)| {
                Ok(AllowRule {
                    rule: rule.rule("allow", index),
                    when: When::new(&rule.when_declaring, &rule.when_not_declaring),
                    from: patterns(rule.from.list())?,
                    only: patterns(rule.only.list())?,
                    packages: rule.packages.as_deref().map(packages).transpose()?,
                    except_from: patterns(&rule.except_from)?,
                    include_type_only: rule.include_type_only,
                })
            })
            .collect::<Result<_, String>>()?;
        let reaching = (config.reaching.iter().enumerate())
            .map(|(index, rule)| {
                Ok(ReachingRule {
                    rule: rule.rule("reaching", index),
                    when: When::new(&rule.when_declaring, &rule.when_not_declaring),
                    from: patterns(rule.from.list())?,
                    to: patterns(rule.to.list())?,
                    except_from: patterns(&rule.except_from)?,
                    except_to: patterns(&rule.except_to)?,
                    include_type_only: rule.include_type_only,
                })
            })
            .collect::<Result<_, String>>()?;
        let cycles = (config.cycles.iter().enumerate())
            .map(|(index, rule)| {
                Ok(CyclesRule {
                    rule: rule.rule("cycles", index),
                    roots: patterns(rule.roots.list())?,
                    include_type_only: rule.include_type_only,
                })
            })
            .collect::<Result<_, String>>()?;
        let layers = Self {
            order,
            forbid,
            allow,
            reaching,
            cycles,
            ignore: patterns(&config.ignore)?,
        };
        let mut ids = std::collections::BTreeSet::new();
        if let Some(twice) = layers
            .rules()
            .into_iter()
            .find(|rule| !ids.insert(&rule.id))
        {
            return Err(format!("the id `{}` names two rules", twice.id));
        }
        Ok(layers)
    }
}
