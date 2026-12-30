# AI agents

An agent that greps for a file name finds text. Through sugomi it finds the real imports, and is stopped before it writes what your rules forbid.

There are two parts, and one command installs both:

```sh
npx sugomi hooks install --claude-code   # or --gemini, --codex, --cursor
```

- **Hooks** keep the rules while the agent writes, whether it asks or not.
- **The MCP server** answers what the agent asks about the graph.

The rules are the ones of `sugomi.json`. Without `layers` or `conventions` in it, the hooks have nothing to keep, and the MCP server is still useful.

## The hooks

**Keeps the rules while the agent writes, not only when it asks.** It writes three hooks in
`.claude/settings.json`, all running `sugomi hook claude-code`, and the MCP server in `.mcp.json`:

| Event          | Matcher               | What it does                                                         |
| -------------- | --------------------- | -------------------------------------------------------------------- |
| `PreToolUse`   | `Write\|Edit\|MultiEdit` | refuses a write that breaks a rule, judged on the file as the write would leave it |
| `SessionStart` | none                  | tells the agent which rules govern the repository, after a compaction too |
| `Stop`         | none                  | reports what the turn's changes broke, without blocking              |

A write into a folder that still misses a required file passes with a note, so a folder of
several required files can be created in any order. A write that pushes a module over its
budget of `metrics`, its own or one it imports, is refused as well; a module over its budget
already is judged only when the write makes it worse. The hook never blocks by failing: an
unreadable event or a broken `sugomi.json` lets the write through and says that sugomi did not
check it. It edits only the `hooks` and `mcpServers` keys, keeps the order of the rest, and
`sugomi hooks remove --claude-code` takes it all out again. The hooks name sugomi as the project
runs it (`"$CLAUDE_PROJECT_DIR"/node_modules/.bin/sugomi`, else `npx sugomi`), so they work from
any folder of the project the session is in, and the hook finds the root of the project from
`CLAUDE_PROJECT_DIR`, else from the nearest `sugomi.json` above it. Installing again brings the
hooks of an older install up to date. If the dependencies live only in a container, point them at
a wrapper that runs sugomi there.

### Gemini CLI, Codex and Cursor

`sugomi hooks install --gemini`, `--codex` or `--cursor` writes the same hooks, as far as each
harness's hooks go, and its MCP server. `sugomi hook <harness>` answers each in its own words.

| Harness | Hooks | What they do | MCP server |
| ------- | ----- | ------------ | ---------- |
| `--gemini` | `.gemini/settings.json`: `BeforeTool` (`write_file\|replace`) and `SessionStart` | refuse a write or a replace that breaks a rule; tell the rules | `mcpServers` of the same file |
| `--codex` | `.codex/hooks.json`: `PreToolUse` (`apply_patch`), `SessionStart` and `Stop` | judge each file of a patch as the patch would leave it; tell the rules; report what the turn broke | `[mcp_servers.sugomi]` in `.codex/config.toml`, the rest of the file kept as it is |
| `--cursor` | `.cursor/hooks.json`: `sessionStart` | tell the rules | `.cursor/mcp.json` |

- Codex runs the hooks of a project once you trust them: open `/hooks` in Codex.
- Cursor documents its `preToolUse` hook, but not what its `Write` tool receives, so sugomi
  judges no Cursor write before it happens. Run `sugomi check` (or the `check` MCP tool) after
  it instead.
- The hooks find the root of the project from `GEMINI_PROJECT_DIR` (Gemini CLI), from `git
  rev-parse --show-toplevel` (Codex), or from the root Cursor runs them in.

## The MCP server

To add only the server to Claude Code, from the project's folder:

```console
$ claude mcp add sugomi -- npx sugomi mcp
```

`--scope project` writes it to `.mcp.json`, to share with the team. Any agent that runs MCP
servers on stdio takes the same command:

```json
{ "mcpServers": { "sugomi": { "command": "npx", "args": ["sugomi", "mcp"] } } }
```

The server teaches the agent when to use it. Its instructions, which the agent reads when it
connects, say when sugomi answers better than reading files. Each tool says when it is useful, and
a wrong call says how to make the right one.

| Tool        | When the agent uses it                                                          |
| ----------- | ------------------------------------------------------------------------------- |
| `importers` | before it changes, renames or removes a file or an export: every file to update |
| `imports`   | to understand a file: the files and packages it imports, and broken imports     |
| `affected`  | after it edits: what the change reaches, or with `tests` the tests to run       |
| `why`       | before it deletes code that looks unused: the chain of imports that keeps it    |
| `dead`      | to clean up: unused files, exports, types and dependencies (needs `sugomi.json`) |
| `layers`    | before it adds an import or creates a file: whether the layers allow it, and why not (needs a `layers` section) |
| `conventions` | after it creates or moves files: what breaks a convention, and why (needs a `conventions` section) |
| `describe`  | before it creates or moves a file: the rules of its path, with their why        |
| `scaffold`  | before it writes a new file: the exports, spec and calls it needs               |
| `check`     | before or after a write: what it breaks, with the new text of the file          |
| `decisions` | when a rule puzzles it: the decision behind it, and what was rejected            |
| `env`       | when it reads a new environment variable: what `.env.example` is missing        |
| `licenses`  | before it adds a dependency: the licenses the project forbids or does not allow, or with `list` every dependency's |
| `map`       | for an overview of a folder: its module graph in Mermaid                        |
| `metrics`   | before a refactor across folders: which modules many files depend on            |
| `hotspots`  | before it changes code it does not know: where a change needs the most care     |
| `diff`      | before it finishes a change: what the change did to the module graph since a ref |

The tools only read. Each call reads the files on disk, so the answers follow the agent's own
edits; a project of 17,000 files takes about half a second a call.

If sugomi runs in a container and the agent outside it, `sugomi mcp --host <dir>` says where the agent sees the project.

## Without hooks or MCP

- `sugomi agent-guide` prints every rule as a short Markdown digest, for `AGENTS.md` or `CLAUDE.md`. `--scope <dir>` keeps only the rules that can fire in a folder.
- `sugomi describe <path>` says which rules apply to a path, which need not exist yet.
- `sugomi scaffold <path>` says the shape a new file there must have: its exports, its spec, its calls, and the imports it may not have. It writes nothing.
