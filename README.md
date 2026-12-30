<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/mark-dark.svg">
    <img src="assets/brand/mark.svg" alt="" width="96">
  </picture>
</p>

<h1 align="center">sugomi</h1>

<p align="center">
  Tools that read the module graph of your JavaScript or TypeScript project.
</p>

<p align="center">
  <a href="https://www.npmjs.com/package/sugomi"><img src="https://img.shields.io/npm/v/sugomi" alt="npm"></a>
  <a href="LICENSE"><img src="https://img.shields.io/npm/l/sugomi" alt="MIT license"></a>
</p>

<p align="center">
  <a href="https://github.com/sugomi-dev/sugomi-js/blob/main/README.md"><img src="https://img.shields.io/badge/lang-English-blue" alt="Read in English"></a>
  <a href="https://github.com/sugomi-dev/sugomi-js/blob/main/README.pt-BR.md"><img src="https://img.shields.io/badge/lang-Portugu%C3%AAs%20(BR)-green" alt="Leia em português"></a>
</p>

<p align="center">
  <a href="https://sugomi-js.sugomi.dev">Site</a> · <a href="https://sugomi-js.sugomi.dev/docs/">Documentation</a>
</p>

---

sugomi reads every `require()` and `import` of a project, resolves each one the way Node.js and
TypeScript do, and answers questions about the graph that follows: what nothing uses, which
imports cross a boundary, what a change reaches, whether a folder has a reason to exist.

It is one Rust binary, one npm package and one config file, `sugomi.json`, with a section per
command. It takes the place of Knip or depcheck for dead code, of dependency-cruiser or madge for
boundaries and cycles, and of archwarden for architecture rules and decisions.

- **Real resolution, never a name match:** `tsconfig` `paths`, `package.json` `imports` and
  `exports`, a `.js` written for a `.ts`, the packages of a monorepo (installed or not), and
  CommonJS as it is actually written: `require('./routes')(app)`, `module.exports = { ... }`,
  `` require(`./handlers/${name}`) ``.
