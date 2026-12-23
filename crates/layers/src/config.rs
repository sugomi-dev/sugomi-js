//! The `layers` section of `sugomi.json`: the order of the layers from the top down, and the
//! rules on imports: what is forbidden, what alone is allowed, what may not be reached even
//! through other files, and where import loops are forbidden.

use std::collections::BTreeMap;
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
    /// Modules that files outside them may import only through their entry files.
    #[serde(default)]
    pub public_api: Vec<PublicApi>,
    /// The tags of the files each path holds: `{ "src/billing": ["scope:billing"] }`. A file
    /// has the tags of every path that holds it.
    #[serde(default)]
    pub tags: BTreeMap<String, Vec<String>>,
    /// What the files of a tag may import, by the tags of the imported file.
    #[serde(default)]
    pub tag_rules: Vec<TagRules>,
    /// The teams of CODEOWNERS: a file may not import one another team owns.
    #[serde(default)]
    pub owners: Option<Owners>,
    /// Files neither checked nor counted as imported: `**/__mocks__/**`.
    #[serde(default)]
    pub ignore: Vec<String>,
}

/// One folder, file or glob, or a list of them. A folder written `<name>` in `from` captures
/// any one folder, which the same `<name>` stands for in `to`, `exceptTo` and `only`.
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
        /// Only the imports made with `import()` (`true`), or only the others (`false`).
        #[serde(default)]
        pub dynamic: Option<bool>,
        /// Whether an import that resolves to no file, a package nor a builtin breaks it.
        #[serde(default)]
        pub unresolvable: bool,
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
        /// Only the loops whose every file is one of these are reported: `src/index.ts` for
        /// the loops through a barrel.
        #[serde(default)]
        pub via_only: Vec<String>,
        /// Only the loops with no file of these are reported: `src/generated`.
        #[serde(default)]
        pub via_not: Vec<String>,
    }
}

rule! {
    /// From outside a module of `modules`, only its `entry` files may be imported; the files
    /// of a module import each other freely.
    PublicApi {
        /// The modules: folders, as `src/billing`, or one folder each with a capture, as
        /// `src/features/<f>`.
        pub modules: Paths,
        /// The entry files, as paths or globs inside the module: `index.ts`, `public/**`.
        pub entry: Vec<String>,
        #[serde(default = "yes")]
        pub include_type_only: bool,
    }
}

rule! {
    /// The files of `tag` may import only files with one of `onlyTags`, and none with one of
    /// `notTags`; a file with no tag has none of `onlyTags`. Files that one path of `tags`
    /// holds import each other freely.
    TagRules {
        pub tag: String,
        #[serde(default)]
        pub only_tags: Option<Vec<String>>,
        #[serde(default)]
        pub not_tags: Vec<String>,
        #[serde(default = "yes")]
        pub include_type_only: bool,
    }
}

rule! {
    /// A file may not import one that CODEOWNERS gives other owners, but the files of
    /// `shared`; a file nobody owns is free.
    Owners {
        /// What every team may import: `src/shared`.
        #[serde(default)]
        pub shared: Vec<String>,
        #[serde(default = "yes")]
        pub include_type_only: bool,
    }
}

fn yes() -> bool {
    true
}

/// A glob, or else a name that holds itself and what is under it (`service` holds
/// `service/user.js`, `axios` holds `axios/lib/x`). A folder or file written `<name>` is a
/// capture: it matches any one, and names it for the other paths of the rule.
#[derive(Clone, Debug)]
pub struct Pattern {
    /// As written, without a leading `./` or a trailing `/`.
    pub text: String,
    glob: Option<GlobMatcher>,
    /// The captures, by the place of their folder in the path.
    captures: Vec<(usize, String)>,
}

/// The folders and files a capture of `from` names, by the name of the capture.
pub type Captured = BTreeMap<String, String>;

