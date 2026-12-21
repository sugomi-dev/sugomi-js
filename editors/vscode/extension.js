// The prunr extension: starts `sugomi dead lsp` for workspaces with a `sugomi.json`, so the findings
// show up as diagnostics. All the analysis is in prunr itself.

const vscode = require("vscode");
const { LanguageClient } = require("vscode-languageclient/node");
const { serverCommand } = require("./server");

/** @type {LanguageClient | undefined} */
let client;

function activate(context) {
  const settings = vscode.workspace.getConfiguration("prunr");
  const server = serverCommand({ path: settings.get("path") }, process.platform);
  const folder = vscode.workspace.workspaceFolders?.[0]?.uri.fsPath;
  const executable = { ...server, options: { ...server.options, cwd: folder } };
  client = new LanguageClient(
    "prunr",
    "prunr",
    { run: executable, debug: executable },
    {
      documentSelector: ["javascript", "javascriptreact", "typescript", "typescriptreact", "vue", "svelte", "json", "yaml"].map(
        (language) => ({ scheme: "file", language }),
      ),
    },
  );
  context.subscriptions.push(client);
  return client.start();
}

function deactivate() {
  return client?.stop();
}

module.exports = { activate, deactivate };
