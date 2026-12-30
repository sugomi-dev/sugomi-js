# JavaScript API

Every command can be called from a script of yours.

```js
const sugomi = require("sugomi");

const { findings } = await sugomi.check({ cwd: "path/to/project" });
const before = await sugomi.check({ file: "src/ui/a.ts", text: next });
const moved = await sugomi.impact("src/legacy/total.ts", "src/billing/total.ts");
const { folders } = await sugomi.orphans({ glob: "src/**/shared/**" });
```

Each function runs the binary with `--json` and resolves to what it printed, so the API answers
exactly what the CLI does. The functions are `check`, `impact`, `orphans`, `describe`,
`scaffold`, `decisions` and `dead`. For any other command, `json(args)` returns its JSON and
`run(args)` its exit code and output. Findings are no failure: a promise rejects only on a usage
error or an invalid project, and the `Error` carries the exit code in `code`. Types ship with the
package.
