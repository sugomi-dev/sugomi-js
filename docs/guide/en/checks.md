# Findings

prunr reads each file only once, builds a module graph from the entries and runs every check on
that same graph.

| Finding | When |
|---|---|
| `unused-file` | No production entry reaches the file. If only the tests reach it, the line says `(only tests use it)`: delete it along with the tests. |
| `unused-export` | No production file uses the export, not even the file it is in. Static methods of an exported class count as exports (`Invoice.total`). Also marks `(only tests use it)`. |
| `unused-type` | An exported type alias (`type`) or interface that no production file uses, not even its own file. A value with the same name (`interface C` next to `class C`) stays `unused-export`. Also marks `(only tests use it)`. |
| `unused-enum-member` | No production file reads the member of an exported enum (`Color.Blue`), not even its own file. Reading the whole enum (`Object.values(Color)`, `Color[key]`, passing it along) uses every member. Also marks `(only tests use it)`. |
| `unused-class-member` | A public method of an exported class (`Cart.legacyTotal`) that no production file calls. Without types, the analysis is conservative: any read of a property with the same name, on any object (`cache.clear()`), counts as a use. Left out: methods of a class that extends or implements another (they may be called through what they override), decorated ones, private and protected ones, the `constructor`, conventionally named ones (`toString`, `toJSON`, `then`...), those of an unused class (already reported as a whole) or of an entry, and all of those in a published package: there, a class the code reaches may reach whoever installs the package. Also marks `(only tests use it)`. |
| `namespace-export` | Off by default: turn it on with `rules` or `--include namespace-export`. An export that no file names and that is alive only because its module is used as a whole through a namespace (`import * as ns` passed along, `Object.keys(ns)`, `ns[key]`), like Knip's `nsExports` and `nsTypes`. It may really be alive (a table read by key), so it is not reported unless asked, and `sugomi dead fix` leaves it alone. |
| `duplicate-export` | Two or more ESM exports of a file are the same binding (`export { format, format as formatDate }`): whoever imports picks one name, and the others are interface for nothing. `default` together with a name (`export default a; export { a }`) does not count, nor do the exports of an entry (the `GET` and `POST` of a route, a compatibility alias in a library) or of a CommonJS object, which is usually a table. A `sugomi-ignore-next-line` before one of the names keeps the alias. |
| `unused-import` | A `require` or `import` declares a binding the file never uses (`const x = require("./x")`, a destructured property, `import { a } from "./x"`). A bare `require("./x");` or `import "./x";`, for its side effect, does not count. |
| `unused-ignore` | A `sugomi-ignore-next-line` or `sugomi-ignore-file` comment prevents no finding. See [Ignoring in code](ignore.md). |
| `unused-dependency` | The package is in `dependencies` or `devDependencies`, but no file imports it, no `package.json` script runs it and no used package requires it as a `peerDependencies` entry. |
| `misplaced-dependency` | The package is in `dependencies`, but only the tests import it: it belongs in `devDependencies`. |
| `missing-dependency` | The file imports a package that no `package.json` above it declares: the package's, the root's, or a nested one with its own dependencies (a test harness in `tests/smoke/package.json`), the way Node looks in each folder above the file. Node built-in modules (`fs`, `node:fs`) and Bun's (`bun`, `bun:test`), specifiers with a scheme (`data:...`, `virtual:...`) and packages the repository versions in `node_modules` (a helper in `test/node_modules/`) do not count. |
| `missing-binary` | A `package.json` script runs a binary (`eslint`, `c8`) that only an undeclared package provides: it is in `node_modules` as a dependency of another package, and can disappear with it. A command no installed package provides belongs to the system (`git`, `docker`) and does not count, nor does one a runner downloads (`npx x`, `pnpm dlx x`). Needs the dependencies installed. |
| `unused-catalog-entry` | An entry of the `catalog:` (or of a named catalog under `catalogs:`) of `pnpm-workspace.yaml` that no `package.json` of the repository takes with `"catalog:"`, `"catalog:default"` or `"catalog:<name>"`, in any dependency field. Printed as `lodash`, or `react (catalog legacy)` in a named catalog, at the entry's line of `pnpm-workspace.yaml`. Left out by `--production`. |
| `optional-peer-import` | Warning: production code imports a package that `package.json` declares only as an optional peer (`peerDependenciesMeta`), and not in `dependencies`: whoever installs the package may not have it. Printed as `src/index.js: pg, an optional peer dependency`, at the import's line. Only an import that loads the package along with the file counts: a `require` inside a `try` or a function, an `import()` and a type-only import are the normal ways to use an optional peer, and are not reported. |
| `circular-import` | There is a `require` or `import` cycle. Each group of files in a cycle is reported once, by the shortest path. Type-only imports (`import type`) do not count: they disappear at compile time. |
| `unparsed-file` | **Warning:** a file the graph reaches does not parse (a syntax error, or syntax prunr does not read, such as Flow). What it imports and exports is unknown, so the rest of the graph may be incomplete. Does not fail the check. A broken file that nothing reaches (a test fixture that is broken on purpose) is only `unused-file`. |
| `unresolved-require` | **Warning:** a `require` with a dynamic path (`require(name)`), with a pattern that reaches no file, or that points to a file that does not exist. Does not fail the check. |

