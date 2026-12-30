# Migrating from Knip

This page is for a project that already runs [Knip](https://knip.dev) and wants to try prunr. Both
build a module graph from the entries and report what nothing reaches. The differences are in how
each one reads the code and the tool configs, and in what each one chooses not to report.

## Before you switch

Knip is the reference for ESM and TypeScript. On a project that is only ESM and TypeScript, it has
more mileage, and it runs the configs, so it sees what a config builds with code. prunr covers
every tool Knip has a plugin for ([Frameworks](frameworks.md)), reading the configs without
running them. prunr pays off when there is CommonJS in the mix, or when speed and a single tool matter
more. The reasons are in the README, under
[Why prunr, and not Knip](https://github.com/sugomi-dev/sugomi-js/blob/main/crates/prunr/README.md#why-prunr-and-not-knip-or-other-tools).

## Step by step

### 1. Install and create `sugomi.json`

```sh
npm i -D sugomi   # or pnpm add -D / yarn add -D / bun add -d
npx sugomi dead init
```

`sugomi dead init` reads the Knip config (`knip.json`, `knip.jsonc`, `.knip.json`, `.knip.jsonc`,
`knip.ts`, `knip.js`, `knip.config.ts`, `knip.config.js`, or the `knip` key of `package.json`).
A TypeScript or JavaScript config is read as text, never executed. It translates:

- `entry` into `entries.production`, or `entries.test` when the pattern is a test one
  (`test/**/*.test.ts`). The trailing `!`, which marks production in Knip, is dropped; a negated
  pattern (`!src/gen/**`) stays negated, and takes its files out of the entries.
- the `entry` of each package in `workspaces`, with the package folder in front.
- `ignoreDependencies` into `dependencies.ignore`.
- `ignore` into `ignore`, with the package folder in front for a package in `workspaces`.
- the root `rules` into `rules`, each issue type swapped for its finding (the table under
  [Issue types](#issue-types)). Two issue types of one finding (`nsExports` and `nsTypes`): the
  first one wins.
- a root plugin with the name of one of prunr's into `plugins`: `true`, `false`, or its `config`
  and `entry`.

Everything else is listed, for you to decide. With this `knip.jsonc`:

```jsonc
{
  "entry": ["src/server.ts!", "./scripts/*.ts", "test/**/*.test.ts", "!src/gen/**"],
  "ignoreDependencies": ["left-pad"],
  "ignore": ["dist/**"],
  "rules": { "types": "off", "dependencies": "warn", "optionalPeerDependencies": "off" },
  "jest": { "config": "config/jest.config.js", "project": ["src/**"] }
}
```

`sugomi dead init` writes:

```json
{
  "$schema": "https://unpkg.com/sugomi/schema.json",
  "dead": {
    "entries": {
      "production": ["!src/gen/**", "scripts/*.ts", "src/server.ts"],
      "test": ["test/**/*.test.ts"]
    },
    "dependencies": { "ignore": ["left-pad"] },
    "ignore": ["dist/**"],
    "plugins": { "jest": { "config": ["config/jest.config.js"] } },
    "rules": { "unused-type": "off", "unused-dependency": "warn", "optional-peer-import": "off" }
  }
}
```

and prints:

```console
created sugomi.json from knip.jsonc
not translated (no equivalent in prunr): jest.project
```

`sugomi dead init` stops if a `sugomi.json` already exists.

### 2. Review the entries

prunr finds many entries on its own, so the translated list is often longer than it needs to be:

- the files the `scripts` of `package.json` run (`node src/server.js`, `tsx watch src/index.ts`);
- in a published package (without `"private": true`), the entries `package.json` declares
  (`exports`, `main`, `module`);
- the entries of the frameworks it knows (Vite, Next.js, NestJS, Nuxt, SvelteKit, Astro...) and
  the test files of the runners it knows (Jest, Vitest, Mocha, `node --test`, Playwright...).

Remove what is already covered, and keep only the rest. `entries.production` can be empty
(`[]`). See [Configuration](configuration.md) and [Frameworks](frameworks.md).

For each item in the "not translated" line:

- `project`: prunr reads every source file. A file that is unused on purpose needs a
  `/* sugomi-ignore-file */` (or a glob in `ignore`), and an export that is public on purpose a
  `// sugomi-ignore-next-line` or a `@public` tag ([Ignoring in code](ignore.md)).
- an `entry` of files prunr does not read (`src/styles/*.scss`): Knip compiles stylesheets to find
  their imports; prunr reads the imports of the stylesheets your code imports, and an entry of them
  would match no source file.
- `rules.<name>`: an issue type with no finding in prunr, or a
  severity that is not `error`, `warn` or `off`. The `rules` of a package in `workspaces` are
  listed as `workspaces.<folder>.rules`: in prunr, `rules` apply to the whole repository.
- `<plugin>.<option>`: a plugin option other than `config` and `entry` (`project`, a config
  that is not a path), which has no equivalent; and `<plugin>`, a Knip plugin whose name is not
  one of prunr's (prunr names a plugin after its package: `@playwright/test`, not `playwright`).
  Set it by hand in `plugins` ([Configuration](configuration.md#options)).

### 3. Run the check

```sh
npx sugomi dead
```

If something looks alive to you, ask before deleting it:

```sh
npx sugomi dead why src/money.js            # the chain of imports from an entry
npx sugomi dead why src/money.js:Money.format   # who uses the export
npx sugomi dead why express                 # the files, scripts and tools that need the package
```

A package named only in the config of a tool prunr does not know shows up as
`unused-dependency`. List it in `dependencies.ignore`.

### 4. Record a baseline

To adopt prunr without fixing everything at once, add `"baseline": ".prunr-baseline.json"` to
`sugomi.json`, run `npx sugomi dead baseline` and commit the file. Known findings stop failing the
check; new ones fail, and so do entries that are no longer found, until you run
`sugomi dead baseline` again. See [CI and legacy code](ci.md#adopting-on-legacy-code).

`sugomi dead fix` deletes what is dead and cleans up `package.json` when you want to pay the list down
([`sugomi dead fix`](fix.md)).

### 5. Replace Knip in CI

```yaml
- uses: actions/checkout@v4
  with:
    fetch-depth: 0
- run: npm ci
- run: npx sugomi dead --github --since origin/${{ github.base_ref }}
```

Or with the Action, which needs no install step:

```yaml
- uses: actions/checkout@v4
  with:
    fetch-depth: 0
- uses: sugomi-dev/prunr@v0
  with:
    since: origin/${{ github.base_ref }}
```

Then remove `knip` from `devDependencies` and delete the Knip config.

## Mapping

Only what exists in prunr today. "No equivalent" means there is no option or finding for it.

### Config

| Knip | prunr |
|---|---|
| `knip.json`, `knip.ts`, the `knip` key... | `sugomi.json` (`sugomi dead init` translates the Knip config) |
| `entry` | `entries.production` and `entries.test` |
| `entry` with a trailing `!` (production) | `entries.production` |
| a negated pattern in `entry` (`!src/gen/**`) | The same negated pattern in `entries` (or `ignore`) |
| `project` | No equivalent: every source file is read |
| `ignore` | `ignore` (the files stay in the graph; dependency findings are never ignored by it), or `/* sugomi-ignore-file */` in the file |
| `ignoreDependencies` | `dependencies.ignore` |
| `ignoreBinaries` | No equivalent; commands no installed package provides (`git`, `docker`) are never reported |
| `ignoreExportsUsedInFile` | On by default; `"exports": { "reportUsedInFile": true }` reports them, like Knip's default |
| `workspaces` | Packages are found from the package manager's declarations ([Monorepos](monorepos.md)); `workspaces.<folder>` in `sugomi.json` takes `entries`, `ignore` and `dependencies.ignore` per package; `sugomi dead init` moves each package's `entry` into the root `entries` |
| `rules` | `rules`, with `error`, `warn` and `off` per kind of finding, for the whole repository (`sugomi dead init` translates the root ones) |
| plugin options (`jest: { config, entry }`) | `plugins` with the same `config` and `entry` (`{ "jest": { "config": [...], "entry": [...] } }`); a plugin's other options have no equivalent |
| JSDoc `@public` | JSDoc `@public` |

### Command line

| Knip | prunr |
|---|---|
| `knip` | `sugomi dead` |
| `knip --production` | `sugomi dead --production` |
| `knip --strict` | `sugomi dead --strict` ([strict mode](monorepos.md#strict-mode)) |
| `knip --fix` | `sugomi dead fix` (`--dry-run` to see the changes first) |
| `knip --fix --format` | `sugomi dead fix --format` (Biome or Prettier, installed in `node_modules`) |
| `--reporter` | One flag per format: `--json`, `--github`, `--sarif`, `--codeclimate`, `--markdown` |
| the trace options | `sugomi dead why <file>`, `sugomi dead why <file>:<export>`, `sugomi dead why <package>` |
| `--workspace` | `sugomi dead --workspace <folder>`: the whole repository is analyzed, only that package's findings are shown ([Monorepos](monorepos.md#one-package-at-a-time)) |
| `--include`, `--exclude` | `--include`, `--exclude` with prunr's kinds (`--include unused-file,unused-export`), in `check` and `fix` |
| `--watch` | `sugomi dead --watch` |
| `--cache` | No equivalent: a check takes milliseconds |
| the VS Code extension and language server | `sugomi dead lsp`, a language server for any editor with an LSP client, and a [VS Code extension](https://marketplace.visualstudio.com/items?itemName=sugomi-dev.prunr) ([Editors](editors.md)) |

### Issue types

| Knip | prunr |
|---|---|
| `files` | `unused-file` |
| `dependencies`, `devDependencies` | `unused-dependency`; a package in `dependencies` that only tests use is `misplaced-dependency` |
| `optionalPeerDependencies` | `optional-peer-import` (a warning) |
| `unlisted` | `missing-dependency` |
| `binaries` | `missing-binary` |
| `unresolved` | `unresolved-require` (a warning) |
| `exports` | `unused-export` (enums included) |
| `types` | `unused-type` (type aliases and interfaces) |
| `nsExports`, `nsTypes` | `namespace-export`, off by default (turn it on in `rules` or with `--include`) |
| `enumMembers` | `unused-enum-member` |
| `classMembers` | `unused-class-member` (only in an application, not in a published package) |
| `duplicates` | `duplicate-export` |
| `catalog` | `unused-catalog-entry` (pnpm catalogs) |

prunr also reports `unused-import`, `circular-import`, `unused-ignore` and `unparsed-file`. Each
one is described in [Findings](checks.md).

## What changes in behavior

Expect fewer files and exports than Knip reports. Most of the gap is on purpose. In the
[benchmark](https://github.com/sugomi-dev/sugomi-js/blob/main/docs/benchmark.md), every finding that only Knip reports was classified (none was
left without a category, [roadmap item 33](https://github.com/sugomi-dev/sugomi-js/blob/main/docs/roadmap/33-knip-only-triage.md)).

- **Test fixtures are not reported.** Files in a fixtures folder inside a test folder
  (`test/fixtures/`, `__tests__/__fixtures__/`, `test/samples/`) are data the tests read: what they
  import counts as a use, but nothing in them is reported. In the benchmark, 19,996 of the files
  only Knip reports are in such a folder.
- **Exports used in their own file are not reported.** In the benchmark, 997 of the exports only
  Knip reports. `sugomi dead why file:export` says when an export is used in its own file.
- **The exports of an entry are its interface,** and are not reported (233 in the benchmark).
- **When in doubt, the whole module counts as used.** A module passed along or read by a computed
  key (`ErrorCodeToName[code]`) keeps all its exports alive (3,817 in the benchmark, mostly the
  constant tables of mysql and mysql2). It is better to let a dead export through than to report
  a live one.
- **CommonJS is read as it is written.** Each key of `module.exports = { a, b: fn, c() {} }` is an
  export, and `const x = require("./x")` followed by `x.name` uses `name`. Knip treats such an
  object as a single default export. In the benchmark, 713 exports only Knip reports are used by
  name this way.
- **Tool configs are read as text, never executed.** Knip loads tool configs by executing them,
  and in 7 projects of the benchmark it stopped on an error while loading one (ESLint, Vite,
  tRPC, TanStack Query, Excalidraw, browserify, markdown-it). prunr reads only literal values; a
  config built at runtime falls back to the tool's defaults, and you cover the rest with
  `entries.test`.
- **Installed dependencies.** In 8 projects of the benchmark the install failed, and Knip does not
  run without the dependencies; prunr ran on all 100. Some checks do read `node_modules`:
  `missing-binary`, the `bin` field of a package and peer dependencies.
- **Tests do not keep code alive.** What only the tests use is reported with
  `(only tests use it)` (`"testOnly": true` in the JSON). `sugomi dead fix` leaves these alone.
- **`.d.ts` files are not in the graph,** so they are never reported.
- **Test runners Knip does not know.** In the benchmark, 5,337 files only Knip reports are test
  files a runner runs (borp, the Mocha of node-redis, tsd).

## Speed

On the 85 benchmark projects where both ran, on a 32-core Linux machine, with Knip 5 run through
`npx` (its time includes Node's startup):

| Project | prunr | Knip |
|---|---|---|
| webpack | 1.14 s | 6.86 s |
| date-fns | 0.10 s | 4.75 s |
| mongoose | 0.03 s | 2.93 s |
| rollup | 0.33 s | 2.51 s |
| express | 0.01 s | 1.75 s |

Most projects take 0.01 to 0.03 s with prunr. On a private monorepo of 13,000 files, outside the
benchmark, the check takes 0.6 s. The full table is in the [benchmark](https://github.com/sugomi-dev/sugomi-js/blob/main/docs/benchmark.md).

## Agreement

On the same 85 projects, adding them all up:

| | Both | Only prunr | Only Knip |
|---|---|---|---|
| Unused files | 20,951 | 840 | 26,039 |
| Unused exports | 193 | 104 | 5,983 |
| Unused dependencies | 511 | 135 | 455 |

The 102 exports only prunr reports were checked one by one
([roadmap item 23](https://github.com/sugomi-dev/sugomi-js/blob/main/docs/roadmap/23-validation-corpus.md)). Of the 455 dependencies only Knip
reports, 432 are imported by a file of the package (in the npm CLI, the workspaces Knip does not
read) and 23 are types, scripts and peers of a used package.
