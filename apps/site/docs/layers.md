# Layers

`sugomi layers` finds the imports that go against the layers of a JavaScript or TypeScript project. It reads the
same module graph as the other sugomi commands: `require()` and `import`, resolved as Node.js and
TypeScript do.

Declare the layers in the `layers` section of `sugomi.json`:

```json
{
  "decisions": [
    { "id": "ADR-3", "title": "The domain has no I/O", "why": "it is tested without mocks" }
  ],
  "layers": {
    "order": [
      ["cronJobs", "scripts"],
      ["controller", "queue/consumers"],
      ["service", "queue"],
      ["repository", "external-services"],
      "domain",
      ["utils", "config"]
    ],
    "forbid": [
      {
        "id": "controller-via-service",
        "from": "controller",
        "to": "repository",
        "why": "a controller goes through a service"
      },
      {
        "id": "domain-no-io",
        "from": "domain",
        "to": "utils/logger.js",
        "packages": ["axios", "fs"],
        "exceptFrom": ["domain/invoice/statusTransition.js"],
        "decision": "ADR-3"
      }
    ],
    "allow": [{ "id": "utils-stand-alone", "from": "utils", "only": [], "packages": ["dayjs"] }],
    "reaching": [{ "id": "cron-not-db", "from": "cronJobs", "to": "repository", "level": "warn" }],
    "cycles": [{ "id": "no-loops", "roots": "service" }],
    "ignore": ["**/__mocks__/**"]
  }
}
```

## The rules

- **`order`** lists the layers from the top down. A file imports the layers below its own, never
  one above. A list puts layers side by side, free to import each other.
  - A layer is a folder, a file or a glob.
  - A file belongs to the most specific layer that holds it: `queue/consumers` wins over `queue`.
  - A file in no layer is not checked against the order.
  - A layer that holds no file is an error, which catches a misspelled folder.
- **`forbid`** lists imports the project forbids. They can be imports of files (`to`) or of
  packages (`packages`, where `axios` holds `axios/lib/x` and `fs` is `node:fs`).
  - `exceptFrom` leaves out importers, and `exceptTo` leaves out imported files.
  - A forbid rule wins over the order, so an import is reported once.
  - `"dynamic": true` counts only the imports made with `import()`, and `"dynamic": false` only
    the others. Pages that load lazily, for example:
    `{ "from": "src", "to": "src/pages", "dynamic": false }`. An import of a file made both ways
    is not dynamic.
  - `"unresolvable": true` reports the imports of `from` that resolve to no file, package or
    builtin: `{ "from": "src", "unresolvable": true }`.
  - `"packages": ["node:*"]` names every builtin, so a layer can be kept free of Node.js.
- **`allow`** lists what alone the files of `from` may import: the files of `only` and of
  `from`. When `packages` is given, only those packages are allowed too.
- **`reaching`** lists files that `from` may not reach through other files. The finding shows the
  chain. A direct import is left to `forbid`.
- **`cycles`** lists folders where no file may sit on an import loop. Each file of a loop is
  reported with its shortest loop. `viaOnly` reports only the loops whose every file is one of
  its paths (the loops through a barrel: `["src/index.ts", "src/features"]`), and `viaNot` only
  the loops with no file of its paths (`["src/generated"]`).
- **`publicApi`** lists modules that files outside them may import only through their entry
  files, as Sheriff and eslint-plugin-boundaries do. The files of a module import each other
  freely.

  ```json
  { "id": "features-have-a-public-api", "modules": "src/features/<f>", "entry": ["index.ts"] }
  ```

  - `modules` are folders: `src/billing`, or one folder each with a capture
    (`src/features/<f>`) or a `*`. A `**` is an error, since it names no one folder.
  - `entry` lists paths or globs inside the module: `index.ts`, `public/**`.
  - The finding names the module and its entry files:
    `imports src/features/cart/x.ts, past the public API of src/features/cart (index.ts)`.
- **`tags`** and **`tagRules`** draw boundaries by tag, as Nx's `depConstraints` do. `tags`
  gives tags to the files of each path, and a file has the tags of every path that holds it. A
  rule of `tagRules` says what the files of one tag may import, by the tags of the imported
  file:

  ```json
  "tags": { "src/billing": ["scope:billing"], "src/ui": ["type:ui"], "src/util": ["type:util"] },
  "tagRules": [
    { "id": "ui-is-low", "tag": "type:ui", "onlyTags": ["type:ui", "type:util"] },
    { "id": "billing-not-admin", "tag": "scope:billing", "notTags": ["scope:admin"] }
  ]
  ```

  - With `onlyTags`, the imported file needs one of those tags. A file with no tag has none,
    as in Nx.
  - With `notTags`, the imported file may have none of those tags.
  - Files that one path of `tags` holds import each other freely, as the files of one Nx
    project do.
  - A tag that no path of `tags` gives is a config error, which catches a misspelling.
- **`owners`** draws the boundaries between teams from CODEOWNERS (in `.github`, the root or
  `docs`). A file may not import one that other owners own, but the files of `shared`:

  ```json
  "owners": { "level": "warn", "shared": ["src/shared"], "why": "a team asks before it depends on another" }
  ```

  - The owners of a file are those of the last line of CODEOWNERS that matches it, as GitHub
    reads it. A file nobody owns is free, and so is an import of one.
  - The finding names both teams:
    `imports src/admin/b.ts, owned by @org/admin, from a file owned by @org/billing`.
  - Its id is `owners` unless it names another, and without CODEOWNERS the config is an
    error.
- `forbid`, `allow` and `reaching` take `whenDeclaring` and `whenNotDeclaring`: the directives
  a file of `from` must open with (any of them) and may not. Two files of one folder can sit on
  opposite sides of a boundary that a directive draws, as React's `"use client"` does:

  ```json
  { "id": "a-client-component-never-reaches-the-database", "from": "app",
    "to": "src/db", "whenDeclaring": ["use client"] }
  ```
- **`ignore`** lists files that are neither checked nor counted as imported.
- **Captures.** A folder of `from` written `<name>` matches any one folder and names it. In
  `to`, `exceptTo` and `only`, the same `<name>` stands for the folder of the importing file. One
  rule then keeps sibling folders apart, a new one included:

  ```json
  { "id": "features-are-islands", "from": "src/features/<f>", "to": "src/features",
    "exceptTo": ["src/features/<f>", "src/features/shared"] }
  ```

  A capture is a whole folder or file, before any `**`. Every path of `from` captures the names
  that `to`, `exceptTo` and `only` use.

## What every rule takes

Every rule takes the same four fields:

| Field | Meaning | Default |
|---|---|---|
| `id` | the rule's name in the report | `forbid[0]` and so on |
| `level` | `error`, `warn` or `off` | `error` |
| `why` | the reason the report shows | none |
| `decision` | the decision of `decisions` the rule keeps | none |

Every import counts, including imports of types only: `import type` and the `import("./x")` of a
JSDoc type. A rule with `"includeTypeOnly": false` leaves type-only imports out.

## Usage

```sh
sugomi layers                    # file:line imports target (rule, decision), and each rule's why
sugomi layers --json             # { "findings": [{ "rule", "level", "file", "line", "message", "why", "decision" }] }
sugomi layers --github           # GitHub Actions annotations
sugomi layers --summary          # the count of findings by rule
sugomi layers --level error      # only the errors (or warn)
sugomi layers --paths 'src/**'   # only the findings in these files
sugomi layers --since main       # only the findings in the files changed since a git ref
```

The filters change what is shown, never the exit code. The exit code is:
- 0 without errors (warnings alone pass);
- 1 with errors;
- 2 when the command itself fails.