The files in a fixtures folder inside a test folder (`test/fixtures/`, `__tests__/__fixtures__/`,
`test/samples/`) are data the tests read: what they import counts as a use, but nothing in them
is reported.

Each kind of finding has a severity the `dead.rules` of `sugomi.json` change (`error`, `warn` or
`off`), and `ignore` leaves out the findings of generated files ([Configuration](configuration.md)).
To check while you edit, `sugomi dead --watch` looks at the project's files every 300 ms and
prints a new report after each change (an invalid `sugomi.json` mid-edit is reported as an error
and the watch goes on; it ends when `sugomi.json` is gone). In an editor, the
[language server](editors.md) does the same each time you save.

For a single run, `sugomi dead --include unused-file,unused-export` reports only those kinds and
`--exclude circular-import` drops one; both take a comma-separated list and can be repeated. An
unknown kind is an error (exit code `2`).

Tests do not keep code alive: what only the tests use is dead in production. A file that neither
production nor tests reach produces no other findings and keeps nothing alive. In the JSON, the
findings only the tests use have `"testOnly": true`.

A package that another used package requires in `peerDependencies` (`@tiptap/pm` for
`@tiptap/react`, `vite` for `@vitejs/plugin-react`) is used the same way the other one is: in
production, if the other is used in production, and only in tests, if the other is used only in
tests. Peers are read from the `package.json` installed in `node_modules`, optional ones
included.

When in doubt, prunr is conservative: when the result of a `require` is passed along or accessed
by a computed key, the whole module counts as used. It is better to let a dead export through
than to report a live one. What can be proven does not count: a literal key (`ns["a"]`,
``ns[`a`]``) uses only `a`, and testing the module (`typeof ns`, `!ns`, `ns == null`, `if (ns)`)
reads no export. `namespace-export` shows what only the conservative mode keeps alive.

## Why something is alive: `sugomi dead why`

`sugomi dead why` answers with the same graph as the check, before you delete (or keep) something:

```console
$ sugomi dead why src/money.js
src/money.js is used in production:
  src/index.js (entry)
  -> src/money.js (src/index.js:4)

$ sugomi dead why src/money.js:Money.format
src/money.js: Money.format is used by:
  src/invoices.js:1 (production)

$ sugomi dead why express
express is used by:
  src/index.js:1 (production)
```

- A file: the shortest chain of imports from a production entry, or from a test when only the
  tests reach it; if nothing reaches it, who imports it.
