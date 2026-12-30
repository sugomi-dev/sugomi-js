# sugomi dead

`sugomi dead` starts from the entries of your project, follows every import, and reports what is left: files, exports, types and dependencies that nothing uses. From the same graph, it points out undeclared dependencies and circular imports.

::: info It is also called prunr
prunr was the name of this tool when it was a package of its own. Some messages, the VS Code extension and parts of these pages still use it.
:::

## Start

```sh
npx sugomi dead init   # writes sugomi.json, from package.json or your Knip config
npx sugomi dead
```

`sugomi.json` says where the program starts:

```json
{
  "$schema": "https://unpkg.com/sugomi/schema.json",
  "dead": {
    "entries": {
      "production": ["src/index.js", "bin/cli.js"],
      "test": ["test/**"]
    }
  }
}
```

The files your `scripts` run are entries already, and so are the ones your [framework or test runner](./frameworks) finds by itself. List only the rest.

What only the tests use counts as dead in production, and is marked `(only tests use it)`.

## Too many findings?

Usually an entry is missing. Look first at the `unused-file` ones: a file that you know is alive tells you what isn't being followed. Then:

- `sugomi dead why <file>` shows [who imports it](./checks#why-something-is-alive-sugomi-dead-why).
- Add what starts by itself, such as a worker or a migration, to `entries.production`.
- Leave out generated code with [`ignore`](./configuration#options), and a single export with [a comment](./ignore).
- Record what is left in [a baseline](./ci#adopting-on-legacy-code), so that only new findings fail.

## Commands

| | |
|---|---|
| `sugomi dead` | Lists the findings |
| `sugomi dead fix` | [Removes them](./fix). `--dry-run` shows the changes first |
| `sugomi dead why <target>` | Explains why a file, a `file:export` or a package is alive |
| `sugomi dead init` | Writes a first `sugomi.json` |
| `sugomi dead baseline` | Accepts the findings of today |
| `sugomi dead lsp` | The findings [in your editor](./editors) |

These options go with `sugomi dead`:

| | |
|---|---|
| `--since <ref>` | Only what that git ref did not have |
| `--production` | [Only what ships](./ci#only-what-ships-to-production) |
| `--strict` | [Each package of a monorepo held to its own dependencies](./monorepos#strict-mode) |
| `--workspace <folder>` | Only the findings of one package of a monorepo |
| `--include`, `--exclude <kinds>` | Which kinds of findings to report |
| `--summary` | Counts by kind and package |
| `--watch` | Checks again after each change |
| `--json`, `--github`, `--sarif`, `--codeclimate`, `--markdown` | [Other formats](./ci#other-formats) |
