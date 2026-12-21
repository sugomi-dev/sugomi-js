# `sugomi dead fix`

`sugomi dead fix` removes what `sugomi dead` reports, and runs again until there is nothing left to
remove (deleting an import can leave a file unused, which goes in the next round). At the end, it
prints what is still left, like `check`. `sugomi dead fix --dry-run` shows what it would do, without
changing anything.

`sugomi dead fix --format` runs the project's formatter on the files fix changed (those still there,
and the `package.json` files), so they keep the project's style: Biome if it is installed in
`node_modules`, else Prettier, run by Node.js from the script the package's `bin` names. With
neither installed, it stops before changing anything.

As in `check`, `--include` and `--exclude` pick the kinds of findings (comma-separated lists):
`sugomi dead fix --include unused-import,unused-dependency` only removes imports and dependencies. fix
also follows the `dead.rules` and `dead.ignore` of `sugomi.json`: a kind that is `off` or an ignored file is
left alone.

| Finding | What fix does |
|---|---|
| `unused-file` | Deletes the file. |
| `unused-export` | Removes the export and, when nothing else in the file uses it, the declaration behind it (function, class, constant, type), with the comment right above it. A declaration with a side effect (`const x = create()`) only loses the export: deleting it would change what the module does when it loads, so Biome points it out for you to decide. |
| `unused-type` | Same as `unused-export`: removes the export and, with no other use in the file, the `type` or `interface`. |
| `unused-enum-member` | Removes the member from the enum list. |
| `unused-class-member` | Deletes the method, with the comment right above it. |
| `unused-import` | Removes the binding from the `import` or the destructuring; with no binding left, removes the whole line. |
| `unused-ignore` | Deletes the comment. |
| `unused-dependency` | Removes the package from `package.json`, without reformatting the rest. |
| `misplaced-dependency` | Moves the package to `devDependencies`, in alphabetical order. |

fix does not touch what needs a decision:

- baseline findings;
- what only the tests use, without `--test-only` (deleting it would break the tests);
- `missing-dependency`, `circular-import`, `unresolved-require` and `unused-catalog-entry`;
- exports that cannot be removed without changing other code (`export const a = 1, b = 2` with
  only one of the names unused, an `export default` with a side effect).

## What only tests use: `--test-only`

A file or export that only tests use is dead code in production, but deleting it breaks the tests
that import it. `sugomi dead fix --test-only` deletes that code too, never edits or deletes a test, and
lists each test import left without a target, with its file and line, so whoever reviews decides
what to do with the test:

```
$ sugomi dead fix --test-only
fixed unused-file           src/shutdown.js (only tests use it)
fixed unused-export         src/math.js: mul (only tests use it)

tests to review, the imports they lost:
  test/math.test.js:1: mul from src/math.js
  test/shutdown.test.js:2: src/shutdown.js
```

With `--dry-run`, the list says which imports the tests would lose. Review each one: sometimes the
finding is a bug, like a graceful shutdown that was never wired into the application, and the
right fix is to wire it, not to delete it.

An import removed entirely no longer runs the module: if it was imported only for its side
effect, put it back as `import "./x"`. Review the diff before committing.
