# Monorepos

In a repository with several packages, prunr builds a single graph and checks the dependencies of
each package. It finds the packages through each tool's declaration, adding up what it finds:

| Tool | Where it declares the packages |
|---|---|
| npm, yarn, bun | `workspaces` of the root `package.json` (a list or `{ "packages": [...] }`) |
| pnpm | `packages` of `pnpm-workspace.yaml`, with `!` exclusions |
| lerna | `packages` of `lerna.json` |
| rush | `projects[].projectFolder` of `rush.json` (accepts comments) |
| nx | the folders with a `project.json` |
| turbo | uses the package manager's workspaces |

- An import of another package of the repository by name (`@app/shared`, `@app/shared/x`)
  becomes an edge to its files, even without `node_modules`: through `exports`, `main` or
  `module`, or through the source (`src/index`) when they point to a build that does not exist.
  The importer must declare the package (`workspace:*` works), with two exceptions: a package
  that imports itself by name, and the files of the root package (integration tests, development
  scripts), because the root is not published and the package manager links the repository's
  packages into it.
- Each package's dependencies are checked in it: `unused-dependency` and `misplaced-dependency`
  name the package (`left-pad (packages/shared)`), and `sugomi dead fix` edits its `package.json`. What
  the root `package.json` declares applies to every package (hoisted dependencies and tools), and
  counts as used by any file or script in the repository, except those of a package that declares
  the same dependency: there, what installs it is that package's declaration, and the root's is
  left over. A root `@types/x` still applies to the `x` a package declares.
- Each package's scripts and [frameworks](frameworks.md) are read in its directory.
- The entries of a published package (without `"private": true`), each subpath of `exports`, are
  its interface: their exports are not reported. A subpath with a `*`
  (`"./utils/*": "./dist/utils/*.js"`) stands for each file it reaches in the source, except the
  tests; one over the whole package (`"./*": "./*"`) does not count. This also applies to the root
  package. The entry of a private package is checked against the real uses from the other packages.

## Options per package

Each package can have its own options in the `dead.workspaces` key of the root `sugomi.json`, by its
folder, with paths relative to it:

```json
{
  "dead": {
    "entries": { "production": [] },
    "workspaces": {
      "packages/api": {
        "entries": { "production": ["src/main.ts"], "test": ["test/**"] },
        "ignore": ["src/gen/**"],
        "dependencies": { "ignore": ["pg-native"] }
      }
    }
  }
}
```

The ignored dependencies of a package apply only in it: those in the root's `dependencies.ignore`
apply in all of them.

## One package at a time

In a monorepo with thousands of findings, you can work through them package by package:

```sh
sugomi dead --summary                      # how many findings of each kind, in each package
sugomi dead --workspace packages/api       # only the findings of packages/api
sugomi dead --workspace .                  # only those of the root package
```

`--summary` counts the findings by kind and by package (`.` is the root package) and ends with the
same total of errors and warnings as the full output. `--workspace <folder>` still analyzes the
whole repository, because an export is only dead if no package uses it, but shows only the
findings of that package, and only those count for the exit code. They combine with each other,
with `--include`/`--exclude`, with `--production` and with the baseline.

## Strict mode

In the repository, hoisting makes everything work: a package can use what the root declares, and
a package's `devDependencies` are installed while you develop it. Whoever installs the package
alone has none of that. `sugomi dead --strict` checks each package as it is once installed on
its own, like Knip's `--strict`:

- the production code of a package needs the package itself to declare what it imports: what the
  root declares no longer counts (`missing-dependency`);
- what a published package ships (what its `main`, `exports` and `bin` reach) needs its
  `dependencies` or peer dependencies: a `devDependency` is not installed with it. An import of
  types only is fine, since TypeScript erases it, unless a published declaration file (`.d.ts`)
  has it. Build scripts and other code the package does not ship can still use
  `devDependencies`;
- the root's dependencies serve only the root's own files, so one only the packages use is
  `unused-dependency` at the root;
- a required peer dependency (not marked optional in `peerDependenciesMeta`) that nothing uses is
  `unused-dependency`.

`--strict` implies `--production`. A package that bundles its dependencies into its build (and so
keeps them in `devDependencies`) shows them as `missing-dependency`: list them in that package's
`dependencies.ignore`, or leave `--strict` for the packages that do not bundle.
