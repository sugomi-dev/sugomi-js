# Exceptions and baseline

There are two ways to accept a finding: a comment, for a deliberate exception, and the baseline, for the debt of today.

## A deliberate exception: `sugomi-allow`

A comment above a line makes it a deliberate exception, with its reason where the next reader
finds it:

```ts
// sugomi-allow domain-is-pure: the vendor SDK ships no types, tracked in ARCH-412
import { Widget } from '@vendor/sdk';
```

Without a rule id it allows any rule on that line; with nothing after the colon it allows
nothing. Only a finding with a line can be allowed. An allowed finding does not fail the check,
but it is never hidden: every report lists it apart, with its reason (`"allowed"` in `--json`,
a `::notice` in `--github`).

## The debt of today: `sugomi baseline`

`sugomi baseline` is the other kind of exception: *this repository has this debt today*. It
writes `sugomi.baseline.json`, every finding of now by rule and file, which the checks and the
hooks then leave out, saying how many they accepted and how many no longer occur. Each entry
carries what its `finding` said; its `note` is yours, for why it is accepted, and sugomi says
how many entries still have none:

```json
{ "rule": "pure", "file": "domain/a.ts", "finding": "imports service/b.ts", "note": "until the rewrite" }
```

## Only let it shrink

A baseline is debt, and debt should only shrink. `sugomi baseline --ratchet <ref>` compares
`sugomi.baseline.json` with its version at a git ref. It fails (exit 1) when the baseline
accepts a rule and file that it did not accept there, and lists them. Otherwise it says how
many entries were paid off and how many are left. A baseline that the ref did not have yet
passes. In a pull request, run it against the branch the PR merges into:

```yaml
- uses: actions/checkout@v4
  with:
    fetch-depth: 0
- run: npx sugomi baseline --ratchet origin/${{ github.base_ref }}
```

::: info `sugomi dead` has its own
The findings of `sugomi dead` go into the file that `dead.baseline` names, written by `sugomi dead baseline`. See [CI and legacy code](./dead/ci#adopting-on-legacy-code).
:::
