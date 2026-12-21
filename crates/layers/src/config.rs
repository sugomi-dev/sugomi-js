//! The `layers` section of `sugomi.json`: the layers from the top down, and the imports the
//! order allows but the project does not.

use std::path::Path;

use globset::{Glob, GlobMatcher};
use schemars::JsonSchema;
use serde::Deserialize;

/// The configuration of `sugomi layers`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "Layers")]
pub struct Config {
    /// The layers from the top down: a file imports the layers below its own, never one above.
    /// A layer is a folder or a file (`service`, `utils/logger.js`) or a glob; a list puts
    /// layers side by side, free to import each other. A file is in the most specific layer
    /// that holds it, and a file in none is not checked.
    pub order: Vec<Paths>,
    /// Imports the order allows that the project forbids, each with its reason.
    #[serde(default)]
    pub forbid: Vec<Forbid>,
    /// Files neither checked nor counted as imported: `**/__mocks__/**`.
    #[serde(default)]
    pub ignore: Vec<String>,
}

/// One folder, file or glob, or a list of them.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum Paths {
    One(String),
    Many(Vec<String>),
}

impl Paths {
    fn list(&self) -> &[String] {
        match self {
            Self::One(path) => std::slice::from_ref(path),
            Self::Many(paths) => paths,
        }
    }
}

/// Imports from the files of `from` to the files of `to` are forbidden, but in the files of
/// `except`.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Forbid {
    pub from: Paths,
    pub to: Paths,
    #[serde(default)]
    pub except: Vec<String>,
    /// Why, as the report shows it: `the domain does not log`.
    pub reason: String,
}

/// A folder or a file, which holds itself and what is under it, or a glob.
#[derive(Debug)]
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

fn patterns(paths: &[String]) -> Result<Vec<Pattern>, String> {
    paths.iter().map(|path| Pattern::new(path)).collect()
}

/// A rule of `forbid`, its patterns compiled.
#[derive(Debug)]
pub struct Rule {
    pub from: Vec<Pattern>,
    pub to: Vec<Pattern>,
    pub except: Vec<Pattern>,
    pub reason: String,
}

/// The `layers` section, its patterns compiled.
#[derive(Debug)]
pub struct Layers {
    /// The layers from the top down, those side by side together.
    pub order: Vec<Vec<Pattern>>,
    pub forbid: Vec<Rule>,
    pub ignore: Vec<Pattern>,
}

impl Layers {
    /// Reads the `layers` section of the `sugomi.json` at `root`.
    pub fn load(root: &Path) -> Result<Self, String> {
        let section =
            sugomi_core::config::section(root, "layers").map_err(|error| error.to_string())?;
        let invalid = |reason: String| format!("invalid sugomi.json: layers: {reason}");
        let config: Config =
            serde_json::from_value(section).map_err(|error| invalid(error.to_string()))?;
        Self::compile(&config).map_err(invalid)
    }

    fn compile(config: &Config) -> Result<Self, String> {
        let order = config
            .order
            .iter()
            .map(|level| patterns(level.list()))
            .collect::<Result<_, _>>()?;
        let forbid = config
            .forbid
            .iter()
            .map(|rule| {
                Ok(Rule {
                    from: patterns(rule.from.list())?,
                    to: patterns(rule.to.list())?,
                    except: patterns(&rule.except)?,
                    reason: rule.reason.clone(),
                })
            })
            .collect::<Result<_, String>>()?;
        let ignore = patterns(&config.ignore)?;
        Ok(Self {
            order,
            forbid,
            ignore,
        })
    }
}
