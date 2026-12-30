# In CI

```yaml
on: pull_request
jobs:
  sugomi:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0 # --since needs the history
      - run: npm ci
      - run: npx sugomi dead --github --since origin/${{ github.base_ref }}
      - run: npx sugomi check --github
```

`--github` turns each finding into an annotation on its line of the pull request. Keep only the commands whose sections you have in `sugomi.json`.

## Only what is new

A project that already has findings doesn't need to fix them all before turning the check on:

- **`sugomi dead --since <ref>`** reports only what that ref did not have.
- **[`sugomi baseline`](./baseline)** accepts the findings of `layers`, `conventions` and the budgets as they are today. `--ratchet <ref>` fails when the list grows.
- **[`sugomi dead baseline`](./dead/ci#adopting-on-legacy-code)** does the same for dead code.

::: warning `--since` is not the same everywhere
In `sugomi dead`, `--since` decides what fails. In `sugomi check`, `layers` and `conventions`, it only filters what is shown: the exit code still counts every error. There, use the baseline.
:::

## Only the tests the branch affects

```yaml
- run: |
    tests=$(npx sugomi affected --since origin/${{ github.base_ref }} --tests)
    [ -z "$tests" ] || npx jest $tests
```

## Actions

These need no install step. They download the version you ask for, `latest` by default.

| Action | What it runs |
|---|---|
| `sugomi-dev/prunr@v0` | [`sugomi dead`](./dead/ci#the-action) |
| `sugomi-dev/sugomi-js/envdrift@v0` | [`sugomi env`](./env#in-ci) |
| `sugomi-dev/sugomi-js/modmap@v0` | [`sugomi map`](./map#in-ci) |
| `sugomi-dev/sugomi-js/diff@v0` | [`sugomi diff`](./diff#the-action), as a comment on the pull request |

## Exit codes

| Code | Meaning |
|---|---|
| `0` | Nothing fails. Warnings alone pass. |
| `1` | There are findings that fail. |
| `2` | The command could not run. |

`affected`, `impact`, `orphans`, `metrics`, `hotspots` and `diff` report and exit with `0`: they don't judge.
