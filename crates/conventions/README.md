# sugomi conventions

Checks the conventions of a JavaScript or TypeScript project that are not about imports. Imports
are the job of [`sugomi layers`](../layers/README.md). Conventions cover:
- which folders and files a directory may hold, and which it must hold;
- the spec each unit needs;
- the name each file exports;
- the call each file makes;
- the files that only forward another;
- the capabilities only some folders may use.

Declare the rules in the `conventions` section of `sugomi.json`:

```json
{
  "conventions": {
    "skipDirs": { "prefixes": ["_"] },
    "ignore": ["**/build/**"],
    "rules": [
      {
        "type": "structure",
        "id": "entity-shape",
        "roots": "src/domain/*",
        "allowedSubfolders": ["calcs", "types"],
        "warnSubfolders": ["services"]
      },
      { "type": "presence", "id": "package-declares-itself", "roots": "packages/*", "require": ["package.json"] },
      {
        "type": "spec-pair",
        "id": "calcs-need-specs",
        "roots": "src/domain/*",
        "subfolders": ["calcs"],
        "specMarkers": ["unit.spec"],
        "skipTypeOnly": true,
        "requireNonEmptySpec": true
      },
      {
        "type": "naming",
        "id": "repository-names",
        "roots": "src/repositories/*",
        "dirPattern": "^(?<entity>\\w+)$",
        "filePattern": "^(?<action>[a-z-]+)\\.ts$",
        "mustExport": {
          "kind": ["function", "arrow"],
          "name": "{{pascal(entity)}}{{pascal(action)}}Repository"
        }
      },
      {
        "type": "call-obligation",
        "id": "routes-expose-a-use-case",
        "roots": "src/http/**",
        "filePattern": "^(get|post)\\.ts$",
        "mustCall": { "symbol": "useCaseRoute", "importedFrom": "./use-case-route" }
      },
      { "type": "no-passthrough", "id": "no-facades", "roots": "src/**" },
      {
        "type": "chokepoint",
        "id": "env-read-once",
        "roots": "src/**",
        "callee": ["process.env"],
        "onlyIn": "src/config"
      }
    ]
  }
}
```

A rule's `roots` select **directories**:
- `src/*` is each folder of `src`;
- `src/**` is `src` and every folder under it.

The rule then inspects what is inside each of those directories.

| Type | Asks |
|---|---|
| `structure` | The folders a directory may hold: `allowedSubfolders` (where `[]` means none) or `subfolderPatterns`. `warnSubfolders` are a tolerated debt. Its files must match one of `filenamePatterns`. Folders that `skipDirs` names are left out. |
| `presence` | The files a directory must hold (`require`, and `requireAny` as regexes) and may not hold (`forbid`). |
| `spec-pair` | Each source file of `subfolders` has a `<name>.<marker>.<ext>` spec beside it or in `specDirs`. `skipTypeOnly` skips files that only export types; `requireNonEmptySpec` asks the spec to call `it` or `test`. |
| `naming` | Each file that `filePattern` matches exports the name `mustExport.name`, built from the groups of `filePattern` and `dirPattern`. The export must be of a `kind`, optionally with an `annotation`. Cases available: `pascal`, `camel`, `kebab`, `snake`, `constant`, `upper`, `lower`, `raw`. |
| `call-obligation` | Each file calls `mustCall.symbol`, imported from `mustCall.importedFrom`. `whenImporting` narrows the rule to files that import some files; `except` leaves files out. |
| `no-passthrough` | No file only forwards another module (`forms`: `reexport`, `alias`, `wrapper`). With `allowPartial: false`, each forward is reported. |
| `chokepoint` | Only the directories of `onlyIn` call or read `callee` (`process.env` covers `process.env.HOME`) or render the JSX elements of `renders`. |

Every rule takes an `id`, a `level` (`error`, `warn` or `off`), a `why`, and the `decision` it keeps.

```sh
sugomi conventions                    # file:line message (rule, decision), and each rule's why
sugomi conventions --json             # { "findings": [...] }
sugomi conventions --github           # GitHub Actions annotations
sugomi conventions --summary          # the count of findings by rule
sugomi conventions --level error      # only the errors (or warn)
sugomi conventions --paths 'src/**'   # only the findings in these files
sugomi conventions --since main       # only the findings in the files changed since a git ref
```

The filters change what is shown, never the exit code. The exit code is:
- 0 without errors;
- 1 with errors;
- 2 on an error of the command.
