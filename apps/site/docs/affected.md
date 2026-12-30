# What a change reaches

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

## Usage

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

## Run only the tests a branch affects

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
