//! The `conventions` section of `sugomi.json`: its rules, and the directories and files they
//! leave out.

use std::path::Path;

use globset::{GlobBuilder, GlobMatcher};
use regex::Regex;
use schemars::JsonSchema;
use serde::Deserialize;
use sugomi_core::findings::Level;

/// The configuration of `sugomi conventions`.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[schemars(rename = "Conventions")]
pub struct Config {
    /// The rules, each of a `type`.
    #[serde(default)]
    pub rules: Vec<RuleConfig>,
    /// Directories the structure rules leave out, by the start of their name or by glob.
    #[serde(default)]
    pub skip_dirs: SkipDirs,
    /// Files no rule sees: `**/build/**`.
    #[serde(default)]
    pub ignore: Vec<String>,
}

/// Directories the structure rules leave out: those whose name starts with one of `prefixes`
/// (`_helpers`), and those `globs` match. Their files are still checked by the other rules.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SkipDirs {
    #[serde(default = "underscore")]
    pub prefixes: Vec<String>,
    #[serde(default)]
    pub globs: Vec<String>,
}

impl Default for SkipDirs {
    fn default() -> Self {
        Self {
            prefixes: underscore(),
            globs: Vec::new(),
        }
    }
}

fn underscore() -> Vec<String> {
    vec!["_".into()]
}

/// One glob or a list of them.
#[derive(Debug, Clone, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Globs {
    One(String),
    Many(Vec<String>),
}

impl Default for Globs {
    fn default() -> Self {
        Self::Many(Vec::new())
    }
}

impl Globs {
    pub fn list(&self) -> &[String] {
        match self {
            Self::One(glob) => std::slice::from_ref(glob),
            Self::Many(globs) => globs,
        }
    }
}

