# What a branch changed

```sh
sugomi diff --since main               # the imports, loops, findings and instability it changed
sugomi diff --since main --depth 2     # between folders two levels down
sugomi diff --since main --markdown    # for a comment on the pull request
```

Nobody reads a whole module graph, but a reviewer reads "this pull request makes `domain`
import `service`". `sugomi diff` writes the project as it was at the git ref to a temporary
folder. It reads both graphs the same way and reports:

- the imports between files that the branch added and removed, or between folders with
  `--depth`;
- the import loops that are new;
- the findings of the rules that are new: both sides are checked with `sugomi.json` as it is
  now;
- the modules, there before and after, whose instability (see `sugomi metrics`) went up.

`--json` gives `{"since", "imports": {"added", "removed"}, "loops", "findings", "unstable"}`.
The command reports and exits 0, or 2 on an error.

## The Action

`sugomi-dev/sugomi-js/diff@v0` posts it as one comment on each pull
request, and edits that comment on each push:

```yaml
on: pull_request
permissions:
  contents: read
  pull-requests: write
jobs:
  diff:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0
      - uses: sugomi-dev/sugomi-js/diff@v0
        with:
          comment: true
```

| Input | Default | What |
|---|---|---|
| `since` | `origin/<base>` | the git ref to compare with; the branch the pull request merges into |
| `depth` | a file | a module per folder, this many levels down, as `sugomi map --depth` |
| `comment` | `false` | post the report as a comment (needs `pull-requests: write`) |
| `pull-request` | the one of the event | the number of the pull request to comment on |
| `github-token` | `github.token` | the token that posts the comment |
| `working-directory` | `.` | the root of the project |
| `version` | `latest` | the version of sugomi to run |

The comment starts with `<!-- sugomi diff -->`: the Action finds it by that marker and edits it.
While nothing changed in the module graph it posts no comment, and edits the one it posted
before. The output `exit-code` is `0` when it reported and `2` on an error, such as a ref that
the checkout did not fetch.

A pull request from a fork gets a token that cannot write: the comment fails there, and the job
summary still has the report.
