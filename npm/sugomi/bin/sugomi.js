#!/usr/bin/env node
// Runs the sugomi binary of this platform, from its @sugomi-js/sugomi-<platform> package.
"use strict";

const { spawnSync } = require("node:child_process");
const { binary } = require("../index.js");

function fail(message) {
  console.error(`sugomi: ${message}`);
  process.exit(2);
}

let found;
try {
  found = binary();
} catch (error) {
  fail(error.message);
}

const result = spawnSync(found, process.argv.slice(2), { stdio: "inherit" });
if (result.error) {
  fail(result.error.message);
}
process.exit(result.status ?? 1);