/// A rule: what it says about itself, the directories it governs, and what it asks of them.
macro_rules! rule {
    ($(#[$meta:meta])* $name:ident { $($fields:tt)* }) => {
        $(#[$meta])*
        #[derive(Debug, Deserialize, JsonSchema)]
        #[serde(deny_unknown_fields, rename_all = "camelCase")]
        pub struct $name {
            /// How the report names it; `<type>[0]` and so on when it has none.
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
            /// The directories it governs, as globs: `src/*` is each folder of `src`, `src/**`
            /// is `src` and every folder under it.
            pub roots: Globs,
            $($fields)*
        }
    };
}

/// A rule of `conventions`, by its `type`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum RuleConfig {
    Structure(Structure),
    Presence(Presence),
    SpecPair(SpecPair),
    Naming(Naming),
    CallObligation(CallObligation),
    NoPassthrough(NoPassthrough),
    Chokepoint(Chokepoint),
}

impl RuleConfig {
    fn about(
        &self,
    ) -> (
        &Option<String>,
        Level,
        &Option<String>,
        &Option<String>,
        &Globs,
    ) {
        match self {
            Self::Structure(r) => (&r.id, r.level, &r.why, &r.decision, &r.roots),
            Self::Presence(r) => (&r.id, r.level, &r.why, &r.decision, &r.roots),
            Self::SpecPair(r) => (&r.id, r.level, &r.why, &r.decision, &r.roots),
            Self::Naming(r) => (&r.id, r.level, &r.why, &r.decision, &r.roots),
            Self::CallObligation(r) => (&r.id, r.level, &r.why, &r.decision, &r.roots),
            Self::NoPassthrough(r) => (&r.id, r.level, &r.why, &r.decision, &r.roots),
            Self::Chokepoint(r) => (&r.id, r.level, &r.why, &r.decision, &r.roots),
        }
    }
}

rule! {
    /// The folders and files a directory may hold.
    Structure {
        /// The folders it may hold; `[]` is none, and leaving it out is any.
        #[serde(default)]
        allowed_subfolders: Option<Vec<String>>,
        /// Folders it holds that are only warned about: a debt.
        #[serde(default)]
        warn_subfolders: Vec<String>,
        /// Regexes, any of which a folder's name may match instead of being listed.
        #[serde(default)]
        subfolder_patterns: Vec<String>,
        /// Regexes, one of which each file's name must match; `[]` is no file.
        #[serde(default)]
        filename_patterns: Option<Vec<String>>,
    }
}

rule! {
    /// The files a directory must hold, and those it may not.
    Presence {
        /// Names of files it must hold.
        #[serde(default)]
        require: Vec<String>,
        /// Regexes, each of which a file of it must match.
        #[serde(default)]
        require_any: Vec<String>,
        /// Names of files it may not hold.
        #[serde(default)]
        forbid: Vec<String>,
    }
}

rule! {
    /// Each source file of some folders has a spec beside it.
    SpecPair {
        /// The folders of each directory, with what is under them (`calcs`), or `.` for the
        /// directory's own files.
        #[serde(default = "here")]
        subfolders: Vec<String>,
        /// What names a spec: `<name>.<marker>.<ext>`.
        #[serde(default = "markers")]
        spec_markers: Vec<String>,
        /// Folders beside the file where its spec may be too: `__tests__`.
        #[serde(default)]
        spec_dirs: Vec<String>,
        /// Whether a file that exports only types needs no spec.
        #[serde(default)]
        skip_type_only: bool,
        /// Whether the spec must call `it` or `test`.
        #[serde(default)]
        require_non_empty_spec: bool,
        /// Files that need no spec.
        #[serde(default)]
        ignore_files: Vec<String>,
    }
}

rule! {
    /// Each file exports a name made of its own name and its folder's.
    Naming {
        /// A regex of the file's name, whose named groups the name of the export takes.
        file_pattern: String,
        /// A regex of the folder's name, with named groups too; a file of a folder it does not
        /// match is not governed.
        #[serde(default)]
        dir_pattern: Option<String>,
        must_export: MustExport,
        #[serde(default)]
        ignore_files: Vec<String>,
    }
}

rule! {
    /// Each file calls a function, imported from a module.
    CallObligation {
        #[serde(default)]
        file_pattern: Option<String>,
        must_call: MustCall,
        /// Only the files that import one of these files.
        #[serde(default)]
        when_importing: Globs,
        #[serde(default)]
        except: Vec<String>,
    }
}

rule! {
    /// No file only forwards another module.
    NoPassthrough {
        /// The forwards that count: `reexport`, `alias`, `wrapper`.
        #[serde(default = "forms")]
        forms: Vec<String>,
        /// Whether a file is reported only when all it exports are forwards.
        #[serde(default = "yes")]
        allow_partial: bool,
        /// Whether a file a package.json points at (`main`, `exports`) may forward.
        #[serde(default = "yes")]
        allow_package_entrypoints: bool,
        #[serde(default)]
        except: Vec<String>,
    }
}

rule! {
    /// A capability only the files of some directories may use.
    Chokepoint {
        #[serde(default)]
        file_pattern: Option<String>,
        /// What may not be called or read: `process.env` also holds `process.env.HOME`.
        #[serde(default)]
        callee: Vec<String>,
        /// JSX elements that may not be rendered.
        #[serde(default)]
        renders: Vec<String>,
        /// The module the callee must be imported from to count, as written.
        #[serde(default)]
        imported_from: Option<String>,
        /// The directories where it may be used, as globs like `roots`.
        only_in: Globs,
    }
}

fn here() -> Vec<String> {
    vec![".".into()]
}

fn markers() -> Vec<String> {
    vec!["spec".into(), "test".into()]
}

fn forms() -> Vec<String> {
    vec!["reexport".into(), "alias".into(), "wrapper".into()]
}

fn yes() -> bool {
    true
}

/// The export a naming rule asks for.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MustExport {
    /// What may declare it: `function`, `arrow`, `const`, `let`, `var`, `class`, `type`,
    /// `interface`, `enum`, `reexport` or `any`.
    #[serde(default = "any")]
    pub kind: Globs,
    /// Its name, with `{{group}}` or `{{case(group)}}` for a group of the patterns. The cases
    /// are `pascal`, `camel`, `kebab`, `snake`, `constant`, `upper`, `lower` and `raw`.
    pub name: String,
    /// The type it must be annotated with, or any of a list.
    #[serde(default)]
    pub annotation: Option<Globs>,
}

