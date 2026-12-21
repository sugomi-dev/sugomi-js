// The JavaScript API of sugomi: each function runs the sugomi binary of this platform with
// --json and resolves to what it printed, so the API answers exactly what the CLI does.
"use strict";

const { spawn } = require("node:child_process");
const fs = require("node:fs");

const SUPPORTED = "linux-x64, linux-arm64, darwin-x64, darwin-arm64, win32-x64";

/** The path of the sugomi binary: $SUGOMI_BINARY, else the one of this platform's package. */
function binary() {
  if (process.env.SUGOMI_BINARY) {
    return process.env.SUGOMI_BINARY;
  }
  const platform = `${process.platform}-${process.arch}`;
  const executable = process.platform === "win32" ? "sugomi.exe" : "sugomi";
  let found;
  try {
    found = require.resolve(`@sugomi-js/sugomi-${platform}/${executable}`);
  } catch {
    throw new Error(
      `no binary for ${platform}. Supported: ${SUPPORTED}. If yours is one of them, ` +
        "reinstall without --omit=optional.",
    );
  }
  try {
    fs.accessSync(found, fs.constants.X_OK);
  } catch {
    fs.chmodSync(found, 0o755);
  }
  return found;
}

/**
 * Runs `sugomi <args>` in `options.cwd` (the project, by default the current folder), with
 * `options.input` on stdin; resolves to its exit code and output.
 */
function run(args, options = {}) {
  return new Promise((resolve, reject) => {
    const child = spawn(binary(), args, { cwd: options.cwd ?? process.cwd() });
    let stdout = "";
    let stderr = "";
    child.stdout.on("data", (chunk) => {
      stdout += chunk;
    });
    child.stderr.on("data", (chunk) => {
      stderr += chunk;
    });
    child.on("error", reject);
    child.on("close", (code) => resolve({ code, stdout, stderr }));
    child.stdin.end(options.input ?? "");
  });
}

/**
 * Runs `sugomi <args> --json`; resolves to the JSON it printed. Exit code 1 means findings, not
 * failure: it rejects only on a usage error or an invalid project (exit code 2).
 */
async function json(args, options = {}) {
  const { code, stdout, stderr } = await run([...args, "--json"], options);
  if (code !== 0 && code !== 1) {
    const error = new Error(stderr.trim().replace(/^error: /, "") || `sugomi exited with ${code}`);
    error.code = code;
    throw error;
  }
  return JSON.parse(stdout);
}

/** The flags of a report: the level, the paths and the ref changes are taken since. */
function reportFlags(options) {
  const flags = [];
  if (options.level) flags.push("--level", options.level);
  for (const glob of [options.paths ?? []].flat()) flags.push("--paths", glob);
  if (options.since) flags.push("--since", options.since);
  if (options.asOf) flags.push("--as-of", options.asOf);
  return flags;
}

/**
 * Every rule of sugomi.json over the project, or over `options.file`, as on disk or as
 * `options.text` would leave it.
 */
function check(options = {}) {
  const args = ["check", ...reportFlags(options)];
  if (options.file) args.push("--file", options.file);
  if (options.text !== undefined) args.push("--stdin");
  return json(args, { cwd: options.cwd, input: options.text });
}

/** What moving `path` to `to` would change. It never moves anything: the CLI's --apply does. */
function impact(path, to, options = {}) {
  return json(["impact", path, "--to", to], options);
}

/** Where the importers of each folder come from, for the files `options.glob` matches. */
function orphans(options = {}) {
  return json(["orphans", ...(options.glob ? [options.glob] : [])], options);
}

/** The rules that apply to `path`, and what each asks of it. */
function describe(path, options = {}) {
  return json(["describe", path], options);
}

/** The shape a new file at `path` must have. */
function scaffold(path, options = {}) {
  return json(["scaffold", path], options);
}

/** The decisions of sugomi.json, or the one whose id is `id`. */
function decisions(id, options = {}) {
  return json(["decisions", ...(id ? [id] : [])], options);
}

/** The unused files, exports and dependencies. */
function dead(options = {}) {
  return json(["dead"], options);
}

module.exports = { binary, run, json, check, impact, orphans, describe, scaffold, decisions, dead };
