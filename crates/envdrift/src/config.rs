//! The `env` section of `sugomi.json`: the variables `sugomi env` leaves out.

use std::path::Path;

use schemars::JsonSchema;
use serde::Deserialize;
use sugomi_core::config::{Error, section};

/// The configuration of `sugomi env`.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[schemars(rename = "Env")]
pub struct Config {
    /// Variables neither missing from the example nor orphans in it: ones a tool or the
    /// platform sets (`GITHUB_TOKEN`), which nobody configures. The variables of the operating
    /// system (`PATH`, `HOME`, `TMPDIR`...) and `NODE_ENV` need not be listed.
    #[serde(default)]
    pub ignore: Vec<String>,
}

/// The `env` section of the `sugomi.json` at `root`; the default without the file or the section.
pub fn load(root: &Path) -> Result<Config, String> {
    match section(root, "env") {
        Ok(value) => {
            serde_json::from_value(value).map_err(|e| format!("invalid sugomi.json: env: {e}"))
        }
        Err(Error::Missing(_) | Error::NoSection(_)) => Ok(Config::default()),
        Err(error) => Err(error.to_string()),
    }
}
