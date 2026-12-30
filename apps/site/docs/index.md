# Getting started

sugomi reads every `require()` and `import` of a JavaScript or TypeScript project, resolves each one the way Node.js and TypeScript do, and answers questions about the graph that follows: what nothing uses, which imports cross a boundary, what a change reaches.

It never executes your code, nor the configs of your tools.

## Install

```sh
npm i -D sugomi   # or pnpm add -D / yarn add -D / bun add -d
```

The project is called sugomi-js, and the package and the command are `sugomi`. It runs on Linux and macOS (x64 and arm64) and on Windows (x64). There is no install script: npm downloads only the binary of your platform.

## Find what nothing uses

```sh
npx sugomi dead init   # writes sugomi.json, from package.json
npx sugomi dead
```

`init` guesses where the program starts. Look at the `entries` it wrote before you trust the result: everything they reach is alive, and the rest is reported.

```console
$ npx sugomi dead
unused-file           src/legacy-report.js
unused-export         src/invoices.js: cancelInvoice
unused-export         src/money.js: Money.fromCents
unused-export         src/money.js: Money.invoiceFor
unused-dependency     left-pad
missing-dependency    src/index.js: dotenv
circular-import       src/invoices.js -> src/money.js -> src/invoices.js
unresolved-require    src/index.js: require(process.env.PLUGIN) (warning)

errors: 7, warnings: 1
```

Not sure something is safe to delete? Ask why it is alive:

```console
$ npx sugomi dead why src/money.js
src/money.js is used in production:
  src/index.js (entry)
  -> src/money.js (src/index.js:4)
```

[`sugomi dead`](./dead/) has the rest: what each finding means, how to delete it, and how to adopt it on a project with many findings.

## See what a change reaches

This one needs no config:

```console
$ npx sugomi affected src/money.js
src/index.js
src/invoices.js
src/money.js
```

With `--since main --tests`, it lists [only the tests your branch affects](./affected).

## Where to go next

| You want to | |
|---|---|
| Forbid imports between parts of the project | [Layers](./layers) |
| Ask for a spec, a name or a file in each folder | [Conventions](./conventions) |
| Move a folder without breaking imports | [Moving files](./impact) |
| Draw the modules in your README | [Module map](./map) |
| Keep `.env.example` up to date | [Environment variables](./env) |
| Fail a pull request on new problems only | [In CI](./ci) |
| Keep an AI agent inside the rules | [AI agents](./agents) |
