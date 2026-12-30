# Configuration

Create a `sugomi.json` at the project root (`sugomi dead init` generates a first one, from
`package.json`) and run `sugomi dead` there. Examples, benchmarks and type tests (`examples/`,
`benchmarks/`, `*.test-d.ts`...) go into its `entries.test`: nothing imports them, but they are not
dead.

The config of `sugomi dead` is the `dead` section of `sugomi.json`: every key in this guide
(`entries`, `rules`, `ignore`...) goes inside it. The other commands will have sections of their
own.

Coming from Knip, `sugomi dead init` translates its config (`knip.json`, `knip.jsonc`, `knip.ts`,
`knip.config.ts`... or the `knip` key of `package.json`, read without being executed):

- `entry` becomes `entries.production`, or `entries.test` when the pattern is a test one
  (`test/**/*.test.ts`); the trailing `!`, which marks production in Knip, is dropped, and a
  negated pattern (`!src/gen/**`) stays negated;
- the `entry` of each package in `workspaces` gets its folder in front;
- `ignoreDependencies` becomes `dependencies.ignore`, with each regular expression (`^@acme/`)
  replaced by the packages of the project it matches;
- `ignore` becomes `ignore`, with the package's folder in front when it is inside `workspaces`;
- the root `rules` become `rules`, with each Knip issue type swapped for the matching finding:
  `files` → `unused-file`, `dependencies` and `devDependencies` → `unused-dependency`,
  `unlisted` → `missing-dependency`, `binaries` → `missing-binary`, `unresolved` →
  `unresolved-require`, `exports` → `unused-export`, `types` → `unused-type`, `nsExports` and
  `nsTypes` → `namespace-export`, `enumMembers` → `unused-enum-member`, `classMembers` →
  `unused-class-member`, `duplicates` → `duplicate-export` and `catalog` →
  `unused-catalog-entry`;
- a root plugin with the name of one of prunr's (`jest`, `mocha`, `webpack`...) becomes
  `plugins`: `true`, `false`, or its `config` and `entry`.

What has no equivalent (`project`, other plugin options, an issue type with no
matching finding or with a severity that is not a string, the `rules` inside a `workspaces`
package) is listed after `created sugomi.json from knip.json`, for you to decide: prunr reads
every source file, and a file that is unused on purpose needs a `// sugomi-ignore-file`. See
[Migrating from Knip](migrating-from-knip.md).

```json
{
  "$schema": "https://unpkg.com/sugomi/schema.json",
  "dead": {
    "entries": {
      "production": ["src/index.js", "bin/cli.js"],
      "test": ["test/**", "**/*.test.js"]
    },
    "dependencies": {
      "ignore": ["eslint-plugin-import"]
    },
    "ignore": ["src/generated/**"],
    "rules": {
      "unused-class-member": "warn",
      "circular-import": "off"
    },
    "baseline": ".prunr-baseline.json"
  }
}
```

## Options

