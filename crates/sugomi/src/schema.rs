//! The JSON Schema of `sugomi.json`, with the section of each command that has one.

use schemars::generate::SchemaSettings;

/// The JSON Schema of `sugomi.json`: each section is optional, since each command needs only
/// its own.
pub fn json_schema() -> String {
    let mut generator = SchemaSettings::draft2020_12().into_generator();
    let dead = generator.subschema_for::<prunr::config::Config>();
    let layers = generator.subschema_for::<layers::config::Config>();
    let conventions = generator.subschema_for::<conventions::config::Config>();
    let env = generator.subschema_for::<envdrift::config::Config>();
    let licenses = generator.subschema_for::<crate::licenses::Config>();
    let metrics = generator.subschema_for::<crate::metrics::Config>();
    let decisions = generator.subschema_for::<Vec<sugomi_core::decisions::Decision>>();
    let governance = generator.subschema_for::<crate::rules::Governance>();
    let schema = serde_json::json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": "sugomi.json",
        "description": "The configuration of sugomi: a section for each command that has one.",
        "type": "object",
        "properties": {
            "$schema": {
                "description": "The JSON Schema of this file, for editors.",
                "type": "string"
            },
            "extends": {
                "description": "Presets this file builds on, the last over the first and this file over them all: a path from this file's folder (`./base.json`), or a package of node_modules, its sugomi.json or a JSON file of it. Objects merge key by key, lists of rules or decisions merge by id, and any other list replaces the preset's.",
                "anyOf": [
                    { "type": "string" },
                    { "type": "array", "items": { "type": "string" } }
                ]
            },
            "conventions": conventions,
            "decisions": decisions,
            "governance": governance,
            "dead": dead,
            "env": env,
            "layers": layers,
            "licenses": licenses,
            "metrics": metrics
        },
        "additionalProperties": false,
        "$defs": generator.take_definitions(true)
    });
    serde_json::to_string_pretty(&schema).expect("the schema serializes") + "\n"
}
