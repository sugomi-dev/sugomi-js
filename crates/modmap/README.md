# modmap

**Draws the module graph of your JavaScript or TypeScript project, in Mermaid, into your docs.**
modmap reads every `require()` and `import`, and keeps the diagram between two markers of your
README up to date. GitHub renders it, and a pull request whose diagram is stale fails.

<!-- sugomi:map:start tests/fixtures/commonjs-api -->
```mermaid
flowchart LR
  subgraph s0["src"]
    n0["config.js"]
    n3["index.js"]
  end
  subgraph s1["src/db"]
    n1["index.js"]
    n2["models.js"]
  end
  subgraph s2["src/routes"]
    n4["orders.js"]
    n5["users.js"]
  end
  subgraph s3["src/services"]
    n6["mailer.js"]
    n7["templates.js"]
  end
  n1 --> n0
  n1 --> n2
  n2 --> n1
  n3 --> n0
  n3 --> n4
  n3 --> n5
  n4 --> n2
  n4 --> n6
  n5 --> n2
  n6 --> n0
  n6 --> n7
  classDef cycle stroke:#cf222e,stroke-width:2px
  class n1,n2 cycle
  linkStyle 1,2 stroke:#cf222e,stroke-width:2px
```
<!-- sugomi:map:end -->

<sub>The diagram of [`tests/fixtures/commonjs-api/`](tests/fixtures/commonjs-api/), drawn by
modmap. The red ones are a cycle: `db/index.js` and `db/models.js` import each other.</sub>

- **Zero config:** the options of a diagram live in its marker, and there is no config file.
- **Readable by default:** a node per file up to 30 files, else a node per folder, at the deepest
  level that keeps to 30 nodes. Tests and packages are left out until you ask, and Node.js builtins
  always.
- **Cycles in red**, between files or between folders, but not through `import type`: those are
  gone once TypeScript compiles.
