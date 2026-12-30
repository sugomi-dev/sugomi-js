# Checking the rules

`sugomi check` runs every rule of `sugomi.json` at once: [layers](./layers), [conventions](./conventions) and the [budgets of coupling](./metrics#budgets-coupling-that-may-not-grow).

```sh
sugomi check                          # the whole project
sugomi check --file src/domain/a.ts   # one file
sugomi check --github                 # annotations on the pull request
```

With `--file` and `--stdin`, it judges the text it receives as if the file had it, before anything is written. `--json`, `--summary`, `--level`, `--paths` and `--since` work as in `sugomi layers`, and never change the exit code.

## Does the config mean what you think? `sugomi doctor`

A rule with a misspelled folder finds nothing, and looks the same as a rule nobody breaks. `sugomi doctor` tells them apart:

- rules whose scope matches nothing;
- exceptions that except nothing;
- decisions no rule keeps;
- rules without a `why`, once some have one.

`--verify` goes further: it plants a violation of each rule, in memory, and says whether the rule fires on it. Run it after you write or translate a rule. `--strict` fails on warnings too.

## What is this rule for? `sugomi explain`

`sugomi explain <id>` says what a rule is for, what it governs and what it finds now. With the id of a decision, it says what was chosen, what was rejected, and what each rule that keeps it finds.

## As you write: `--watch`

```sh
sugomi check --watch               # every finding once, then what each change finds or fixes
sugomi check --watch --level error # only the errors
```

It prints the report once, then looks at the files of the project every 300 ms: those sugomi
reads, without `node_modules` and what the ignore files leave out, `sugomi.json` included. After
each change it checks again and prints only what changed:

```text
new: src/domain/order.ts:3 imports src/service/mail.ts (domain-is-pure)
  why: the domain does no I/O
fixed: warning: src/util/date.ts:1 imports moment (no-moment)
errors: 1, warnings: 0
```

`no change` says that a check found the same. A finding that moves to another line is fixed at
its old line and new at the next one. A `sugomi.json` that no longer parses is told, and the
watch goes on; once `sugomi.json` is gone, it stops. `--level`, `--paths` and `--since` narrow what it shows, as in a report.
`--watch` works for the whole project, not with `--file`, `--html`, `--as-of` or another
format. Stop it with Ctrl-C.

## A page for a person: `--html`

```sh
sugomi check --html report.html
```

Besides its usual output, `check` writes one self-contained page with no script. It lists each
rule (its kind, level, scope, why and decision, and how many findings it has), then the findings
grouped by rule, the ones allowed on purpose, and what the baseline accepts. It shows what
`check` decided and cannot change it. It is no contract: tools read `--json`.

## Is every file covered? Governance

```json
{ "governance": "closed" }
{ "governance": { "mode": "closed", "level": "warn" } }
```

With governance closed, `sugomi check` reports each source that no rule governs under the rule
`governance`. A rule governs a file when the file is in `from` of a layers rule, a layer of
`order` or the `roots` of `cycles`, or in a folder the `roots` of a conventions rule hold. An
`ignore` then means *deliberately outside the architecture*. The long form gives the findings
a level, so a project can watch the number fall in CI before it gates on it; `sugomi baseline`
is the other way in. A preset cannot set it, and no rule may take the id `governance`.
