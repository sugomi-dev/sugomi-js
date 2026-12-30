# Decisions

A rule says what is forbidden. A decision says why, and what was considered before it. Whoever breaks the rule, a person or an agent, reads the reason next to the finding.

```json
{
  "decisions": [
    {
      "id": "ADR-14",
      "title": "The domain does not know about transport",
      "why": "it is published, and a consumer must not inherit our HTTP client",
      "alternatives": [
        { "option": "axios in the domain", "whyNot": "consumers inherit it", "refusedBy": "domain-is-pure" }
      ]
    }
  ],
  "layers": {
    "forbid": [
      { "id": "domain-is-pure", "from": "src/domain", "packages": ["axios"], "decision": "ADR-14" }
    ]
  }
}
```

A rule of [`layers`](./layers) or [`conventions`](./conventions) keeps a decision when it names it in `decision`.

The other fields are `link`, `status`, `supersedes`, `scope`, `notYet`, and `enforcement` with `whyNotEnforceable`, for a decision that no rule can keep.

## Reading them

```sh
sugomi decisions          # every decision, with the rules that keep it
sugomi decisions ADR-14   # one of them, in full
sugomi explain ADR-14     # also what its rules find now
```

## A page for each one

```sh
sugomi decisions --write           # in docs/decisions
sugomi decisions --write docs/adr  # in another folder
sugomi decisions --write --check   # in CI: fails when a page is out of date
```

What you write in a page between `<!-- sugomi:yours -->` and `<!-- sugomi:end -->` stays when the page is written again.