fn any() -> Globs {
    Globs::One("any".into())
}

/// The call a call obligation asks for.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct MustCall {
    /// As called: `useCaseRoute`, `logger.audit`.
    pub symbol: String,
    /// The module its first name is imported from, as written.
    #[serde(default)]
    pub imported_from: Option<String>,
}

/// A glob of directories, `X/**` holding `X` too.
#[derive(Debug)]
pub struct Scope {
    pub text: Vec<String>,
    globs: Vec<(GlobMatcher, Option<String>)>,
}

impl Scope {
    pub fn new(globs: &[String]) -> Result<Self, String> {
        let compiled = globs
            .iter()
            .map(|text| {
                let text = text.trim_start_matches("./").trim_end_matches('/');
                let text = if text.is_empty() { "." } else { text };
                let base = text.strip_suffix("/**").map(str::to_string);
                Ok((matcher(text)?, base))
            })
            .collect::<Result<_, String>>()?;
        Ok(Self {
            text: globs.to_vec(),
            globs: compiled,
        })
    }

    /// Whether it holds the directory `dir` (`.` for the root).
    pub fn holds(&self, dir: &str) -> bool {
        (self.globs.iter()).any(|(glob, base)| glob.is_match(dir) || base.as_deref() == Some(dir))
    }
}

/// A glob where `*` stays within a folder and `**` crosses them.
pub fn matcher(text: &str) -> Result<GlobMatcher, String> {
    let glob = GlobBuilder::new(text)
        .literal_separator(true)
        .build()
        .map_err(|_| format!("invalid glob `{text}`"))?;
    Ok(glob.compile_matcher())
}

/// File globs.
#[derive(Debug, Default)]
pub struct Files(Vec<GlobMatcher>);

impl Files {
    pub fn new(globs: &[String]) -> Result<Self, String> {
        Ok(Self(
            globs.iter().map(|g| matcher(g)).collect::<Result<_, _>>()?,
        ))
    }

    pub fn holds(&self, file: &str) -> bool {
        self.0.iter().any(|glob| glob.is_match(file))
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Its globs that hold none of `files`, as written.
    pub fn unmatched<'a>(&self, files: impl Iterator<Item = &'a String> + Clone) -> Vec<String> {
        (self.0.iter())
            .filter(|glob| !files.clone().any(|file| glob.is_match(file)))
            .map(|glob| glob.glob().glob().to_string())
            .collect()
    }
}

pub fn regex(text: &str) -> Result<Regex, String> {
    Regex::new(text).map_err(|_| format!("invalid regex `{text}`"))
}

fn regexes(texts: &[String]) -> Result<Vec<Regex>, String> {
    texts.iter().map(|text| regex(text)).collect()
}

/// A rule, compiled.
#[derive(Debug)]
pub struct Rule {
    pub id: String,
    pub level: Level,
    pub why: Option<String>,
    pub decision: Option<String>,
    pub roots: Scope,
    pub check: Check,
}

/// What a compiled rule asks.
#[derive(Debug)]
pub enum Check {
    Structure {
        allowed: Option<Vec<String>>,
        warn: Vec<String>,
        subfolder_patterns: Vec<Regex>,
        filename_patterns: Option<Vec<Regex>>,
    },
    Presence {
        require: Vec<String>,
        require_any: Vec<Regex>,
        forbid: Vec<String>,
    },
    SpecPair {
        subfolders: Vec<String>,
        markers: Vec<String>,
        spec_dirs: Vec<String>,
        skip_type_only: bool,
        non_empty: bool,
        ignore: Files,
    },
    Naming {
        file_pattern: Regex,
        dir_pattern: Option<Regex>,
        kinds: Vec<String>,
        name: String,
        annotations: Option<Vec<String>>,
        ignore: Files,
    },
    CallObligation {
        file_pattern: Option<Regex>,
        symbol: String,
        imported_from: Option<String>,
        when_importing: Files,
        except: Files,
    },
    NoPassthrough {
        forms: Vec<String>,
        allow_partial: bool,
        allow_package_entrypoints: bool,
        except: Files,
    },
    Chokepoint {
        file_pattern: Option<Regex>,
        callee: Vec<String>,
        renders: Vec<String>,
        imported_from: Option<String>,
        only_in: Scope,
    },
}

