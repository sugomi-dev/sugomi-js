# CI and legacy code

## On the pull request

In GitHub Actions, `--github` turns each finding into an annotation on the PR diff, on the line
of the export, the import, the `require` or the dependency in `package.json`. `--since <ref>`
shows only the findings that commit `<ref>` did not have: prunr also analyzes that commit, in a
temporary git worktree, and compares. An export left unused because the PR deleted its only
consumer shows up even in a file the PR did not touch.

```yaml
- uses: actions/checkout@v4
  with:
    fetch-depth: 0 # --since needs the base commit
- run: npm ci
- run: npx sugomi dead --github --since origin/${{ github.base_ref }}
```

Run it from the repository root: annotation paths are relative to the project root.

### The Action

The prunr Action downloads the requested version from npm and runs the check, with no install
step:

```yaml
- uses: actions/checkout@v4
  with:
    fetch-depth: 0
- uses: sugomi-dev/prunr@v0
  with:
    since: origin/${{ github.base_ref }}
```

| Input | Default | What for |
|---|---|---|
| `version` | `latest` | The version of `sugomi`. |
| `working-directory` | `.` | The project folder, the one with `sugomi.json`. |
| `format` | `github` | `github` (annotations on the diff), `sarif` (the repository's code scanning; the job needs `security-events: write`) or `markdown` (a table in the job summary). |
| `since` | | Only what that ref did not have. |
| `production` | `false` | Only what ships to production. |
| `strict` | `false` | Each package held to what it has once installed alone ([strict mode](monorepos.md#strict-mode)). |

The step fails when there are findings, and the `exit-code` output gives the check's exit code.

## Other formats

| Flag | What for |
|---|---|
| `--json` | Machines: `{ "findings": [...], "stale": [...] }`. |
| `--github` | GitHub Actions annotations on the PR diff. |
| `--sarif` | SARIF 2.1.0, for GitHub code scanning (`github/codeql-action/upload-sarif`) and other analysis tools. One rule per finding type. |
| `--codeclimate` | The GitLab Code Quality report (`artifacts: reports: codequality`), with a stable fingerprint per finding. |
| `--markdown` | A table to comment on the PR. |

All of them combine with `--since` and with the baseline, and exit with the same exit code as the
check. Stale baseline entries show up as `stale-baseline`.

```yaml
# GitLab
prunr:
  script: npx sugomi dead --codeclimate > gl-code-quality-report.json
  artifacts:
    reports:
      codequality: gl-code-quality-report.json
```

## Only what ships to production

`sugomi dead --production` answers whether what goes to the deploy is clean, without the noise of
development code:

- unused files and exports (including those only the tests use) and misplaced dependencies stay;
- unused imports, undeclared dependencies, unresolved `require`, files that do not parse and
  unused ignore comments only show up in the files production reaches; cycles, only when every
  file in the cycle is production code;
- `unused-dependency` only applies to `dependencies`: `devDependencies` are not checked;
- undeclared binaries and unused entries of a pnpm catalog are left out: they are tooling.

It combines with the formats, with `--since` and with the baseline (baseline entries the mode
leaves out do not become `stale-baseline`).

## Adopting on legacy code

With `"baseline": ".prunr-baseline.json"` in `sugomi.json`, `sugomi dead baseline` records the current
findings in that file (commit it). From then on:

- the findings listed in the baseline do not fail the check;
- a **new** finding fails;
- a baseline entry that is no longer found shows up as `stale-baseline` and also fails, until
  you run `sugomi dead baseline` again. That way the list only shrinks.

Each entry is identified by type, file and symbol (or package, or cycle), with no line number:
moving code does not invalidate the baseline. In the JSON, stale entries come in `"stale"`.

The baseline records only what the check would report as an error: it follows the `rules` (a kind
that is `off` or `warn` is left out) and the `dead.ignore` of `sugomi.json`.

When you upgrade prunr, a new or reclassified kind of finding calls for running `sugomi dead baseline`
again. From 0.7.0 on, an unused exported `type` or `interface` is reported as `unused-type`, no
longer as `unused-export`: the old entries become `stale-baseline` and the same findings show up as
new until the baseline is written again.

### One kind of finding at a time

Another way is to turn the kinds on gradually. In the `dead.rules` of `sugomi.json`, `"warn"` shows a
kind without failing the check, and `"off"` hides it until its turn comes:

```json
{
  "dead": {
    "rules": { "unused-export": "warn", "unused-class-member": "off" }
  }
}
```

For a job that watches only some kinds, `sugomi dead --include unused-file,unused-dependency` (or
`--exclude circular-import`) applies to that run. Baseline entries go through the same filter:
those of a kind left out do not become `stale-baseline`.
