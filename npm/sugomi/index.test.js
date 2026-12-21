// The JavaScript API, against the sugomi binary `cargo build` leaves in target/debug.
"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { test } = require("node:test");

const executable = process.platform === "win32" ? "sugomi.exe" : "sugomi";
process.env.SUGOMI_BINARY ??= path.resolve(__dirname, "../../target/debug", executable);
const sugomi = require("./index.js");

function project(files) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "sugomi-api-"));
  for (const [file, text] of Object.entries(files)) {
    fs.mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
    fs.writeFileSync(path.join(root, file), text);
  }
  return root;
}

const layered = () =>
  project({
    "sugomi.json": JSON.stringify({
      dead: { entries: { production: ["ui/a.js"] } },
      decisions: [{ id: "ADR-1", title: "The UI asks the API" }],
      layers: { forbid: [{ id: "ui-pure", from: "ui", to: "db", decision: "ADR-1" }] },
    }),
    "ui/a.js": "require('../db/q');",
    "db/q.js": "",
  });

test("check resolves to the findings, on disk or as a text would leave a file", async () => {
  const cwd = layered();
  const report = await sugomi.check({ cwd });
  assert.deepEqual(
    report.findings.map((f) => [f.rule, f.file, f.line]),
    [["ui-pure", "ui/a.js", 1]],
  );
  const planted = await sugomi.check({ cwd, file: "ui/a.js", text: "// nothing" });
  assert.deepEqual(planted.findings, []);
  const filtered = await sugomi.check({ cwd, level: "warn", paths: ["ui/**"], asOf: "2026-12-21" });
  assert.deepEqual(filtered.findings, []);
});

test("impact, orphans, describe, scaffold, decisions and dead answer as the CLI does", async () => {
  const cwd = layered();
  const moved = await sugomi.impact("db/q.js", "lib/q.js", { cwd });
  assert.equal(moved.moves[0].to, "lib/q.js");
  const orphans = await sugomi.orphans({ cwd, glob: "db" });
  assert.deepEqual(orphans.files, [{ file: "db/q.js", module: ".", importedBy: "inside-only" }]);
  assert.ok((await sugomi.orphans({ cwd })).folders.length > 0);
  assert.equal((await sugomi.describe("ui/b.js", { cwd })).rules[0].id, "ui-pure");
  assert.equal((await sugomi.scaffold("ui/b.js", { cwd })).path, "ui/b.js");
  assert.equal((await sugomi.decisions(undefined, { cwd })).decisions[0].id, "ADR-1");
  assert.equal((await sugomi.decisions("ADR-1", { cwd })).id, "ADR-1");
  assert.ok(Array.isArray((await sugomi.dead({ cwd })).findings ?? []));
});

test("a usage error or an invalid project rejects with the exit code", async () => {
  const cwd = project({ "sugomi.json": "{" });
  await assert.rejects(sugomi.check({ cwd }), (error) => {
    assert.equal(error.code, 2);
    assert.match(error.message, /^invalid sugomi.json/);
    return true;
  });
  await assert.rejects(sugomi.json(["check", "--level", "nope"], { cwd }), /usage: sugomi check/);
  const { code, stdout } = await sugomi.run(["--version"]);
  assert.equal(code, 0);
  assert.match(stdout, /^sugomi /);
});

test("the binary is SUGOMI_BINARY, else that of this platform's package", () => {
  assert.equal(sugomi.binary(), process.env.SUGOMI_BINARY);
  const saved = process.env.SUGOMI_BINARY;
  delete process.env.SUGOMI_BINARY;
  try {
    assert.throws(() => sugomi.binary(), /no binary for .*reinstall without --omit=optional/);
  } finally {
    process.env.SUGOMI_BINARY = saved;
  }
});
