# Coming from another tool

| From | To |
|---|---|
| Knip | [`sugomi dead`](./dead/migrating-from-knip): `sugomi dead init` translates the config |
| depcheck, unimported, ts-prune | [`sugomi dead`](./dead/): `sugomi dead init` starts from `package.json` |
| dependency-cruiser, madge | [`sugomi layers`](#dependency-cruiser-and-madge), rule by rule |
| archwarden | [`sugomi check`](#archwarden) and the rest: `sugomi init --from archwarden` |
| `@prunr/prunr`, `envdrift`, `modmap` | [`sugomi dead`, `env` and `map`](#prunr-envdrift-and-modmap) |

## dependency-cruiser and madge

There is no automatic translation. Each rule has a counterpart in [`layers`](./layers):

| dependency-cruiser | sugomi |
|---|---|
| a `forbidden` rule | a `forbid` rule |
| `from.path`, `to.path` | `from`, `to` |
| `pathNot` | `exceptFrom`, `exceptTo` |
| `comment` | `why` |
| `no-circular`, and `madge --circular` | a `cycles` rule |
| `--metrics` | [`sugomi metrics`](./metrics) |

Paths are folders and globs here, not regular expressions. Run `sugomi doctor --verify` at the end: it plants a violation of each rule, and tells which ones catch nothing.

## archwarden

`sugomi init --from archwarden` translates `arch.config.json` into the `decisions`, `layers` and
`conventions` sections of `sugomi.json`, and `.archwarden/baseline.json` into
`sugomi.baseline.json`:

| archwarden                                   | sugomi                                          |
| -------------------------------------------- | ----------------------------------------------- |
| `import-boundary` with `forbid_import_from(_packages)` | a `forbid` rule of `layers`           |
| `import-boundary` with `only_import_from`    | an `allow` rule of `layers`                     |
| `import-boundary` with `forbid_reaching`     | a `reaching` rule of `layers`                   |
| `import-cycle`                               | a `cycles` rule of `layers`                     |
| `structure`, `presence`, `spec-pair`, `naming`, `call-obligation`, `no-passthrough`, `chokepoint` | the same rule of `conventions` |
| `archwarden check`                           | `sugomi check`                                  |
| `archwarden config doctor --strict`, `config verify-rules` | `sugomi doctor --strict`, `sugomi doctor --verify` |
| `archwarden describe`, `scaffold`, `agent-guide` | `sugomi describe`, `scaffold`, `agent-guide` |
| `archwarden install-hooks --claude-code`     | `sugomi hooks install --claude-code`            |
| `archwarden baseline`                        | `sugomi baseline`                               |
| `archwarden decisions` (the pages of `.archwarden/decisions/`) | `sugomi decisions --write [<dir>]` (`--check` in CI) |
| `archwarden mcp` and `hook claude-code` in a container | `sugomi mcp --host <dir>`; the hook reads the `cwd` of its payload |

The rules of each module are flattened and the keys become camelCase; it checks that the result
loads before it writes anything.

`sugomi decisions --write` keeps what people wrote between the markers of a page, archwarden's
included. To move the pages, `git mv .archwarden/decisions docs/decisions` and write them once.

## prunr, envdrift and modmap

These were packages of their own, and are now commands of `sugomi`. The options are the same. Three names changed:

| Before                                        | Now                                              |
| --------------------------------------------- | ------------------------------------------------ |
| `prunr.json`                                  | the `dead` section of `sugomi.json`              |
| `// prunr-ignore-next-line`, `prunr-ignore-file` | `// sugomi-ignore-next-line`, `sugomi-ignore-file` |
| `<!-- modmap:start -->`, `<!-- modmap:end -->` | `<!-- sugomi:map:start -->`, `<!-- sugomi:map:end -->` |
