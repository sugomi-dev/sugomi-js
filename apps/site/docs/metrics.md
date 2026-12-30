# Coupling and hotspots

## How coupled is each module? `sugomi metrics`

```sh
sugomi metrics                         # a row per file
sugomi metrics src --depth 1           # a row per folder under src
sugomi metrics --sort ca --json
```

It reports the same numbers as dependency-cruiser's `--metrics`, for each module:

- **Ca**, afferent coupling: the files outside the module that import one of its files;
- **Ce**, efferent coupling: the files outside the module that its files import;
- **I**, instability: Ce / (Ca + Ce), and 0 when both are 0.

A module with I near 0 is depended on and depends on little, so it is hard to change. A module
with I near 1 is the opposite: it depends on others and nothing depends on it.

A module is a file. With `--depth <n>`, it is a folder `<n>` levels below `<folder>`, as in
`sugomi map --depth`. Every import between files of the project counts, type-only ones included;
packages are not modules. Rows are sorted by I (or by `--sort ca|ce|i`), largest first, then by
name. `--json` gives `{"modules": [{"module", "ca", "ce", "instability"}]}`.

### Budgets: coupling that may not grow

The `metrics` section sets the most coupling a module may have. A module over its budget is a
finding of `sugomi check`, so the CI stops it, the baseline can accept it, and
`sugomi doctor --verify` plants imports that push a module over it:

```json
"metrics": {
  "budgets": [
    { "id": "the-domain-is-stable", "modules": "src/domain", "maxInstability": 0.3,
      "why": "everything depends on the domain" },
    { "id": "features-stay-small", "modules": "src/features", "depth": 1, "maxCe": 8, "level": "warn" }
  ]
}
```

- `modules` is a folder. Without `depth`, the whole folder is one module. With `depth`, each
  folder that many levels below it is a module.
- `maxCa`, `maxCe` and `maxInstability` are the maximums. A budget gives at least one of them,
  and each one a module passes is a finding: `src/domain has instability 0.42, over its budget of
  0.3`.
- `id`, `level`, `why` and `decision` work as in the rules of `layers`.

An agent's pre-write hook judges the budgets too, from the file it writes and the graph of the
project: a write that pushes its module over a budget (Ce, instability), or a module it imports
(Ca), is refused, or said when the budget's level is `warn`. A module over its budget before the
write is judged only when the write makes it worse, so a module accepted as it is does not block
every edit inside it. `sugomi check --file` without `--stdin` judges the coupling the file's
imports add to the project.

## Where is a change risky? `sugomi hotspots`

```sh
sugomi hotspots                        # the ten files of the last six months
sugomi hotspots src --since 2026-01-01 --top 20
sugomi hotspots --json
```

It ranks the source files the way CodeScene does:

- **commits**: the commits since `--since` (a date git reads, `6 months ago` by default) that
  touch the file;
- **complexity**: 1 and a branch for each `if`, loop, `case`, `catch`, ternary and `&&`, `||`
  or `??`;
- **score**: their product.

A file that changes often is where the next change will be, and a complex one is where it is hard
to make: read the first ones with care, and split them before they grow. Files that are gone, do
not parse or are no sources are left out. `--json` gives
`{"hotspots": [{"file", "commits", "complexity", "score"}]}`. It needs git, and the hooks'
`SessionStart` tells the agent the top five when git can tell.
