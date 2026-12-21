# sugomi layers

Finds the imports that go against the layers of a JavaScript or TypeScript project. It reads the
same module graph as the other sugomi commands: `require()` and `import`, resolved as Node.js and
TypeScript do.

Declare the layers in the `layers` section of `sugomi.json`:

```json
{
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
      { "from": "controller", "to": "repository", "reason": "a controller goes through a service" },
      {
        "from": "domain",
        "to": "utils/logger.js",
        "except": ["domain/invoice/statusTransition.js"],
        "reason": "the domain does not log"
      }
    ],
    "ignore": ["**/__mocks__/**"]
  }
}
```

- **`order`** lists the layers from the top down. A file imports the layers below its own, never
  one above. A list puts layers side by side, free to import each other.
  - A layer is a folder, a file or a glob.
  - A file belongs to the most specific layer that holds it: `queue/consumers` wins over `queue`.
  - A file in no layer is not checked.
  - A layer that holds no file is an error, which catches a misspelled folder.
- **`forbid`** lists imports the order allows but the project forbids. Each one has its
  `reason`, which the report shows. `except` lists the files a rule leaves out.
- **`ignore`** lists files that are neither checked nor counted as imported.

Every import counts, including imports of types only: `import type` and the `import("./x")` of a
JSDoc type.

```sh
sugomi layers           # file:line imports target: reason
sugomi layers --json    # { "forbidden": [{ "file", "line", "imports", "reason" }] }
sugomi layers --github  # GitHub Actions annotations
```

The exit code is 0 without forbidden imports, 1 with them and 2 on an error.