- `file:export` (with `.` for a static method, `Money.format`): the files that use it, each marked
  `production`, `test` or `unreached`, and `through <file>` when the use comes through a file that
  re-exports it. It also says when the export belongs to an entry (its interface) or is used in
  its own file, the two cases that are not reported (the second, unless
  `exports.reportUsedInFile` is on).
- A package: the files that import it, the scripts that run it, the tools and frameworks that
  load it and the packages that require it as a peer. A `@types/x` stays while `x` is used.

## Stylesheets

A file that imports a stylesheet (`import "./globals.css"`, also `.scss`, `.sass`, `.less` and
`.pcss`) uses the packages it loads:

```css
@import "tailwindcss";
@import url("normalize.css");
@plugin "daisyui";
@import "./fonts.css"; /* also read, and its packages count */
```

- `@import`, `@use`, `@forward`, `@plugin`, `@reference` and `@config` count, with quotes or
  `url(...)`, outside comments.
- A name without `./` that points to a file next to the stylesheet (`@import "variables"`, the
  Sass partial `_mixins.scss`) is local, as in Sass and `postcss-import`; otherwise it is a
  package. The webpack `~` is ignored, and addresses (`https://...`) and Sass modules
  (`sass:math`) are left out.
- The use is of the same kind as the importing file: production or test.

## Dynamic `require`

A `require` built at runtime from a relative path becomes a pattern:
`` require(`./handlers/${name}`) `` and `require("./handlers/" + name)` use, as a whole, every
file in `handlers/` (each `${...}` stands for a segment without `/`, and a folder stands for its
`index`).

## ESM and TypeScript

`.js`, `.cjs`, `.mjs`, `.jsx`, `.ts`, `.cts`, `.mts` and `.tsx` files go into the same graph.
`.d.ts` files are left out, except those a package publishes written by hand: the
`src/index.d.ts` of a `"types": "./lib/index.d.ts"` (in the `types` field or the `types` condition
of `exports`) is an entry, and what it exports or re-exports is the package's interface. Its
imports are type-only, and one that does not resolve (a build folder) is not reported. A `.ts`
file that only declares types, some of them of a module or of the global scope
(`declare module "koa" { ... }`, `declare global { ... }`), is used without an import: TypeScript
reads it by itself. An ESM file can import a CommonJS one and vice versa:

- The `default` imported from a CommonJS file is `module.exports`, as in Node.
- `import`, `import type`, `import()` with a static path, `import x = require()`, `export`,
  `export default`, `export =` and the static methods of exported classes are read as in
  CommonJS. Exported types and interfaces with no use are `unused-type`, and enums `unused-export`.
- `export { a } from`, `export * from` and `export * as ns from` pass the use on to the source
  file, and the dead export is reported where it is defined, not in the barrel. The re-exports of
  a production entry count as used: they are its interface.
- A JSDoc type `import("./x").Name` (in `@param`, `@type`, `@typedef`...) uses `Name` from `./x`,
  and `import("./x")` with no member uses the whole module: a file of JSDoc types only is not
  `unused-file`. Like type-only imports, they do not form a `circular-import`.
- Resolution follows TypeScript: `./a.js` finds `a.ts`, and the `paths` of `tsconfig.json` and the
  `imports` (`#internal`) of `package.json` apply.
- `@types/x` counts as used when `x` is used; `@types/node`, when the project has TypeScript or
  uses a Node module. Importing `x` with only `@types/x` declared is not `missing-dependency`.

## Limitations

- **A re-export nobody uses is not reported** when the source export has another use: the
  finding stays where the export is defined.
- **Dependencies named only in the config of a tool prunr does not know** show up as
  `unused-dependency`. Those of the tools listed in [Frameworks](frameworks.md) (ESLint plugins,
  Babel presets...) are read; for the others, use `dependencies.ignore`, or point to the config
  with the plugin's options ([Configuration](configuration.md#options)) when it is not where it
  usually is.
