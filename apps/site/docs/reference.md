# Commands

`sugomi <command> --help` shows every option of a command.

## Dead code and dependencies

| | |
|---|---|
| [`dead`](./dead/) | Files, exports, types and dependencies nothing uses |
| [`dead fix`](./dead/fix) | Deletes what is dead |
| [`dead why`](./dead/checks#why-something-is-alive-sugomi-dead-why) | Why something is alive |
| [`dead init`](./dead/configuration) | Writes a `sugomi.json` |
| [`dead baseline`](./dead/ci#adopting-on-legacy-code) | Accepts the findings of today |
| [`dead lsp`](./dead/editors) | A language server, for editors |
| [`env`](./env) | Variables the code reads and `.env.example` doesn't document |
| [`licenses`](./licenses) | Dependencies whose license the project doesn't allow |

## Architecture

| | |
|---|---|
| [`check`](./check) | Every rule of `layers`, `conventions` and the budgets |
| [`layers`](./layers) | Imports that go against the layers |
| [`conventions`](./conventions) | Structure, names, specs and calls |
| [`decisions`](./decisions) | The reasons behind the rules |
| [`baseline`](./baseline) | Accepts the findings of today |
| [`doctor`](./check#does-the-config-mean-what-you-think-sugomi-doctor) | Whether the config means what you think |
| [`explain`](./check#what-is-this-rule-for-sugomi-explain) | What a rule or a decision is for |

## Changes

| | |
|---|---|
| [`affected`](./affected) | Files and tests a change reaches |
| [`impact`](./impact) | What moving a file changes, and the move itself |
| [`orphans`](./impact#does-this-folder-have-a-reason-to-exist-sugomi-orphans) | Who imports each folder |
| [`diff`](./diff) | What a branch changed in the graph |
| [`map`](./map) | The graph as a diagram |
| [`metrics`](./metrics) | The coupling of each module |
| [`hotspots`](./metrics#where-is-a-change-risky-sugomi-hotspots) | Files that change most and are the most complex |

## Agents and config

| | |
|---|---|
| [`hooks`](./agents#the-hooks) | Installs or removes the hooks of an agent |
| `hook` | What those hooks run. You don't call it yourself. |
| [`mcp`](./agents#the-mcp-server) | The MCP server |
| [`agent-guide`](./agents#without-hooks-or-mcp) | Every rule, as a digest for an agent |
| [`describe`](./agents#without-hooks-or-mcp) | The rules that apply to a path |
| [`scaffold`](./agents#without-hooks-or-mcp) | The shape a new file must have |
| [`init`](./migrating#archwarden) | `sugomi.json` from an archwarden config |
| [`schema`](./configuration) | The JSON Schema of `sugomi.json` |
