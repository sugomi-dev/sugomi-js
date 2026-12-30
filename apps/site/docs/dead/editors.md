# Editors

`sugomi dead lsp` is a language server: it speaks LSP over stdin and stdout, and any editor with an LSP
client shows the findings as diagnostics. In VS Code, a small extension only starts it.

- **When it runs:** on start, and each time the editor opens or saves a file, the server runs the
  check on the whole project (unsaved changes do not count).
- **With the same config:** the project's `sugomi.json` applies as in `sugomi dead`, with its
  `rules`, `ignore` and baseline: what the baseline already has does not show up.
- **Where it shows up:** each finding sits on its line, or on the first line of the file when it
  has none (an `unused-file`). Dependency findings go in `package.json`, and catalog ones in
  `pnpm-workspace.yaml`.
- **How it shows up:** the severity is error or warning, as the `rules` say; the diagnostic code is
  the kind of finding (`unused-export`) and the source is `prunr`. A file that no longer has
  findings is cleared.
- **When it cannot run:** a missing or invalid `sugomi.json` becomes a message in the editor window
  (`prunr: ...`), instead of diagnostics.
- **Quick fixes:** on a finding's line, the editor offers "Fix with prunr", which does what
  `sugomi dead fix` would do with that finding alone (removes the export or the import, deletes the file,
  edits `package.json`), and, for an unused export, type or file, ignoring it with a
  `sugomi-ignore-next-line` or `sugomi-ignore-file` comment. What only tests use has no fix, as in
  `sugomi dead fix`.
- **On hover:** over a reported file, export or dependency, it shows what `sugomi dead why` says about
  it: who uses it, or that nobody does.

The project root is the folder the editor opened (its `rootUri`, or the first workspace folder);
with none, the folder the server was started in. It needs the `sugomi.json`.

The command is `npx sugomi dead lsp` (or the path to the binary). The examples below are a starting
point: adjust the file types and the command to your project.

## VS Code

Install the [prunr](https://marketplace.visualstudio.com/items?itemName=sugomi-dev.prunr)
extension from the Marketplace (`ext install sugomi-dev.prunr`). It only starts `sugomi dead lsp` in a
workspace with a `sugomi.json`. Each release also attaches `prunr.vsix` to its
[release page](https://github.com/sugomi-dev/sugomi-js/releases), to install with "Extensions: Install
from VSIX...". The `prunr.path` setting points to a binary; empty, it runs the project's prunr with
`npx`.

## Neovim

In Neovim 0.11 or newer, with the built-in API:

```lua
vim.lsp.config("prunr", {
  cmd = { "npx", "sugomi", "dead", "lsp" },
  filetypes = { "javascript", "javascriptreact", "typescript", "typescriptreact", "json", "yaml" },
  root_markers = { "sugomi.json" },
})
vim.lsp.enable("prunr")
```

## Helix

In `languages.toml`, declare the server and add it to the languages you use. A language's
`language-servers` list replaces the default one, so repeat the servers you already use:

```toml
[language-server.prunr]
command = "npx"
args = ["sugomi", "dead", "lsp"]

[[language]]
name = "typescript"
language-servers = ["typescript-language-server", "prunr"]

[[language]]
name = "javascript"
language-servers = ["typescript-language-server", "prunr"]
```

## Other editors

Any generic LSP client works: set the command to `npx sugomi dead lsp`, with the root at the folder of
`sugomi.json`.