impl Check {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Structure { .. } => "structure",
            Self::Presence { .. } => "presence",
            Self::SpecPair { .. } => "spec-pair",
            Self::Naming { .. } => "naming",
            Self::CallObligation { .. } => "call-obligation",
            Self::NoPassthrough { .. } => "no-passthrough",
            Self::Chokepoint { .. } => "chokepoint",
        }
    }
}

/// The `conventions` section, compiled.
#[derive(Debug)]
pub struct Conventions {
    pub rules: Vec<Rule>,
    pub skip_prefixes: Vec<String>,
    pub skip_globs: Files,
    pub ignore: Files,
}

const KINDS: &[&str] = &[
    "function",
    "arrow",
    "const",
    "let",
    "var",
    "class",
    "type",
    "interface",
    "enum",
    "reexport",
    "any",
];

const CASES: &[&str] = &[
    "pascal", "camel", "kebab", "snake", "constant", "upper", "lower", "raw",
];

fn names(list: &[String], field: &str) -> Result<(), String> {
    match list.iter().find(|name| name.contains('/')) {
        Some(name) => Err(format!("{field} takes names, not paths: `{name}`")),
        None => Ok(()),
    }
}

impl Conventions {
    /// Reads the `conventions` section of the `sugomi.json` at `root`, and checks that its rules
    /// keep decisions it declares.
    pub fn load(root: &Path) -> Result<Self, String> {
        let section =
            sugomi_core::config::section(root, "conventions").map_err(|error| error.to_string())?;
        let invalid = |reason: String| format!("invalid sugomi.json: conventions: {reason}");
        let config: Config =
            serde_json::from_value(section).map_err(|error| invalid(error.to_string()))?;
        let conventions = Self::compile(config).map_err(invalid)?;
        let named = (conventions.rules.iter())
            .filter_map(|rule| Some((rule.id.as_str(), rule.decision.as_deref()?)));
        sugomi_core::decisions::check(&sugomi_core::decisions::load(root)?, named)?;
        Ok(conventions)
    }

    fn compile(config: Config) -> Result<Self, String> {
        let mut rules = Vec::new();
        for (index, rule) in config.rules.into_iter().enumerate() {
            let (id, level, why, decision, roots) = rule.about();
            let (id, why, decision) = (id.clone(), why.clone(), decision.clone());
            let roots = Scope::new(roots.list())?;
            let check = Self::check(rule)?;
            let id = id.unwrap_or_else(|| format!("{}[{index}]", check.kind()));
            if rules.iter().any(|r: &Rule| r.id == id) {
                return Err(format!("the id `{id}` names two rules"));
            }
            rules.push(Rule {
                id,
                level,
                why,
                decision,
                roots,
                check,
            });
        }
        Ok(Self {
            rules,
            skip_prefixes: config.skip_dirs.prefixes,
            skip_globs: Files::new(&config.skip_dirs.globs)?,
            ignore: Files::new(&config.ignore)?,
        })
    }

