# Conventions

`sugomi conventions` checks the conventions of a JavaScript or TypeScript project that are not about imports. Imports
are the job of [`sugomi layers`](./layers). Conventions cover:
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

## Where a rule applies

A rule's `roots` select **directories**:
- `src/*` is each folder of `src`;
- `src/**` is `src` and every folder under it.

The rule then inspects what is inside each of those directories.

## The types

| Type | Asks |
|---|---|
| `structure` | The folders a directory may hold: `allowedSubfolders` (where `[]` means none) or `subfolderPatterns`. `warnSubfolders` are a tolerated debt. Its files must match one of `filenamePatterns`. Folders that `skipDirs` names are left out. |
| `presence` | The files a directory must hold (`require`, and `requireAny` as regexes) and may not hold (`forbid`). |
| `spec-pair` | Each source file of `subfolders` has a `<name>.<marker>.<ext>` spec beside it or in `specDirs`. `skipTypeOnly` skips files that only export types; `requireNonEmptySpec` asks the spec to call `it` or `test`. |
| `naming` | Each file that `filePattern` matches exports the name `mustExport.name`, built from the groups of `filePattern` and `dirPattern`. The export must be of a `kind`, optionally with an `annotation`. Cases available: `pascal`, `camel`, `kebab`, `snake`, `constant`, `upper`, `lower`, `raw`. |
| `call-obligation` | Each file calls `mustCall.symbol`, imported from `mustCall.importedFrom`. `whenImporting` narrows the rule to files that import some files; `except` leaves files out. |
| `no-passthrough` | No file only forwards another module (`forms`: `reexport`, `alias`, `wrapper`). With `allowPartial: false`, each forward is reported. |
| `chokepoint` | Only the directories of `onlyIn` call or read `callee` (`process.env` covers `process.env.HOME`) or render the JSX elements of `renders`. |
| `pair` | Each file that `filePattern` matches has the companion `mustExist`, a path from its folder (`notes.md`, `../lesson.md`). The files of `ignoreFiles` (globs) need none. |
| `mirror` | Each file that `filePattern` matches has a counterpart at `mustExist`, a path from the project root built from the groups of `filePattern`, `{{raw(dirname)}}` (the file's folder) and `{{raw(subpath)}}` (the folders from the rule's root down to the file): `test/{{raw(subpath)}}/{{raw(name)}}.test.ts`. The files of `ignoreFiles` (globs: `**/types.ts`) need none. |
| `frontmatter` | Each document that `filePattern` matches has a `---` YAML frontmatter with the keys of `require`, each key of `oneOf` with a value from its list, and each key of `equals` with the value of its template (`{{raw(dirname)}}`). Values are compared as text. |
| `metadata` | Each source file's header (the comments above its first statement) declares `// sugomi-<key>: value` claims: `require`, `oneOf` and `equals` as in `frontmatter`. The keys of `deadline` hold a day, `YYYY-MM-DD`, that must not have passed (today in UTC, or `--as-of`). A claim below the first statement is reported, as is a key declared twice. |
| `export-shape` | What each file exposes: no default (`forbidDefault`), at most `maxExports` runtime exports (types and interfaces do not count), and every exported function declaring a return type that matches one of `mustReturn`. |
| `frozen` | No file may be added: each file is a finding, so run `sugomi baseline` to accept the files of today. |
| `call-matches-export` | Each `callee("name")` call in the roots (argument `argument`, from 0) names an export of a file of `declaredIn`; with `reportUncalled`, each export no call names is reported too. An argument that is not a literal is skipped. |

## What every rule takes

Every rule takes an `id`, a `level` (`error`, `warn` or `off`), a `why`, and the `decision` it keeps.

Every rule also takes `whenImporting` (globs of files) and `whenImportingPackages` (package
names). With them, the rule sees only the files that import one of them, and a rule about
directories (`structure`, `presence`) sees only the directories holding such a file. An import
that does not resolve imports nothing, so a file whose import of the folder is unresolved falls
out of the rule.

## Usage

```sh
sugomi conventions                    # file:line message (rule, decision), and each rule's why
sugomi conventions --json             # { "findings": [...] }
sugomi conventions --github           # GitHub Actions annotations
sugomi conventions --summary          # the count of findings by rule
sugomi conventions --level error      # only the errors (or warn)
sugomi conventions --paths 'src/**'   # only the findings in these files
sugomi conventions --since main       # only the findings in the files changed since a git ref
sugomi conventions --as-of 2027-01-15 # count the deadlines of metadata from this day
```

The filters change what is shown, never the exit code. The exit code is:
- 0 without errors;
- 1 with errors;
- 2 on an error of the command.
