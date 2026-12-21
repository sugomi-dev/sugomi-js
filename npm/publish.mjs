// Publishes the npm packages of one release of a tool: a package per platform binary, then the
// tool's package, which depends on them. Run by .github/workflows/release.yml with npm trusted
// publishing (OIDC), so no token is involved.
//
// usage: node npm/publish.mjs <tool> <version> <artifacts dir>
// The binaries are in <artifacts dir>/<tool>-<platform>/. With DRY_RUN=1 it only packs each
// package and lists its files.
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";

// Each tool: the names it is published under (its package and the package of a platform), and
// the files copied next to its launcher. prunr is published under @prunr, its first scope, and
// under @sugomi-js, until @prunr is retired.
const tools = {
  prunr: {
    names: [
      { main: "@prunr/prunr", platformPackage: (platform) => `@prunr/${platform}` },
      { main: "@sugomi-js/prunr", platformPackage: (platform) => `@sugomi-js/prunr-${platform}` },
    ],
    files: ["README.md", "LICENSE", "crates/prunr/schema.json"],
  },
  envdrift: {
    names: [
      {
        main: "@sugomi-js/envdrift",
        platformPackage: (platform) => `@sugomi-js/envdrift-${platform}`,
      },
    ],
    files: ["crates/envdrift/README.md", "LICENSE"],
  },
  modmap: {
    names: [
      {
        main: "@sugomi-js/modmap",
        platformPackage: (platform) => `@sugomi-js/modmap-${platform}`,
      },
    ],
    files: ["crates/modmap/README.md", "LICENSE"],
  },
  sugomi: {
    names: [
      {
        main: "sugomi",
        platformPackage: (platform) => `@sugomi-js/sugomi-${platform}`,
      },
    ],
    files: ["crates/sugomi/README.md", "LICENSE"],
  },
};

const [tool, version, artifacts] = process.argv.slice(2);
if (!tools[tool] || !version || !artifacts) {
  throw new Error(
    `usage: node npm/publish.mjs <${Object.keys(tools).join(" | ")}> <version> <artifacts dir>`,
  );
}
const { names, files } = tools[tool];

const root = path.resolve(import.meta.dirname, "..");
const main = JSON.parse(fs.readFileSync(path.join(root, `npm/${tool}/package.json`), "utf8"));
const platforms = {
  "darwin-arm64": { os: "darwin", cpu: "arm64" },
  "darwin-x64": { os: "darwin", cpu: "x64" },
  "linux-arm64": { os: "linux", cpu: "arm64" },
  "linux-x64": { os: "linux", cpu: "x64" },
  "win32-x64": { os: "win32", cpu: "x64" },
};

function published(name) {
  try {
    execFileSync("npm", ["view", `${name}@${version}`, "version"], { stdio: "pipe" });
    return true;
  } catch {
    return false;
  }
}

const dryRun = process.env.DRY_RUN === "1";

function publish(directory, name) {
  if (dryRun) {
    execFileSync("npm", ["pack", "--dry-run"], { cwd: directory, stdio: "inherit" });
    return;
  }
  if (published(name)) {
    console.log(`${name}@${version} is already published`);
    return;
  }
  execFileSync("npm", ["publish", "--access", "public", "--provenance"], {
    cwd: directory,
    stdio: "inherit",
  });
}

const common = {
  version,
  license: main.license,
  repository: main.repository,
  homepage: main.homepage,
};

for (const { main: mainName, platformPackage } of names) {
  for (const [platform, { os: system, cpu }] of Object.entries(platforms)) {
    const name = platformPackage(platform);
    const executable = system === "win32" ? `${tool}.exe` : tool;
    const directory = fs.mkdtempSync(path.join(os.tmpdir(), `${tool}-`));
    fs.copyFileSync(
      path.join(artifacts, `${tool}-${platform}`, executable),
      path.join(directory, executable),
    );
    fs.chmodSync(path.join(directory, executable), 0o755);
    const manifest = {
      name,
      ...common,
      description: `The ${tool} binary for ${platform}`,
      os: [system],
      cpu: [cpu],
      files: [executable],
    };
    fs.writeFileSync(path.join(directory, "package.json"), `${JSON.stringify(manifest, null, 2)}\n`);
    publish(directory, name);
  }

  const directory = fs.mkdtempSync(path.join(os.tmpdir(), `${tool}-`));
  fs.cpSync(path.join(root, `npm/${tool}`), directory, { recursive: true });
  for (const file of files) {
    fs.copyFileSync(path.join(root, file), path.join(directory, path.basename(file)));
  }
  const optionalDependencies = Object.fromEntries(
    Object.keys(platforms).map((platform) => [platformPackage(platform), version]),
  );
  const manifest = { ...main, name: mainName, version, optionalDependencies };
  fs.writeFileSync(path.join(directory, "package.json"), `${JSON.stringify(manifest, null, 2)}\n`);
  publish(directory, mainName);
}
