const test = require("node:test");
const assert = require("node:assert");
const { serverCommand } = require("./server");

test("without a path, the server is the project's sugomi through npx", () => {
  assert.deepStrictEqual(serverCommand({}, "linux"), {
    command: "npx",
    args: ["sugomi", "dead", "lsp"],
    options: { shell: false },
  });
  assert.deepStrictEqual(serverCommand({ path: "  " }, "win32"), {
    command: "npx",
    args: ["sugomi", "dead", "lsp"],
    options: { shell: true },
  });
});

test("a path runs that sugomi binary", () => {
  assert.deepStrictEqual(serverCommand({ path: "/opt/sugomi" }, "win32"), {
    command: "/opt/sugomi",
    args: ["dead", "lsp"],
    options: { shell: false },
  });
});