impl Pattern {
    fn new(text: &str) -> Result<Self, String> {
        let text = text
            .trim_start_matches("./")
            .trim_end_matches('/')
            .to_string();
        let mut captures = Vec::new();
        let mut wild = text.clone();
        for (place, part) in text.split('/').enumerate() {
            let Some(start) = part.find('<') else {
                continue;
            };
            let name = part
                .strip_prefix('<')
                .and_then(|rest| rest.strip_suffix('>'))
                .filter(|name| !name.contains(['<', '>']) && start == 0)
                .ok_or_else(|| {
                    format!(
                        "`{text}` captures part of a folder; a capture is a whole folder or file"
                    )
                })?;
            if text.split('/').take(place).any(|part| part.contains("**")) {
                return Err(format!(
                    "`<{name}>` in `{text}` comes after `**`, so it has no place to capture"
                ));
            }
            captures.push((place, name.to_string()));
            wild = wild.replacen(part, "*", 1);
        }
        let glob = match (wild.contains(['*', '?', '[', '{']), captures.is_empty()) {
            (false, _) => None,
            // A capture stands for a folder, which holds what is under it as a name does.
            (true, false) if !text.contains(['*', '?', '[', '{']) => {
                Some(format!("{{{wild},{wild}/**}}"))
            }
            (true, _) => Some(wild),
        };
        let glob = glob
            .map(|glob| Glob::new(&glob).map(|g| g.compile_matcher()))
            .transpose()
            .map_err(|_| format!("invalid glob `{text}`"))?;
        Ok(Self {
            text,
            glob,
            captures,
        })
    }

    /// The names of the captures it uses.
    pub fn captures(&self) -> impl Iterator<Item = &str> {
        self.captures.iter().map(|(_, name)| name.as_str())
    }

    /// What its captures name in `file`, which it holds.
    fn captured(&self, file: &str) -> Captured {
        let parts: Vec<&str> = file.split('/').collect();
        (self.captures.iter())
            .map(|(place, name)| (name.clone(), parts[*place].to_string()))
            .collect()
    }

