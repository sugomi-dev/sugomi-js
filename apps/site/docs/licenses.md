# Licenses

`sugomi licenses` reads the license of each dependency of `package.json`, and of the
`package.json` of each workspace, from its own `package.json` in `node_modules`, in the package
or in a folder above it, as Node finds it. A dependency that several packages find alike is
checked once. It reports the licenses the `licenses` section forbids or does not allow:

```json
"licenses": {
  "forbid": ["GPL-*", "AGPL-*"],
  "allow": ["MIT", "ISC", "Apache-2.0", "BSD-*"],
  "ignore": ["@acme/*"],
  "includeDev": false
}
```

- `forbid` and `allow` take SPDX ids or globs of them, and case is ignored.
- When `allow` is given, a dependency that declares no license breaks it.
- `ignore` leaves dependencies out, by name or glob, and `includeDev` checks the
  `devDependencies` too.
- A license is an SPDX expression:
  - `MIT OR GPL-3.0-only` passes when one of the two does;
  - `MIT AND GPL-3.0-only` passes only when both do;
  - `GPL-2.0 WITH Classpath-exception-2.0` is judged as `GPL-2.0`.
- An expression that does not parse is taken as one license, as written.
- A dependency that is not installed is a warning.

The findings are of `licenses-forbid`, `licenses-allow` and `licenses-not-installed`, on the
package's folder (`node_modules/<name>`, or `packages/a/node_modules/<name>` for a workspace's
own). They take the flags of every report (`--json`,
`--github`, `--summary`, `--level`) and the baseline. `sugomi licenses --list [--json]` prints
every dependency with its license and checks nothing.

Like `sugomi env`, it is a command of its own and not part of `sugomi check`: `check` judges
source files, one at a time when an agent writes one, and a license belongs to the dependencies
of the project. Run both in CI.
