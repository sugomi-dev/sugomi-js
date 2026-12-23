# sugomi

**Tools that read the module graph of your JavaScript or TypeScript project.** Each is a command
of one binary: install it once, and every tool comes with it.

```console
$ npm i -D sugomi
$ npx sugomi affected --since main --tests
```

Every `require()` and `import` is parsed (with [oxc](https://oxc.rs)) and resolved the way Node.js
and TypeScript do: `tsconfig` `paths`, `package.json` `imports` and `exports`, `.js` written for a
`.ts`, and the packages of a monorepo, installed or not. Nothing is matched by name.

| Command    | What it does                                                                     |
| ---------- | -------------------------------------------------------------------------------- |
| `dead`     | the files, exports, types and dependencies nothing uses ([prunr](../prunr/README.md)) |
| `affected` | the files and tests a change reaches through the imports                         |
| `check`    | every rule of `layers` and `conventions`, over the project or one file (`--file`, `--stdin`), or again at each change (`--watch`) |
| `describe` | the rules that apply to a path, which need not exist yet, and what each asks of it |
| `scaffold` | the shape a new file at a path must have: its exports, its spec, its calls      |
| `agent-guide` | every rule as a short Markdown digest for `AGENTS.md` or `CLAUDE.md` (`--json`) |
| `baseline` | accepts the findings of now in `sugomi.baseline.json`, so that the checks fail only on what is new |
| `init`     | `--from archwarden`: `sugomi.json` (and the baseline) from an archwarden config   |
| `hooks`    | `install --claude-code` (or `--gemini`, `--codex`, `--cursor`): the hooks that keep the rules while an agent writes |
| `doctor`   | whether `sugomi.json` means what you think (`--strict`), and whether each rule fires on a planted violation (`--verify`) |
| `env`      | the environment variables the code reads and `.env.example` does not document ([envdrift](../envdrift/README.md)) |
| `conventions` | the folders, files, specs, export names and calls the project's conventions ask for ([conventions](../conventions/README.md)) |
| `decisions`| the architecture decisions of `sugomi.json`, and the rules that keep them        |
| `diff`     | what a branch changed in the module graph since a git ref, for a pull request ([below](#what-a-branch-changed-sugomi-diff)) |
| `explain`  | what a rule or a decision is for, what it governs and what it finds now |
| `layers`   | the imports that go against the layers the project declares ([layers](../layers/README.md)) |
| `licenses` | the licenses of the dependencies that the `licenses` section forbids or does not allow (`--list` for all of them) |
| `map`      | the module graph as a Mermaid diagram, kept up to date in your docs ([modmap](../modmap/README.md)) |
| `mcp`      | these commands as tools for an AI agent, an MCP server                           |
| `metrics`  | the coupling of each module: who imports it, what it imports, how unstable it is ([below](#how-coupled-is-each-module-sugomi-metrics)) |
| `hotspots` | the files that change most and are the most complex, from git ([below](#where-is-a-change-risky-sugomi-hotspots)) |
| `schema`   | the JSON Schema of `sugomi.json`, the config file with a section per command     |

`sugomi dead` alone checks the project; `sugomi dead fix`, `why`, `init`, `baseline` and `lsp`
are its other commands. They used to be the `prunr`, `envdrift` and `modmap` packages:
the options are the same. Three names changed:

| Before                                        | Now                                              |
| --------------------------------------------- | ------------------------------------------------ |
| `prunr.json`                                  | the `dead` section of `sugomi.json`              |
| `// prunr-ignore-next-line`, `prunr-ignore-file` | `// sugomi-ignore-next-line`, `sugomi-ignore-file` |
| `<!-- modmap:start -->`, `<!-- modmap:end -->` | `<!-- sugomi:map:start -->`, `<!-- sugomi:map:end -->` |

Run `sugomi --help`, or `sugomi <command> --help` for the options of a command.

## `sugomi affected`

**Lists the files and tests a change affects.** It follows the imports backwards from the files
you changed: the files changed, and every file that imports one of them, directly or through others.

```console
$ npx sugomi affected --since main --tests
src/routes/users.test.js
test/integration/billing.test.js
```

- **CommonJS and ESM alike:** a `require()` inside an object, an assignment, a call
  (`require('./routes')(app)`) or a function counts as much as a top-level `import`.
- **Monorepos, installed or not:** a package of the repository imported by its name
  (`@acme/domain/src/invoice`) is followed into its files, even in a checkout with no
  `node_modules`: npm, yarn and bun workspaces, pnpm, lerna and rush.
- **No cache to keep fresh:** the whole graph is read on each run, in parallel. A monorepo of
  17,000 files takes about a second.

### Usage

```console
$ sugomi affected [<file>...] [--since <ref>] [--tests] [--json]
```

| Option          | What it does                                                                 |
| --------------- | ---------------------------------------------------------------------------- |
| `<file>...`     | the files changed, from the current folder                                   |
| `--since <ref>` | the files the branch changed since it left `<ref>`: committed, staged, unstaged and untracked |
| `--tests`       | only the tests: `test/`, `tests/`, `__tests__/`, `__mocks__/`, `*.test.*`, `*.spec.*` |
| `--json`        | `{"changed": [...], "unknown": [...], "affected": [...]}` for a tool or an agent |

A changed file that is no source (a `.md`, a `.json`, a file deleted) is reported as `unknown`
(on standard error without `--json`): what depends on it is not followed.

Run it in the root of the project. Exit code: 0 when it lists what the change affects, 2 on an
error.

### Run only the tests a branch affects

With Jest:

```console
$ npx jest $(npx sugomi affected --since main --tests)
```

With Vitest:

```console
$ npx vitest run $(npx sugomi affected --since main --tests)
```

When the list is empty, nothing the branch changed is imported by a test: guard the call in CI
(`[ -n "$tests" ] && npx jest $tests`) rather than run the whole suite by mistake.

## `sugomi mcp`

**Gives an AI agent the module graph of your project.** An agent that greps for a file name finds
text; through sugomi it finds the real imports, resolved the way Node.js and TypeScript do,
including `require('./routes')(app)`, re-exports and tsconfig aliases.

Add it to Claude Code, from the project's folder:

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

## Before you move a file: `sugomi impact`

```sh
sugomi impact src/domain/order/total.ts --to src/app/billing/total.ts
sugomi impact 'src/*/shared' --to ../calcs --apply
```

An editor moves a file and rewrites its imports. It says nothing about whether the architecture
lets the file be there, and it cannot rewrite an import written by package name or by alias.
`sugomi impact` reports:

- the rules that would start and stop applying to what moves;
- the files that import it, and which imports would newly cross a boundary;
- the imports to rewrite;
- the files that import a module named only at runtime (`import(name)`), which may be one of
  these: check them by hand.

A spec beside a file goes with it, renamed as it is. A folder, or a glob of folders, moves with
everything under it. For a folder, a `--to` that starts with `.` is a step from each folder
it matches.

`--apply` carries the move out: `git mv`, then every import of what moved is rewritten, those
written by package name or by alias included, and the folders it empties are removed. It
changes nothing when it refuses:

- the working tree has changes;
- a file would land on another;
- an import cannot be rewritten;
- some files import a module named only at runtime (`--force` to move anyway).

## From JavaScript

```js
const sugomi = require("sugomi");

const { findings } = await sugomi.check({ cwd: "path/to/project" });
const before = await sugomi.check({ file: "src/ui/a.ts", text: next });
const moved = await sugomi.impact("src/legacy/total.ts", "src/billing/total.ts");
const { folders } = await sugomi.orphans({ glob: "src/**/shared/**" });
```

Each function runs the binary with `--json` and resolves to what it printed, so the API answers
exactly what the CLI does. The functions are `check`, `impact`, `orphans`, `describe`,
`scaffold`, `decisions` and `dead`. For any other command, `json(args)` returns its JSON and
`run(args)` its exit code and output. Findings are no failure: a promise rejects only on a usage
error or an invalid project, and the `Error` carries the exit code in `code`. Types ship with the
package.

## Checking as you write: `sugomi check --watch`

```sh
sugomi check --watch               # every finding once, then what each change finds or fixes
sugomi check --watch --level error # only the errors
```

It prints the report once, then looks at the files of the project every 300 ms: those sugomi
reads, without `node_modules` and what the ignore files leave out, `sugomi.json` included. After
each change it checks again and prints only what changed:

```text
new: src/domain/order.ts:3 imports src/service/mail.ts (domain-is-pure)
  why: the domain does no I/O
fixed: warning: src/util/date.ts:1 imports moment (no-moment)
errors: 1, warnings: 0
```

`no change` says that a check found the same. A finding that moves to another line is fixed at
its old line and new at the next one. A `sugomi.json` that no longer parses is told, and the
watch goes on; once `sugomi.json` is gone, it stops. `--level`, `--paths` and `--since` narrow what it shows, as in a report.
`--watch` works for the whole project, not with `--file`, `--html`, `--as-of` or another
format. Stop it with Ctrl-C.

## A page for a human: `sugomi check --html`

```sh
sugomi check --html report.html
```

Besides its usual output, `check` writes one self-contained page with no script. It lists each
rule (its kind, level, scope, why and decision, and how many findings it has), then the findings
grouped by rule, the ones allowed on purpose, and what the baseline accepts. It shows what
`check` decided and cannot change it. It is no contract: tools read `--json`.

## Does this folder have a reason to exist? `sugomi orphans`

```sh
sugomi orphans                         # every folder
sugomi orphans 'src/**/shared/**'
sugomi orphans src/order --by-file
```

For each source it reports who imports it: files of its own module, files outside it, both,
or nobody. The results are grouped by folder. A folder that is all one kind gets a verdict:

- **only used from outside** its module: it belongs to its callers, so its boundary is drawn
  elsewhere;
- **only used from inside**: it could be private;
- **nobody**: dead, or reached only through a dynamic import.

A module is the deepest folder the `roots` of a conventions rule hold, else the layer of
`layers.order` that holds the file. Specs never get a row. A file's own spec never counts as an
importer. Another file's spec is counted apart (`specs-only`), and it withholds the "drawn
elsewhere" verdict when it sits in the same module.

## How coupled is each module? `sugomi metrics`

```sh
sugomi metrics                         # a row per file
sugomi metrics src --depth 1           # a row per folder under src
sugomi metrics --sort ca --json
```

It reports the same numbers as dependency-cruiser's `--metrics`, for each module:

- **Ca**, afferent coupling: the files outside the module that import one of its files;
- **Ce**, efferent coupling: the files outside the module that its files import;
- **I**, instability: Ce / (Ca + Ce), and 0 when both are 0.

A module with I near 0 is depended on and depends on little, so it is hard to change. A module
with I near 1 is the opposite: it depends on others and nothing depends on it.

A module is a file. With `--depth <n>`, it is a folder `<n>` levels below `<folder>`, as in
`sugomi map --depth`. Every import between files of the project counts, type-only ones included;
packages are not modules. Rows are sorted by I (or by `--sort ca|ce|i`), largest first, then by
name. `--json` gives `{"modules": [{"module", "ca", "ce", "instability"}]}`.

### Budgets: coupling that may not grow

The `metrics` section sets the most coupling a module may have. A module over its budget is a
finding of `sugomi check`, so the CI stops it, the baseline can accept it, and
`sugomi doctor --verify` plants imports that push a module over it:

```json
"metrics": {
  "budgets": [
    { "id": "the-domain-is-stable", "modules": "src/domain", "maxInstability": 0.3,
      "why": "everything depends on the domain" },
    { "id": "features-stay-small", "modules": "src/features", "depth": 1, "maxCe": 8, "level": "warn" }
  ]
}
```

- `modules` is a folder. Without `depth`, the whole folder is one module. With `depth`, each
  folder that many levels below it is a module.
- `maxCa`, `maxCe` and `maxInstability` are the maximums. A budget gives at least one of them,
  and each one a module passes is a finding: `src/domain has instability 0.42, over its budget of
  0.3`.
- `id`, `level`, `why` and `decision` work as in the rules of `layers`.

An agent's pre-write hook judges the budgets too, from the file it writes and the graph of the
project: a write that pushes its module over a budget (Ce, instability), or a module it imports
(Ca), is refused, or said when the budget's level is `warn`. A module over its budget before the
write is judged only when the write makes it worse, so a module accepted as it is does not block
every edit inside it. `sugomi check --file` without `--stdin` judges the coupling the file's
imports add to the project.

## Where is a change risky? `sugomi hotspots`

```sh
sugomi hotspots                        # the ten files of the last six months
sugomi hotspots src --since 2026-01-01 --top 20
sugomi hotspots --json
```

It ranks the source files the way CodeScene does:

- **commits**: the commits since `--since` (a date git reads, `6 months ago` by default) that
  touch the file;
- **complexity**: 1 and a branch for each `if`, loop, `case`, `catch`, ternary and `&&`, `||`
  or `??`;
- **score**: their product.

A file that changes often is where the next change will be, and a complex one is where it is hard
to make: read the first ones with care, and split them before they grow. Files that are gone, do
not parse or are no sources are left out. `--json` gives
`{"hotspots": [{"file", "commits", "complexity", "score"}]}`. It needs git, and the hooks'
`SessionStart` tells the agent the top five when git can tell.

## What a branch changed: `sugomi diff`

```sh
sugomi diff --since main               # the imports, loops, findings and instability it changed
sugomi diff --since main --depth 2     # between folders two levels down
sugomi diff --since main --markdown    # for a comment on the pull request
sugomi diff --since main --fail-on loops,findings   # exit 1 when the branch gained either
```

Nobody reads a whole module graph, but a reviewer reads "this pull request makes `domain`
import `service`". `sugomi diff` writes the project as it was at the git ref to a temporary
folder. It reads both graphs the same way and reports:

- the imports between files that the branch added and removed, or between folders with
  `--depth`;
- the import loops that are new;
- the findings of the rules that are new: both sides are checked with `sugomi.json` as it is
  now;
- the modules, there before and after, whose instability (see `sugomi metrics`) went up.

`--json` gives `{"since", "imports": {"added", "removed"}, "loops", "findings", "unstable"}`.
`--fail-on` names the sections that block a branch, separated by commas: `imports` (imports
added), `loops` (new import loops), `findings` (new findings) and `unstable` (more unstable
modules). The report still prints in full and ends with what blocks it, and `--json` gains
`"blocks"`, the sections that do. The command exits 0 when it reports, 1 when a section of
`--fail-on` gained something, and 2 on an error. The Action
[`sugomi-dev/sugomi-js/diff@v0`](../../diff/README.md) posts it as one comment on each pull
request, and edits that comment on each push:

```yaml
on: pull_request
permissions:
  contents: read
  pull-requests: write
jobs:
  diff:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0
      - uses: sugomi-dev/sugomi-js/diff@v0
        with:
          comment: true
```

## Licenses of the dependencies: `sugomi licenses`

`sugomi licenses` reads the license of each dependency of `package.json`, and of the
`package.json` of each workspace, from its own `package.json` in `node_modules`, in the package
or in a folder above it, as Node finds it. A dependency that several packages find alike is
checked once. It reports the licenses the `licenses` section forbids or does not allow:

```json
"licenses": {
  "forbid": ["GPL-*", "AGPL-*"],
  "allow": ["MIT", "ISC", "Apache-2.0", "BSD-*"],
  "ignore": ["@acme/*"],
  "includeDev": false
}
```

- `forbid` and `allow` take SPDX ids or globs of them, and case is ignored.
- When `allow` is given, a dependency that declares no license breaks it.
- `ignore` leaves dependencies out, by name or glob, and `includeDev` checks the
  `devDependencies` too.
- A license is an SPDX expression:
  - `MIT OR GPL-3.0-only` passes when one of the two does;
  - `MIT AND GPL-3.0-only` passes only when both do;
  - `GPL-2.0 WITH Classpath-exception-2.0` is judged as `GPL-2.0`.
- An expression that does not parse is taken as one license, as written.
- A dependency that is not installed is a warning.

The findings are of `licenses-forbid`, `licenses-allow` and `licenses-not-installed`, on the
package's folder (`node_modules/<name>`, or `packages/a/node_modules/<name>` for a workspace's
own). They take the flags of every report (`--json`,
`--github`, `--summary`, `--level`) and the baseline. `sugomi licenses --list [--json]` prints
every dependency with its license and checks nothing.

Like `sugomi env`, it is a command of its own and not part of `sugomi check`: `check` judges
source files, one at a time when an agent writes one, and a license belongs to the dependencies
of the project. Run both in CI.

## Governance: is every file some rule's responsibility?

```json
{ "governance": "closed" }
{ "governance": { "mode": "closed", "level": "warn" } }
```

With governance closed, `sugomi check` reports each source that no rule governs under the rule
`governance`. A rule governs a file when the file is in `from` of a layers rule, a layer of
`order` or the `roots` of `cycles`, or in a folder the `roots` of a conventions rule hold. An
`ignore` then means *deliberately outside the architecture*. The long form gives the findings
a level, so a project can watch the number fall in CI before it gates on it; `sugomi baseline`
is the other way in. A preset cannot set it, and no rule may take the id `governance`.

## Presets: `extends`

A `sugomi.json` can build on presets, shared by the projects of a team:

```json
{
  "extends": ["@acme/sugomi-preset", "./sugomi.base.json"],
  "layers": { "forbid": [{ "id": "domain-is-pure", "level": "warn" }] }
}
```

An entry is a path from the folder of the file (`./base.json`), or a package of a
`node_modules` above it: its `sugomi.json`, or a JSON file of it (`@acme/presets/strict.json`).
A preset may extend others. The last preset goes over the first, and the file over them all:

- objects merge key by key;
- lists of rules or decisions merge by `id`, so a project can change one field of a preset's
  rule, such as its `level`, and add rules of its own;
- any other list (`order`, `ignore`) replaces the preset's.

## Exceptions: `sugomi-allow` and the baseline

A comment above a line makes it a deliberate exception, with its reason where the next reader
finds it:

```ts
// sugomi-allow domain-is-pure: the vendor SDK ships no types, tracked in ARCH-412
import { Widget } from '@vendor/sdk';
```

Without a rule id it allows any rule on that line; with nothing after the colon it allows
nothing. Only a finding with a line can be allowed. An allowed finding does not fail the check,
but it is never hidden: every report lists it apart, with its reason (`"allowed"` in `--json`,
a `::notice` in `--github`).

`sugomi baseline` is the other kind of exception: *this repository has this debt today*. It
writes `sugomi.baseline.json`, every finding of now by rule and file, which the checks and the
hooks then leave out, saying how many they accepted and how many no longer occur. Each entry
carries what its `finding` said; its `note` is yours, for why it is accepted, and sugomi says
how many entries still have none:

```json
{ "rule": "pure", "file": "domain/a.ts", "finding": "imports service/b.ts", "note": "until the rewrite" }
```

A baseline is debt, and debt should only shrink. `sugomi baseline --ratchet <ref>` compares
`sugomi.baseline.json` with its version at a git ref. It fails (exit 1) when the baseline
accepts a rule and file that it did not accept there, and lists them. Otherwise it says how
many entries were paid off and how many are left. A baseline that the ref did not have yet
passes. In a pull request, run it against the branch the PR merges into:

```yaml
- uses: actions/checkout@v4
  with:
    fetch-depth: 0
- run: npx sugomi baseline --ratchet origin/${{ github.base_ref }}
```

## Coming from archwarden

`sugomi init --from archwarden` translates `arch.config.json` into the `decisions`, `layers` and
`conventions` sections of `sugomi.json`, and `.archwarden/baseline.json` into
`sugomi.baseline.json`:

| archwarden                                   | sugomi                                          |
| -------------------------------------------- | ----------------------------------------------- |
| `import-boundary` with `forbid_import_from(_packages)` | a `forbid` rule of `layers`           |
| `import-boundary` with `only_import_from`    | an `allow` rule of `layers`                     |
| `import-boundary` with `forbid_reaching`     | a `reaching` rule of `layers`                   |
| `import-cycle`                               | a `cycles` rule of `layers`                     |
| `structure`, `presence`, `spec-pair`, `naming`, `call-obligation`, `no-passthrough`, `chokepoint` | the same rule of `conventions` |
| `archwarden check`                           | `sugomi check`                                  |
| `archwarden config doctor --strict`, `config verify-rules` | `sugomi doctor --strict`, `sugomi doctor --verify` |
| `archwarden describe`, `scaffold`, `agent-guide` | `sugomi describe`, `scaffold`, `agent-guide` |
| `archwarden install-hooks --claude-code`     | `sugomi hooks install --claude-code`            |
| `archwarden baseline`                        | `sugomi baseline`                               |
| `archwarden decisions` (the pages of `.archwarden/decisions/`) | `sugomi decisions --write [<dir>]` (`--check` in CI) |
| `archwarden mcp` and `hook claude-code` in a container | `sugomi mcp --host <dir>`; the hook reads the `cwd` of its payload |

The rules of each module are flattened and the keys become camelCase; it checks that the result
loads before it writes anything.

`sugomi decisions --write` keeps what people wrote between the markers of a page, archwarden's
included. To move the pages, `git mv .archwarden/decisions docs/decisions` and write them once.

## `sugomi hooks install --claude-code`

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