    /// Whether it holds `file`, with its captures standing for what `captured` names; one it
    /// does not name stands for any folder.
    pub fn holds_as(&self, captured: &Captured, file: &str) -> bool {
        // A capture has a place of its own, before any `**`: the folder there is the one it
        // names, and the pattern as compiled holds the rest.
        let mut parts = file.split('/');
        let mut at = 0;
        self.holds(file)
            && self.captures.iter().all(|(place, name)| {
                captured.get(name).is_none_or(|value| {
                    let part = parts.nth(place - at);
                    at = place + 1;
                    part == Some(value.as_str())
                })
            })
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

/// What the first of `from` that holds `file` captures in it.
pub fn captured(from: &[Pattern], file: &str) -> Captured {
    (from.iter())
        .find(|pattern| pattern.holds(file))
        .map_or_else(Captured::new, |pattern| pattern.captured(file))
}

/// Whether one of `patterns` holds `file`, with their captures standing for `captured`.
pub fn any_as(patterns: &[Pattern], captured: &Captured, file: &str) -> bool {
    patterns
        .iter()
        .any(|pattern| pattern.holds_as(captured, file))
}

/// That each capture of `targets` is one of `from`, which every path of `from` captures.
fn captures_of(id: &str, from: &[Pattern], targets: &[&[Pattern]]) -> Result<(), String> {
    for pattern in targets.iter().copied().flatten() {
        for name in pattern.captures() {
            if !from
                .iter()
                .all(|from| from.captures().any(|own| own == name))
            {
                return Err(format!(
                    "{id}: `<{name}>` in `{}` is captured by no path of from",
                    pattern.text
                ));
            }
        }
    }
    Ok(())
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
    /// Only the imports made with `import()` (`true`), or only the others (`false`).
    pub dynamic: Option<bool>,
    /// Whether an import that resolves to nothing breaks it.
    pub unresolvable: bool,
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
    pub via_only: Vec<Pattern>,
    pub via_not: Vec<Pattern>,
}

/// A rule of `publicApi`, compiled.
#[derive(Clone, Debug)]
pub struct PublicApiRule {
    pub rule: Rule,
    pub modules: Vec<Pattern>,
    /// The entry files as written, and matched against the path inside the module.
    pub entry: Vec<String>,
    entry_globs: Vec<GlobMatcher>,
    pub include_type_only: bool,
}

impl PublicApiRule {
    /// The folder of the module that holds `file`, if one does: as deep as the path of the
    /// module, and a file under it rather than the folder itself.
    pub fn module_of(&self, file: &str) -> Option<String> {
        let parts: Vec<&str> = file.split('/').collect();
        self.modules.iter().find_map(|module| {
            let depth = module.text.split('/').count();
            let folder = parts
                .get(..depth)
                .filter(|_| parts.len() > depth)?
                .join("/");
            module.holds(&folder).then_some(folder)
        })
    }

    /// The folder of the module whose public API the import of `target` by `file` goes past:
    /// `target` is in a module, `file` is outside it, and `target` is no entry file.
    pub fn passed(&self, file: &str, target: &str) -> Option<String> {
        let module = self.module_of(target)?;
        let inside = &target[module.len() + 1..];
        let outside = !file.starts_with(&format!("{module}/"));
        (outside && !self.entry_globs.iter().any(|entry| entry.is_match(inside))).then_some(module)
    }
}

/// A rule of `tagRules`, compiled.
#[derive(Clone, Debug)]
pub struct TagRule {
    pub rule: Rule,
    pub tag: String,
    /// The paths of `tags` that give `tag`: the files the rule binds.
    pub from: Vec<Pattern>,
    pub only: Option<Vec<String>>,
    pub not: Vec<String>,
    pub include_type_only: bool,
}

impl TagRule {
    /// What is wrong with the import of `target` by `file`, if this rule refuses it: `file`
    /// has its tag, no one path of `tags` holds both, and `target` has none of `only` or one
    /// of `not`.
    pub fn refuses(&self, layers: &Layers, file: &str, target: &str) -> Option<String> {
        let together = layers
            .tags
            .iter()
            .any(|(p, _)| p.holds(file) && p.holds(target));
        if together || !any(&self.from, file) {
            return None;
        }
        let tags = layers.tags_of(target);
        let tagged = match tags.is_empty() {
            true => "nothing".to_string(),
            false => tags.iter().copied().collect::<Vec<_>>().join(", "),
        };
        let tag = &self.tag;
        if let Some(only) = &self.only
            && !only.iter().any(|t| tags.contains(t.as_str()))
        {
            let only = only.join(", ");
            return Some(format!(
                "imports {target}, tagged {tagged}: {tag} may import only {only}"
            ));
        }
        let not: Vec<&str> = (self.not.iter())
            .filter(|t| tags.contains(t.as_str()))
            .map(String::as_str)
            .collect();
        (!not.is_empty()).then(|| {
            let not = not.join(", ");
            format!("imports {target}, tagged {tagged}: {tag} may not import {not}")
        })
    }
}

/// The rule of `owners`, compiled.
#[derive(Clone, Debug)]
pub struct OwnersRule {
    pub rule: Rule,
    pub shared: Vec<Pattern>,
    pub include_type_only: bool,
    /// The project's CODEOWNERS, read by `Layers::load`.
    pub codeowners: crate::owners::Codeowners,
}

impl OwnersRule {
    /// What is wrong with the import of `target` by `file`, if this rule refuses it: both have
    /// owners, not the same, and `target` is not shared.
    pub fn refuses(&self, file: &str, target: &str) -> Option<String> {
        let from = self.codeowners.owners(file)?;
        let to = self.codeowners.owners(target)?;
        (from != to && !any(&self.shared, target)).then(|| {
            let (from, to) = (from.join(" "), to.join(" "));
            format!("imports {target}, owned by {to}, from a file owned by {from}")
        })
    }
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
    pub public_api: Vec<PublicApiRule>,
    /// Each path of `tags`, with the tags it gives.
    pub tags: Vec<(Pattern, Vec<String>)>,
    pub tag_rules: Vec<TagRule>,
    pub owners: Option<OwnersRule>,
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
            public_api: (self.public_api.iter())
                .filter(|r| r.rule.id == id)
                .cloned()
                .collect(),
            tags: self.tags.clone(),
            owners: self.owners.clone().filter(|r| r.rule.id == id),
            tag_rules: (self.tag_rules.iter())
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
        let mut layers = Self::compile(&config).map_err(invalid)?;
        if let Some(owners) = &mut layers.owners {
            owners.codeowners = crate::owners::Codeowners::load(root).ok_or_else(|| {
                invalid("owners: there is no CODEOWNERS in .github, the root or docs".into())
            })?;
        }
        let rules = layers.rules();
        let named = rules
            .iter()
            .filter_map(|rule| Some((rule.id.as_str(), rule.decision.as_deref()?)));
        sugomi_core::decisions::check(&sugomi_core::decisions::load(root)?, named)?;
        Ok(layers)
    }

    /// The tags of `file`: those of every path of `tags` that holds it.
    pub fn tags_of(&self, file: &str) -> std::collections::BTreeSet<&str> {
        (self.tags.iter())
            .filter(|(path, _)| path.holds(file))
            .flat_map(|(_, tags)| tags.iter().map(String::as_str))
            .collect()
    }

    /// Every rule, with what it says about itself.
    pub fn rules(&self) -> Vec<&Rule> {
        let forbid = self.forbid.iter().map(|r| &r.rule);
        let allow = self.allow.iter().map(|r| &r.rule);
        let reaching = self.reaching.iter().map(|r| &r.rule);
        let cycles = self.cycles.iter().map(|r| &r.rule);
        let public_api = self.public_api.iter().map(|r| &r.rule);
        let tag_rules = self.tag_rules.iter().map(|r| &r.rule);
        let owners = self.owners.iter().map(|r| &r.rule);
        (forbid.chain(allow).chain(reaching).chain(cycles))
            .chain(public_api)
            .chain(tag_rules)
            .chain(owners)
            .collect()
    }

    fn compile(config: &Config) -> Result<Self, String> {
        let order = config
            .order
            .iter()
            .map(|level| patterns(level.list()))
            .collect::<Result<_, _>>()?;
        let forbid = (config.forbid.iter().enumerate())
            .map(|(index, rule)| {
                let rule_of = rule.rule("forbid", index);
                let of = |e: String| format!("{}: {e}", rule_of.id);
                let from = patterns(rule.from.list()).map_err(of)?;
                let to = patterns(rule.to.list()).map_err(of)?;
                let except_to = patterns(&rule.except_to).map_err(of)?;
                captures_of(&rule_of.id, &from, &[&to, &except_to])?;
                Ok(ForbidRule {
                    rule: rule_of,
                    when: When::new(&rule.when_declaring, &rule.when_not_declaring),
                    from,
                    to,
                    packages: packages(&rule.packages)?,
                    except_from: patterns(&rule.except_from)?,
                    except_to,
                    include_type_only: rule.include_type_only,
                    dynamic: rule.dynamic,
                    unresolvable: rule.unresolvable,
                })
            })
            .collect::<Result<_, String>>()?;
        let allow = (config.allow.iter().enumerate())
            .map(|(index, rule)| {
                let rule_of = rule.rule("allow", index);
                let of = |e: String| format!("{}: {e}", rule_of.id);
                let from = patterns(rule.from.list()).map_err(of)?;
                let only = patterns(rule.only.list()).map_err(of)?;
                captures_of(&rule_of.id, &from, &[&only])?;
                Ok(AllowRule {
                    rule: rule_of,
                    when: When::new(&rule.when_declaring, &rule.when_not_declaring),
                    from,
                    only,
                    packages: rule.packages.as_deref().map(packages).transpose()?,
                    except_from: patterns(&rule.except_from)?,
                    include_type_only: rule.include_type_only,
                })
            })
            .collect::<Result<_, String>>()?;
        let reaching = (config.reaching.iter().enumerate())
            .map(|(index, rule)| {
                let rule_of = rule.rule("reaching", index);
                let of = |e: String| format!("{}: {e}", rule_of.id);
                let from = patterns(rule.from.list()).map_err(of)?;
                let to = patterns(rule.to.list()).map_err(of)?;
                let except_to = patterns(&rule.except_to).map_err(of)?;
                captures_of(&rule_of.id, &from, &[&to, &except_to])?;
                Ok(ReachingRule {
                    rule: rule_of,
                    when: When::new(&rule.when_declaring, &rule.when_not_declaring),
                    from,
                    to,
                    except_from: patterns(&rule.except_from)?,
                    except_to,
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
                    via_only: patterns(&rule.via_only)?,
                    via_not: patterns(&rule.via_not)?,
                })
            })
            .collect::<Result<_, String>>()?;
        let public_api = (config.public_api.iter().enumerate())
            .map(|(index, rule)| {
                let rule_of = rule.rule("publicApi", index);
                let modules = patterns(rule.modules.list())?;
                if let Some(deep) = modules.iter().find(|m| m.text.contains("**")) {
                    return Err(format!(
                        "{}: `{}` holds no one folder: a module is a folder, and `**` goes any depth",
                        rule_of.id, deep.text
                    ));
                }
                let entry_globs = (rule.entry.iter())
                    .map(|entry| {
                        globset::GlobBuilder::new(entry)
                            .literal_separator(true)
                            .build()
                            .map(|glob| glob.compile_matcher())
                            .map_err(|_| format!("invalid glob `{entry}`"))
                    })
                    .collect::<Result<_, _>>()?;
                Ok(PublicApiRule {
                    rule: rule_of,
                    modules,
                    entry: rule.entry.clone(),
                    entry_globs,
                    include_type_only: rule.include_type_only,
                })
            })
            .collect::<Result<_, String>>()?;
        let tags: Vec<(Pattern, Vec<String>)> = (config.tags.iter())
            .map(|(path, tags)| Ok((Pattern::new(path)?, tags.clone())))
            .collect::<Result<_, String>>()?;
        let tag_rules = (config.tag_rules.iter().enumerate())
            .map(|(index, rule)| {
                let rule_of = rule.rule("tagRules", index);
                let named = std::iter::once(&rule.tag)
                    .chain(rule.only_tags.iter().flatten())
                    .chain(&rule.not_tags);
                for tag in named {
                    if !tags.iter().any(|(_, given)| given.contains(tag)) {
                        let id = &rule_of.id;
                        return Err(format!("{id}: no path of tags gives the tag `{tag}`"));
                    }
                }
                let from = (tags.iter())
                    .filter(|(_, given)| given.contains(&rule.tag))
                    .map(|(path, _)| path.clone())
                    .collect();
                Ok(TagRule {
                    rule: rule_of,
                    tag: rule.tag.clone(),
                    from,
                    only: rule.only_tags.clone(),
                    not: rule.not_tags.clone(),
                    include_type_only: rule.include_type_only,
                })
            })
            .collect::<Result<_, String>>()?;
        let owners = (config.owners.as_ref())
            .map(|rule| {
                Ok::<_, String>(OwnersRule {
                    rule: Rule {
                        id: rule.id.clone().unwrap_or_else(|| "owners".into()),
                        ..rule.rule("owners", 0)
                    },
                    shared: patterns(&rule.shared)?,
                    include_type_only: rule.include_type_only,
                    codeowners: Default::default(),
                })
            })
            .transpose()?;
        let layers = Self {
            order,
            forbid,
            allow,
            reaching,
            cycles,
            public_api,
            tags,
            tag_rules,
            owners,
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