    fn check(rule: RuleConfig) -> Result<Check, String> {
        let optional = |text: Option<String>| text.as_deref().map(regex).transpose();
        Ok(match rule {
            RuleConfig::Structure(Structure {
                allowed_subfolders,
                warn_subfolders,
                subfolder_patterns,
                filename_patterns,
                ..
            }) => Check::Structure {
                allowed: allowed_subfolders,
                warn: warn_subfolders,
                subfolder_patterns: regexes(&subfolder_patterns)?,
                filename_patterns: filename_patterns.as_deref().map(regexes).transpose()?,
            },
            RuleConfig::Presence(Presence {
                require,
                require_any,
                forbid,
                ..
            }) => {
                names(&require, "require")?;
                names(&forbid, "forbid")?;
                Check::Presence {
                    require,
                    require_any: regexes(&require_any)?,
                    forbid,
                }
            }
            RuleConfig::SpecPair(SpecPair {
                subfolders,
                spec_markers,
                spec_dirs,
                skip_type_only,
                require_non_empty_spec,
                ignore_files,
                ..
            }) => {
                names(&spec_dirs, "specDirs")?;
                Check::SpecPair {
                    subfolders,
                    markers: spec_markers,
                    spec_dirs,
                    skip_type_only,
                    non_empty: require_non_empty_spec,
                    ignore: Files::new(&ignore_files)?,
                }
            }
            RuleConfig::Naming(Naming {
                file_pattern,
                dir_pattern,
                must_export,
                ignore_files,
                ..
            }) => {
                let kinds = must_export.kind.list().to_vec();
                if let Some(kind) = kinds.iter().find(|k| !KINDS.contains(&k.as_str())) {
                    return Err(format!("unknown export kind `{kind}`"));
                }
                let file_pattern = regex(&file_pattern)?;
                let dir_pattern = optional(dir_pattern)?;
                let names = |pattern: &Regex| -> Vec<String> {
                    pattern
                        .capture_names()
                        .flatten()
                        .map(str::to_string)
                        .collect()
                };
                let in_file = names(&file_pattern);
                let in_dir = dir_pattern.as_ref().map(names).unwrap_or_default();
                if let Some(both) = in_file.iter().find(|group| in_dir.contains(group)) {
                    return Err(format!(
                        "the group `{both}` is in filePattern and dirPattern"
                    ));
                }
                let placeholder = Regex::new(r"\{\{\s*(?:(\w+)\(\s*(\w+)\s*\)|(\w+))\s*\}\}")
                    .expect("a valid regex");
                let annotations = must_export
                    .annotation
                    .iter()
                    .flat_map(|a| a.list().to_vec());
                for template in std::iter::once(must_export.name.clone()).chain(annotations) {
                    for captures in placeholder.captures_iter(&template) {
                        if let Some(case) = captures.get(1)
                            && !CASES.contains(&case.as_str())
                        {
                            return Err(format!("unknown case `{}`", case.as_str()));
                        }
                        let group = captures
                            .get(2)
                            .or(captures.get(3))
                            .expect("a group")
                            .as_str();
                        if !in_file.iter().chain(&in_dir).any(|g| g == group) {
                            return Err(format!(
                                "`{template}` names no group of the patterns: `{group}`"
                            ));
                        }
                    }
                }
                Check::Naming {
                    file_pattern,
                    dir_pattern,
                    kinds,
                    name: must_export.name,
                    annotations: must_export.annotation.map(|a| a.list().to_vec()),
                    ignore: Files::new(&ignore_files)?,
                }
            }
            RuleConfig::CallObligation(CallObligation {
                file_pattern,
                must_call,
                when_importing,
                except,
                ..
            }) => Check::CallObligation {
                file_pattern: optional(file_pattern)?,
                symbol: must_call.symbol,
                imported_from: must_call.imported_from,
                when_importing: Files::new(when_importing.list())?,
                except: Files::new(&except)?,
            },
            RuleConfig::NoPassthrough(NoPassthrough {
                forms,
                allow_partial,
                allow_package_entrypoints,
                except,
                ..
            }) => {
                if let Some(form) =
                    (forms.iter()).find(|f| !["reexport", "alias", "wrapper"].contains(&f.as_str()))
                {
                    return Err(format!("unknown form `{form}`"));
                }
                Check::NoPassthrough {
                    forms,
                    allow_partial,
                    allow_package_entrypoints,
                    except: Files::new(&except)?,
                }
            }
            RuleConfig::Chokepoint(Chokepoint {
                file_pattern,
                callee,
                renders,
                imported_from,
                only_in,
                ..
            }) => Check::Chokepoint {
                file_pattern: optional(file_pattern)?,
                callee,
                renders,
                imported_from,
                only_in: Scope::new(only_in.list())?,
            },
        })
    }
}
