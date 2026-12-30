# prunr and Knip in numbers

Both ran on the same 100 open source projects of the [validation corpus](https://github.com/sugomi-dev/sugomi-js/blob/main/corpus/README.md)
(Express, webpack, Mocha, Nest, TanStack Query, ESLint...), each pinned to a commit, with their
dependencies installed, one project at a time, on a 32-core Linux machine. To reproduce:

```sh
cargo build --release && node corpus/run.mjs --install --knip --jobs 1
```

## Time

| | prunr | Knip |
|---|---|---|
| The 85 projects both ran on, added up | 2.6 s | 158 s |
| Median per project | 0.014 s | 1.61 s |
| webpack (27 thousand source files) | 0.64 s | 6.96 s |
| date-fns | 0.10 s | 4.74 s |
| Express | 0.01 s | 1.57 s |

Knip's time includes starting Node. The table with every project is in the
[benchmark](https://github.com/sugomi-dev/sugomi-js/blob/main/docs/benchmark.md) (in Portuguese).

## Where it runs

prunr ran on all 100 projects. Knip runs the tools' configs to read them, and on 7 it stopped on
an error loading one of them (ESLint, Vite, tRPC, TanStack Query, Excalidraw, browserify,
markdown-it); on 8 more it did not run because installing the dependencies failed. prunr reads
configs without running them and does not need `node_modules` to run.

## Reading without running

To find the entries and the packages the tools load, Knip loads each config in Node and gets the
finished object; prunr parses the file and reads what is written in it (literal values,
`path.join`, `__dirname`, concatenations, template literals). It is a choice, with two sides:

- **What prunr gains:** it runs without installing anything, never stops on a config (Knip
  stopped on 7 of the 100 projects), does not run the project's code (environment variables, file
  reads, network) and takes milliseconds.
- **What it does not see:** the value of a config built by code, such as a plugin picked in an
  `if` or a list of entries read from a folder. Even there, paths quoted as text are read
  ([roadmap item 21](https://github.com/sugomi-dev/sugomi-js/blob/main/docs/roadmap/21-paths-in-runtime-configs.md), in Portuguese); the rest you
  declare in `entries`, `dependencies.ignore` or the plugin's options (`config` and `entry`, like
  Knip's).

## Findings

Adding up the 85 projects both ran on:

| | Both | Only prunr | Only Knip |
|---|---|---|---|
| Unused files | 20,951 | 838 | 26,039 |
| Unused exports | 175 | 92 | 6,001 |
| Unused dependencies | 492 | 112 | 474 |

The differences were checked one by one ([benchmark](https://github.com/sugomi-dev/sugomi-js/blob/main/docs/benchmark.md#o-que-só-o-knip-aponta)):

- **What only Knip reports** is mostly a design decision or a use it does not see: files in test
  fixture folders (about 20 thousand), files that a test runner it does not know runs (over 5
  thousand), exports used in their own file, the interface of a published entry, and modules used
  as a whole (passed along, read by a computed key).
- **What only prunr reports** includes what Knip does not follow: CommonJS `const X = require(...)`
  followed by `X.name`, `module.exports = { a, b }` with unused keys, and the packages of a
  monorepo whose workspaces it does not read.

Every false positive this check found in prunr became a fixture and a fix.

## What prunr has that Knip does not

- `sugomi dead why`: the chain of imports from an entry, who uses an export, why a package is used.
- `--since <ref>`, a baseline and `--workspace <folder>` to adopt it on existing code.
- `sugomi dead fix --test-only`, which deletes what only tests use and lists the test imports it breaks.
- `misplaced-dependency` (in `dependencies`, but only tests use it) and `circular-import`.
- `namespace-export`, the equivalent of `nsExports`, sets apart what only the conservative mode
  keeps alive: Knip reports those exports by default, prunr only when asked.
- It runs without `node_modules` and without running the configs
  ([Reading without running](#reading-without-running)).

## Plugins

prunr covers the tools of Knip's 223 plugins (the list is in [Frameworks](frameworks.md)),
reading the configs without running them. Some read less than in Knip, because what is missing
only shows up when the config runs or needs a compiler: the `class` and `<script>` blocks of
Marko templates, Ember's `importSync`, Taskfile `includes`, object options in a YAML config, and
options only the command line passes (`mastra dev --dir`, `cdk --app`).

## What Knip has that prunr does not

- `--cache`, which prunr does not need: a check takes milliseconds.
- Plugin options other than `config` and `entry` (each one's `project`).

See also [Migrating from Knip](migrating-from-knip.md).