| Option | Required | What it is |
|---|---|---|
| `entries.production` | yes | Paths or globs of the files where the program starts. Everything they reach, directly or indirectly, is alive. The files the `scripts` run are entries already, and so are those of Vite, Next.js and NestJS ([Frameworks](frameworks.md)); in a published package (without `"private": true`), so are the entries `package.json` declares (each subpath of `exports`, `main`, `module`), looked up in the source when they point to a build. List only the rest, or leave it empty (`[]`). |
| `$schema` | no | The file's JSON Schema, for autocompletion and validation in the editor. |
| `entries.test` | no | Paths or globs of the test code, including helpers and mocks. Test code is never reported, and what only it reaches is dead in production. With Jest or Vitest, list only what the runner does not find on its own. |
| `dependencies.ignore` | no | Packages left out of the dependency checks: those loaded in a way neither the graph nor the `scripts` show (a plugin named in another tool's config file). |
| `plugins` | no | Plugins turned off (`false`) or on (`true`) by name, as in `{ "jest": false, "mocha": true }`: each one turns itself on when `package.json` declares its package, and this key takes precedence. The name is that of the package that turns it on (`jest`, `@playwright/test`, `eslint`, the ones listed in [Frameworks](frameworks.md)); an unknown name is an error. Options in place of `true` turn the plugin on too: `{ "jest": { "config": ["config/jest.config.js"], "entry": ["test/**/*.it.js"] } }`. `config` are the tool's config files, read in place of the ones the plugin looks for by name (`jest.config.*`); `entry` are globs of the files it runs, test code, or production entries with a trailing `!` (`src/worker.ts!`). Both are relative to the package. |
| `ignore` | no | Paths or globs of files whose findings are never reported (generated code, vendored files). They stay in the graph: what they use is still used. A dependency finding is never ignored by this key, and a `circular-import` only when every file of the cycle is in it. For a single export or file, prefer a comment ([Ignoring in code](ignore.md)). |
| `testSupport` | no | Paths or globs of test code that is not an entry: mocks, fakes and in-memory implementations kept next to production code (`["**/*.in-memory.ts", "**/mocks/**"]`). What tests use of them is not reported, unlike production code only tests use (`only tests use it`); what no test uses either is still `unused-file` or `unused-export`. A file that, besides the tests, only this code uses (a mock's helper) is support code too. It also works inside `workspaces`. |
| `rules` | no | The severity of each kind of finding, as in `{ "unused-class-member": "warn", "circular-import": "off" }`: `error` reports and fails the check, `warn` reports without failing, `off` does not report. The kinds left out keep their own (`unresolved-require` and `unparsed-file` are warnings, the rest are errors), and `error` also turns those two warnings into errors. `namespace-export` is off by default: `error` or `warn` turn it on. An unknown kind is an error. The names are in [Findings](checks.md). |
| `exports.reportUsedInFile` | no | `true` reports as `unused-export` (or `unused-type`) an export only its own file uses (`export const a = 1; f(a)`): the value is used, the `export` is not. Off by default. `sugomi dead fix` leaves these alone: removing the export would remove what the file uses. |
| `workspaces` | no | Options of a package of the monorepo, by its folder: `{ "packages/api": { "entries": { "production": ["src/main.ts"] }, "ignore": ["src/gen/**"], "dependencies": { "ignore": ["pg-native"] } } }`. The paths are relative to the folder, and the ignored dependencies apply only in that package. A folder that is not a package of the repository is an error. See [Monorepos](monorepos.md). |
| `baseline` | no | Baseline file, relative to the root. See [CI and legacy code](ci.md#adopting-on-legacy-code). |

Paths and globs are relative to the root; in a glob, `*` does not cross `/` and `**` does. A
pattern with a leading `!` takes files out of what the others match, in `entries` and in `ignore`
(`["src/**/*.ts", "!src/gen/**"]`). Each other entry must match at least one source file (`.js`, `.cjs`, `.mjs`, `.jsx`, `.ts`, `.cts`, `.mts`
or `.tsx`).

An option only goes into the file when some feature needs it. An unknown key is an error, so a
typo does not pass silently.

## The `scripts` of `package.json`

### The files they run

The file a script runs with `node`, `tsx`, `ts-node`, `bun`, `nodemon`, `babel-node`, `vite-node`
or `jiti`, or by its own path (`scripts/build.ts`, through its `#!` line), is an entry, without
listing it in `sugomi.json`:

```json
{
  "scripts": {
    "start": "NODE_ENV=production node --env-file .env -r ./src/tracing.js src/server.js",
    "dev": "tsx watch ./src/server.ts",
    "seed": "cross-env SIZE=3 ts-node src/seed",
    "gen": "pnpm --filter @app/tools exec tsx src/gen.ts",
    "test:e2e": "node --test e2e/run.js"
  }
}
```

- The file is the first argument that is a source file of the project, with or without
  extension; the following arguments belong to the program. Files loaded with `-r`/`--import ./x`
  also count.
- Scripts whose name starts with `test` run test code; the others, production code.
- `npx`, `pnpm exec`, `yarn`, `cross-env`, `env` and `dotenv --` are passed through. `pnpm
  --filter <package>`, `npm -w <package>` and `yarn workspace <package>` run the file in the
  directory of that monorepo package.
- `node -e` and `node -p` do not run a file.

### The packages they use

The `scripts` also use packages, and prunr reads them:

- the binary of each command (`jest`, `tsc`, `npx nodemon`, `cross-env NODE_ENV=test jest`,
  `dotenv -- jest`) counts as a use of the package that declares it in its `bin` field (read in
  `node_modules`; without it, the package name is used);
- `node -r dotenv/config` or `--import tsx` counts as a use of the loaded package;
- a path inside `node_modules` (`node node_modules/jest/bin/jest.js`) counts as a use of its
  package.

A package used by a script is not `unused-dependency` nor `misplaced-dependency`, and a binary
with no declared package (`docker`, `git`) is not `missing-dependency`.

## Exit codes

| Code | Meaning |
|---|---|
| `0` | No findings, or only warnings. |
| `1` | There are new findings, or stale entries in the baseline. |
| `2` | The command could not run: `sugomi.json` missing or invalid, `package.json` invalid or an unknown argument. A file with a syntax error does not stop the check (see `unparsed-file` in [Findings](checks.md)). |
