# sugomi.json

One file at the root of the project, with a section for each command. Declare only the ones you use.

```json
{
  "$schema": "https://unpkg.com/sugomi/schema.json",
  "dead": {
    "entries": { "production": ["src/index.js"], "test": ["test/**"] }
  },
  "decisions": [
    { "id": "ADR-1", "title": "The domain has no I/O", "why": "it is tested without mocks" }
  ],
  "layers": {
    "order": ["src/controller", "src/service", "src/repository", "src/domain"],
    "forbid": [
      { "id": "domain-is-pure", "from": "src/domain", "packages": ["axios", "fs"], "decision": "ADR-1" }
    ]
  }
}
```

With `$schema`, your editor completes the keys and marks the wrong ones. `sugomi schema` prints the same schema.

## Sections

| Section | What it configures |
|---|---|
| `dead` | [`sugomi dead`](./dead/configuration) |
| `layers` | [Which imports are allowed](./layers) |
| `conventions` | [What each folder and file must have](./conventions) |
| `decisions` | [The reasons behind the rules](./decisions) |
| `metrics` | [Budgets of coupling](./metrics#budgets-coupling-that-may-not-grow) |
| `licenses` | [Licenses of the dependencies](./licenses) |
| `env` | [Variables `sugomi env` leaves out](./env#what-it-reports) |
| `governance` | [Whether every file needs a rule](./check#is-every-file-covered-governance) |
| `extends` | [Presets](#presets-extends) |

`affected`, `impact`, `orphans`, `map`, `metrics`, `hotspots` and `diff` run without a config. Those that know about rules use them when they are there.

## Presets: `extends`

A `sugomi.json` can build on presets, shared by the projects of a team:

```json
{
  "extends": ["@acme/sugomi-preset", "./sugomi.base.json"],
  "layers": { "forbid": [{ "id": "domain-is-pure", "level": "warn" }] }
}
```

An entry is a path from the folder of the file (`./base.json`), or a package of a
`node_modules` above it: its `sugomi.json`, or a JSON file of it (`@acme/presets/strict.json`).
A preset may extend others. The last preset goes over the first, and the file over them all:

- objects merge key by key;
- lists of rules or decisions merge by `id`, so a project can change one field of a preset's
  rule, such as its `level`, and add rules of its own;
- any other list (`order`, `ignore`) replaces the preset's.