- **Fast, and it runs nothing:** files are parsed with [oxc](https://oxc.rs) in parallel, and the
  configs of your tools are read as text, never executed. A monorepo of 17,000 files takes about
  a second.
- **Built for adopting on existing code:** a baseline for today's debt, `--since <ref>` for only
  what a branch adds, and annotations on the lines of the pull request.
- **Made for AI agents too:** an MCP server that answers with the real graph, and hooks that keep
  the rules while an agent writes.

## Quick start

```sh
npm i -D sugomi   # or pnpm add -D / yarn add -D / bun add -d
npx sugomi dead init      # a sugomi.json from package.json
npx sugomi dead           # files, exports and dependencies nothing uses
npx sugomi affected --since main --tests
```

The package downloads only the binary for your platform (Linux x64/arm64, macOS x64/arm64,
Windows x64), with no install script. The binaries are also attached to every
[release](https://github.com/sugomi-dev/sugomi-js/releases), each with a `.sha256`.

## What it does

### Find what nothing uses

| Command | What it does |
|---|---|
| [`sugomi dead`](crates/prunr/README.md) | Unused files, exports, types, enum and class members, imports and dependencies; undeclared and misplaced dependencies; circular imports. `fix` deletes what is dead, `why` explains why something is alive. |
| [`sugomi env`](crates/envdrift/README.md) | The environment variables the code reads and `.env.example` does not document, and the ones it documents that nothing reads. |
| [`sugomi licenses`](crates/sugomi/README.md#licenses-of-the-dependencies-sugomi-licenses) | The dependencies whose license the project forbids or does not allow, read from `node_modules`; `--list` for every dependency's license. |

### Keep the architecture

| Command | What it does |
|---|---|
| [`sugomi layers`](crates/layers/README.md) | The imports that go against the layers you declare: an order from the top down, `forbid`, `allow`, chains you may not reach, and folders with no import loops. |
| [`sugomi conventions`](crates/conventions/README.md) | What is not about imports: the folders and files a directory holds, the spec each unit needs, the names files export, the calls they make. |
| [`sugomi check`](crates/sugomi/README.md#a-page-for-a-human-sugomi-check---html) | Every rule of `layers` and `conventions` at once, over the project or one file (`--file`, `--stdin`), with `--html` for a page a person can read. |
| `sugomi decisions` | The architecture decisions of `sugomi.json`, the rules that keep each one, and a page per decision (`--write`) that keeps what people wrote in it. |
| [`sugomi baseline`](crates/sugomi/README.md#exceptions-sugomi-allow-and-the-baseline) | Accepts today's findings, so the checks fail only on what is new. |
| `sugomi doctor` | Whether `sugomi.json` means what you think (`--strict`), and whether each rule fires on a planted violation (`--verify`). |
| `sugomi explain` | What a rule or a decision is for, what it governs and what it finds now. |

### Before and after a change

| Command | What it does |
|---|---|
| [`sugomi affected`](crates/sugomi/README.md#sugomi-affected) | The files and tests a change reaches through the imports: run only the tests a branch affects. |
| [`sugomi impact`](crates/sugomi/README.md#before-you-move-a-file-sugomi-impact) | What moving a file or a folder would change, rules and imports included; `--apply` moves it and rewrites every import. |
| [`sugomi orphans`](crates/sugomi/README.md#does-this-folder-have-a-reason-to-exist-sugomi-orphans) | Who imports each folder: only its own module, only others, both, or nobody. |
| `sugomi describe`, `scaffold` | The rules of a path that need not exist yet, and the shape a new file there must have. |
| [`sugomi map`](crates/modmap/README.md) | The module graph as a Mermaid diagram, kept up to date in your docs. |
| [`sugomi metrics`](crates/sugomi/README.md#how-coupled-is-each-module-sugomi-metrics) | The coupling of each file or folder: who imports it, what it imports, and how unstable it is. |
| [`sugomi hotspots`](crates/sugomi/README.md#where-is-a-change-risky-sugomi-hotspots) | The files that change most and are the most complex, from git: where a change needs the most care. |
| [`sugomi diff`](crates/sugomi/README.md#what-a-branch-changed-sugomi-diff) | What a branch changed in the module graph: imports, loops, findings and instability, as a comment for the pull request. |

### For AI agents

| Command | What it does |
|---|---|
| [`sugomi mcp`](crates/sugomi/README.md#sugomi-mcp) | An MCP server with the commands above: the agent asks who imports a file instead of grepping for its name. |
| [`sugomi hooks install --claude-code`](crates/sugomi/README.md#sugomi-hooks-install---claude-code) | Hooks that refuse a write breaking a rule, tell the agent the rules when a session starts, and report what a turn broke. `--gemini`, `--codex` and `--cursor` install them for Gemini CLI, Codex and Cursor. |
| `sugomi agent-guide` | Every rule as a short Markdown digest for `AGENTS.md` or `CLAUDE.md`. |

Run `sugomi --help`, or `sugomi <command> --help` for the options of a command. Every command is
described in the [sugomi README](crates/sugomi/README.md), and they are a JavaScript API too:
[`require("sugomi")`](crates/sugomi/README.md#from-javascript).

## One config: `sugomi.json`

Each command reads its own section; a project declares only the ones it uses.

```json
{
  "$schema": "https://unpkg.com/sugomi/schema.json",
  "dead": {
    "entries": { "production": ["src/index.js"], "test": ["test/**"] }
  },
  "decisions": [
    { "id": "ADR-1", "title": "The domain has no I/O", "why": "it is tested without mocks" }
  ],
  "layers": {
    "order": [["src/controller", "src/consumers"], "src/service", "src/repository", "src/domain"],
    "forbid": [
      {
        "id": "domain-is-pure",
        "from": "src/domain",
        "packages": ["axios", "fs"],
        "decision": "ADR-1"
      }
    ],
    "ignore": ["**/__mocks__/**"]
  },
  "conventions": {
    "rules": [
      { "type": "presence", "id": "package-declares-itself", "roots": "packages/*", "require": ["package.json"] }
    ]
  }
}
```

`sugomi schema` prints the JSON Schema, which editors use for completion through `$schema`. A
config can build on presets shared by a team with
[`extends`](crates/sugomi/README.md#presets-extends).

## In CI

```yaml
- uses: actions/checkout@v4
  with:
    fetch-depth: 0
- run: npm ci
- run: npx sugomi dead --github --since origin/${{ github.base_ref }}
- run: npx sugomi check --github
```

`--github` turns each finding into an annotation on its line of the pull request. A check exits
with `0` when nothing fails, `1` on findings that fail, and `2` when it cannot run. Some commands
come as Actions that need no install step: `sugomi-dev/prunr@v0` (dead code),
[`sugomi-dev/sugomi-js/envdrift@v0`](envdrift/README.md),
[`sugomi-dev/sugomi-js/modmap@v0`](modmap/README.md) and
[`sugomi-dev/sugomi-js/diff@v0`](diff/README.md) (what a pull request changed in the module
graph, as a comment on it).

## Coming from another tool

| From | To | How |
|---|---|---|
| Knip, depcheck, unimported, ts-prune | `sugomi dead` | `sugomi dead init` translates the Knip config. See [Migrating from Knip](https://sugomi-js.sugomi.dev/docs/dead/migrating-from-knip). |
| dependency-cruiser, madge | `sugomi layers` | A `forbidden` rule becomes a `forbid` rule (`from.path` → `from`, `to.path` → `to`, `pathNot` → `exceptFrom`/`exceptTo`, `comment` → `why`), and `no-circular` a `cycles` rule. `sugomi doctor --verify` plants a violation of each rule to check the translation. |
| archwarden | `sugomi check` and the rest | `sugomi init --from archwarden`. See [Coming from archwarden](crates/sugomi/README.md#coming-from-archwarden). |
| `@prunr/prunr`, `envdrift`, `modmap` | `sugomi dead`, `env`, `map` | The options are the same; [three names changed](crates/sugomi/README.md). |

## Contributing

sugomi is built with TDD and 100% test coverage. See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

[MIT](LICENSE)
