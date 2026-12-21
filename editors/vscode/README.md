# prunr for VS Code

Dead code in a Node.js project, right in the editor:
- unused files, exports and types;
- unused, undeclared or misplaced dependencies;
- circular imports, and the rest of what [prunr](https://github.com/sugomi-dev/sugomi-js) finds.

prunr follows CommonJS (`require`, `module.exports`) as well as ES modules and TypeScript.

![An unused import and an unused export underlined in a CommonJS file, with the count of findings of each file in the explorer](https://raw.githubusercontent.com/sugomi-dev/sugomi-js/main/editors/vscode/images/diagnostics.png)

The extension starts `sugomi dead lsp`, prunr's language server, which ships in the
[sugomi](https://www.npmjs.com/package/sugomi) package. The analysis, the `sugomi.json` and the
findings are the same as `sugomi dead` in the terminal or in CI, so what the editor shows is what
CI fails on.

## Getting started

1. Install sugomi in the project:

   ```sh
   npm i -D sugomi   # or pnpm add -D / yarn add -D / bun add -d
   ```

2. Create a `sugomi.json`:

   ```sh
   npx sugomi dead init
   ```

   It reads the entries from `package.json` (`main`, `bin`, `exports`, the scripts), and translates
   a Knip config when there is one.

3. Open the project in VS Code. The extension turns on in a workspace with a `sugomi.json`, at the
   root or in a folder one level down.

## What you get

**Diagnostics.**
- prunr checks the project when you open or save a file, and each finding is a squiggle on its
  line: the export, the import, or the dependency in `package.json`.
- An unused file is reported on its first line.
- Findings the `rules` in the `dead` section of `sugomi.json` set to `warn` show as warnings, the others as errors.
- They are all listed in the Problems panel (`Ctrl+Shift+M`).

**Quick fixes.** On a finding, open the light bulb (`Ctrl+.`):
- **Fix with prunr** applies what `sugomi dead fix` would do for that one finding. It removes the
  export or the import, deletes the unused file, or edits `package.json`.
- **Ignore with sugomi-ignore-next-line** (for an export or a type) and **Ignore with
  sugomi-ignore-file** (for a file) add the comment that tells prunr to leave it alone.

**Why is it unused?** Hover a finding about a file, an export or a dependency to see what
`sugomi dead why` says: the chain of imports from an entry, who uses an export, or why a package counts
as used.

## Configuration

The findings are configured in the `dead` section of `sugomi.json`, as for the command line. In it, `entries`, `ignore`
and `rules` set the entries, the ignored files and the severity of each finding. See the
[configuration guide](https://github.com/sugomi-dev/sugomi-js/blob/main/crates/prunr/README.md#configuration).

| Setting | Default | What it is |
|---|---|---|
| `prunr.path` | `""` | The sugomi binary. Empty runs the project's sugomi with `npx sugomi dead lsp`. |

## Other editors

`sugomi dead lsp` works with any editor that has a language server client, such as Neovim and Helix.
See [Editors](https://github.com/sugomi-dev/sugomi-js/blob/main/docs/guide/en/editors.md).

## Development

```sh
npm install
npm test          # the server command, with node --test
npx vsce package  # builds prunr-<version>.vsix
```
