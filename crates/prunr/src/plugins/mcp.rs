//! MCP servers: the configurations of the editors and agents in the repository (`.mcp.json`,
//! `.cursor/mcp.json`, `.vscode/mcp.json`, `.codex/config.toml`) start each local server with a
//! command and its arguments, read like a script (`node ./tools/server.js`). No package enables
//! it: a configuration does.

use serde_json::Value;

use super::{Context, Contribution, Plugin};

pub struct Mcp;

const CONFIGS: &[&str] = &[
    ".mcp.json",
    ".cursor/mcp.json",
    ".vscode/mcp.json",
    ".codex/config.toml",
];

/// The keys that hold the servers, by client.
const SERVERS: &[&str] = &["mcpServers", "servers", "mcp_servers"];

/// The project folder, as the clients name it in a command.
const PROJECT: &str = r"\$\{(?:workspaceFolder|CLAUDE_PROJECT_DIR(?::-[^}]*)?)\}";

impl Plugin for Mcp {
    fn name(&self) -> &'static str {
        "mcp"
    }

    fn enabled(&self, context: &Context) -> bool {
        CONFIGS.iter().any(|name| context.root.join(name).is_file())
    }

    fn contribute(&self, context: &Context, contribution: &mut Contribution) {
        let project = regex::Regex::new(PROJECT).expect("the pattern compiles");
        for name in CONFIGS {
            let Ok(source) = std::fs::read_to_string(context.root.join(name)) else {
                continue;
            };
            let config: Value = match name.ends_with(".toml") {
                true => toml::from_str(&source).unwrap_or_default(),
                false => {
                    let json = sugomi_core::workspaces::without_comments(&source);
                    serde_json::from_str(&json).unwrap_or_default()
                }
            };
            let servers = SERVERS
                .iter()
                .filter_map(|key| config[key].as_object())
                .flat_map(|servers| servers.values());
            for server in servers {
                let Some(command) = server["command"].as_str() else {
                    continue;
                };
                let mut words = vec![command.to_string()];
                let arguments = server["args"].as_array().into_iter().flatten();
                for argument in arguments.filter_map(Value::as_str) {
                    words.push(match argument.contains(char::is_whitespace) {
                        true => format!("\"{argument}\""),
                        false => argument.to_string(),
                    });
                }
                let script = words.join(" ");
                contribution
                    .scripts
                    .push(project.replace_all(&script, ".").into_owned());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use serde_json::json;

    #[test]
    fn each_local_server_command_is_a_script() {
        let dir = project(&[
            (
                ".mcp.json",
                r#"{ "mcpServers": {
                    "a": { "command": "node", "args": ["${CLAUDE_PROJECT_DIR}/tools/a.js", "--name", "my server"] },
                    "remote": { "type": "http", "url": "https://example.com/mcp" }
                } }"#,
            ),
            (
                ".vscode/mcp.json",
                "{\n  // the servers\n  \"servers\": { \"b\": { \"command\": \"tsx\", \"args\": [\"${workspaceFolder}/b.ts\", 1] } }\n}",
            ),
            (
                ".codex/config.toml",
                "model = \"x\"\n\n[mcp_servers.c]\ncommand = \"node\"\nargs = [\"${CLAUDE_PROJECT_DIR:-.}/c.js\"]\n",
            ),
            (".cursor/mcp.json", "not json"),
        ]);
        let found = setup(dir.path(), &declared(&[]), &json!({}));
        assert_eq!(
            found.scripts,
            strings(&[
                "node ./tools/a.js --name \"my server\"",
                "tsx ./b.ts",
                "node ./c.js",
            ])
        );
    }
}
