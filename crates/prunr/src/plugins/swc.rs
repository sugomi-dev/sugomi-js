//! SWC: `.swcrc` loads the Wasm plugins under `jsc.experimental.plugins`, and with
//! `jsc.externalHelpers` the compiled code imports `@swc/helpers`.

use serde_json::Value;

use super::{Context, Contribution, Plugin, names};

pub struct Swc;

impl Plugin for Swc {
    fn name(&self) -> &'static str {
        "@swc/core"
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let Ok(source) = std::fs::read_to_string(context.root.join(".swcrc")) else {
            return;
        };
        contribution.packages.insert(self.name().to_string());
        let source = sugomi_core::workspaces::without_comments(&source);
        let config: Value = serde_json::from_str(&source).unwrap_or_default();
        // One config, or a list of them.
        let single = std::slice::from_ref(&config);
        let configs = config.as_array().map_or(single, Vec::as_slice);
        for jsc in configs.iter().map(|config| &config["jsc"]) {
            for plugin in names(&jsc["experimental"]["plugins"]) {
                contribution.reference(plugin);
            }
            if jsc["externalHelpers"] == true {
                contribution
                    .production_packages
                    .insert("@swc/helpers".to_string());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn plugins_are_used_and_external_helpers_are_imported_in_production() {
        let dir = project(&[(
            ".swcrc",
            r#"[
                // one config per kind of file
                { "jsc": { "externalHelpers": true, "experimental": { "plugins": [["@swc/plugin-relay", {}], ["./local.wasm", {}]] } } },
                { "jsc": { "externalHelpers": false } }
            ]"#,
        )]);
        let found = setup(dir.path(), &declared(&["@swc/core"]), &json!({}));
        assert_eq!(
            found.packages,
            declared(&["@swc/core", "@swc/plugin-relay"])
        );
        assert_eq!(found.files, strings(&["./local.wasm"]));
        assert_eq!(found.production_packages, declared(&["@swc/helpers"]));
        let dir = project(&[]);
        let found = setup(dir.path(), &declared(&["@swc/core"]), &json!({}));
        assert!(found.packages.is_empty());
    }
}
