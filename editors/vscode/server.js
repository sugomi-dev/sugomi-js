// How the extension starts `sugomi dead lsp`, from its settings. Kept apart from `extension.js` so it
// runs without VS Code: `node --test`.

/**
 * The command, arguments and spawn options of the language server.
 * @param {{ path?: string }} settings the `prunr` settings of the workspace
 * @param {string} platform `process.platform`
 */
function serverCommand(settings, platform) {
  const path = (settings.path || "").trim();
  if (path) {
    return { command: path, args: ["dead", "lsp"], options: { shell: false } };
  }
  // On Windows `npx` is a `.cmd` script, which only a shell runs.
  return { command: "npx", args: ["sugomi", "dead", "lsp"], options: { shell: platform === "win32" } };
}

module.exports = { serverCommand };