- **Reads code, not text:** each file is parsed (with [oxc](https://oxc.rs)), and each import
  resolved the way Node.js and TypeScript do: `tsconfig` `paths`, `package.json` `imports`,
  `.js` written for a `.ts`.
- **CommonJS and ESM alike**, TypeScript and JSX included.
- **Fast:** one Rust binary, files parsed in parallel.

## Quick start

Write the two markers where the diagram goes, in any Markdown file, on lines of their own:

```md
## Modules

<!-- sugomi:map:start -->
<!-- sugomi:map:end -->
```

Then run modmap in the root of the project. It draws every diagram of every Markdown file:

```console
$ npx sugomi map
Updated README.md:3
```

Run it again whenever you like: it only writes a diagram that changed.

## Options

The options of a diagram go in its start marker, as flags:

```md
<!-- sugomi:map:start src/api --depth 2 --exclude **/*.generated.ts -->
<!-- sugomi:map:end -->
```

| Option | Default | |
| --- | --- | --- |
| `<folder>` | the folder of the Markdown file | The folder drawn, from the Markdown file's |
| `--depth <n>` | | A node per folder, `<n>` levels below the folder drawn |
| `--files` | | A node per file, however many |
| `--include <glob>` | every file | Only the files that match, from the folder drawn (`api/**`) |
| `--exclude <glob>` | | Not the files that match (`**/*.stories.tsx`); repeat it for more |
| `--packages` | | The npm packages each module imports, as nodes |
| `--tests` | | The tests too: `test/`, `tests/`, `__tests__/`, `__mocks__/`, `*.test.*`, `*.spec.*` |
| `--focus <path>` | | Only this file or folder, from the folder drawn, and the files it imports or is imported by |
| `--reaches <path>` | | Only this file or folder, and the files that reach it through imports: what a change to it can break |
| `--format <name>` | `mermaid` | `dot` prints a Graphviz digraph instead, and `html` a page to explore ([below](#a-page-to-explore-the-graph)); only with `--print` |

`--focus` and `--reaches` can be repeated and put together (a file is drawn when both keep it),
and `--depth` groups what they keep into folders.

So in a monorepo, `apps/web/README.md` with bare markers draws `apps/web`, and
`docs/architecture.md` can draw the whole repository by folder with
`<!-- sugomi:map:start .. --depth 2 -->`.

## What the diagram shows

| In the code | In the diagram |
| --- | --- |
| A file | A node, inside a box of its folder |
| A folder, with `--depth` or when the files are many | A node named `folder/`, inside a box of its parent |
| `require()`, `import`, `import()`, `export ... from` | An arrow `-->` to the module imported |
| `import type`, or an import of types only | A dashed arrow `-.->` |
| Modules that import each other, in a loop | Red nodes and arrows |
| A folder with a cycle inside | A red node |
| A package (with `--packages`) | A hexagon |

Not drawn: imports of JSON, CSS and other files that are not code, of a file outside the folder
drawn, and an `import()` or `require()` of a name only known at runtime. An import of a file that
does not exist (often an alias only the bundler knows) is left out, with a warning on stderr; so is
a file that does not parse.

## Usage

```sh
npx sugomi map                       # draw every diagram of every Markdown file
npx sugomi map README.md             # only the diagrams of README.md
npx sugomi map --check               # write nothing; exit 1 when one is stale
npx sugomi map --print src --depth 1 # print a diagram, with the options of a marker
npx sugomi map --print --focus src/db --format dot | dot -Tsvg > db.svg # with Graphviz
npx sugomi map --print --format html > map.html                       # a page to explore
```

## A page to explore the graph

`npx sugomi map --print --format html > map.html` writes one HTML file that fetches nothing.
Mermaid is inside it and draws the graph, with folders as boxes and a color for each top folder.
The file weighs about 3.6 MB, Mermaid included. It takes every option of `--print`, including
`--depth`, `--focus` and `--reaches`.

- The side panel gives the numbers: modules, imports, files on import loops and findings.
- **Click a node** to see it in a panel: what it imports, what imports it and its findings. Its
  imports and importers stay lit, and the rest fades.
- **Moving around:** drag to pan, scroll to zoom, and `⤢` fits the graph to the screen.
- **Search:** the box (or `/`) marks the files and folders whose path holds what you type, and
  Enter jumps to the first one.
- **Folders:** click a folder in the list to fold it into one node, and the node to unfold it. A
  project of more than 60 files opens with its top folders folded.
- **Marks:** import loops are red with `↻`, and imports of types only are dashed.
- **Findings:** with a `layers` section in `sugomi.json`, the page lists what `sugomi layers`
  finds over the whole project. Click a finding to select its file. An import a finding blames is
  drawn thick and orange.
- **Themes:** light and dark, following the system, with `◐` to switch.

With no diagram in the Markdown files, `npx sugomi map` prints the one of the project and
how to keep it.

| Exit code | Meaning |
| --- | --- |
| 0 | The diagrams are drawn, or up to date |
| 1 | `--check`: a diagram is stale |
| 2 | An error: a wrong marker or argument, a folder that does not exist |

## In CI

Fail a pull request whose diagrams are not the graph of its code; each stale one is an error on
its marker:

```yaml
- uses: actions/checkout@v4
- uses: sugomi-dev/sugomi-js/modmap@v0
  with:
    check: true
```

Or redraw them and commit, on every push to `main`:

```yaml
on:
  push:
    branches: [main]

permissions:
  contents: write

jobs:
  modmap:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: sugomi-dev/sugomi-js/modmap@v0
        with:
          commit: true
```

| Input | Default | |
| --- | --- | --- |
| `check` | `false` | Write nothing; fail when a diagram is stale |
| `commit` | `false` | Commit and push the Markdown files when a diagram changed; needs `contents: write` |
| `commit-message` | `docs: redraw the module diagrams` | |
| `files` | every Markdown file | Only these Markdown files, separated by spaces |
| `working-directory` | `.` | The root of the project |
| `version` | `latest` | The version of `sugomi` to run |

A push with the workflow's `GITHUB_TOKEN` starts no other workflow, so the commit cannot loop.

## License

MIT
