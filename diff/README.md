# sugomi diff

The GitHub Action of [`sugomi diff`](../crates/sugomi/README.md#what-a-branch-changed-sugomi-diff):
`uses: sugomi-dev/sugomi-js/diff@v0`. It reports what a pull request changed in the module
graph, in the job summary and, with `comment: true`, as one comment on the pull request that each
push edits instead of adding another.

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
| `fail-on` | never | fail the job when the pull request gained any of these: `imports`, `loops`, `findings`, `unstable` (comma-separated) |
| `pull-request` | the one of the event | the number of the pull request to comment on |
| `github-token` | `github.token` | the token that posts the comment |
| `working-directory` | `.` | the root of the project |
| `version` | `latest` | the version of sugomi to run |

The comment starts with `<!-- sugomi diff -->`: the Action finds it by that marker and edits it.
While nothing changed in the module graph it posts no comment, and edits the one it posted
before. The output `exit-code` is `0` when it reported, `1` when `fail-on` blocks the pull
request, and `2` on an error, such as a ref that the checkout did not fetch.

## Blocking a pull request

With `fail-on`, the Action fails the job when the pull request gained something it names:

```yaml
      - uses: sugomi-dev/sugomi-js/diff@v0
        with:
          comment: true
          fail-on: loops,findings
```

It writes the job summary and posts or edits the comment first, and the report ends with what
blocks it; then the job fails. A failed job does not stop a merge by itself: make its check
required in the branch protection (or ruleset) of the base branch, and a pull request that gains
a new import loop or finding cannot merge until a push takes it away, which turns the check green
and edits the comment.

A pull request from a fork gets a token that cannot write: the comment fails there, and the job
summary still has the report.
