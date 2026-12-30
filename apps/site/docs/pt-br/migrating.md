# Vindo de outra ferramenta

| De | Para |
|---|---|
| Knip | [`sugomi dead`](./dead/migrating-from-knip): o `sugomi dead init` traduz a config |
| depcheck, unimported, ts-prune | [`sugomi dead`](./dead/): o `sugomi dead init` parte do `package.json` |
| dependency-cruiser, madge | [`sugomi layers`](#dependency-cruiser-e-madge), regra por regra |
| archwarden | [`sugomi check`](#archwarden) e o resto: `sugomi init --from archwarden` |
| `@prunr/prunr`, `envdrift`, `modmap` | [`sugomi dead`, `env` e `map`](#prunr-envdrift-e-modmap) |

## dependency-cruiser e madge

Não há tradução automática. Cada regra tem uma correspondente em [`layers`](./layers):

| dependency-cruiser | sugomi |
|---|---|
| uma regra `forbidden` | uma regra `forbid` |
| `from.path`, `to.path` | `from`, `to` |
| `pathNot` | `exceptFrom`, `exceptTo` |
| `comment` | `why` |
| `no-circular`, e o `madge --circular` | uma regra `cycles` |
| `--metrics` | [`sugomi metrics`](./metrics) |

Aqui os caminhos são pastas e globs, não expressões regulares. Rode o `sugomi doctor --verify` no fim: ele planta uma violação de cada regra, e diz quais não pegam nada.

## archwarden

O `sugomi init --from archwarden` traduz o `arch.config.json` para as seções `decisions`, `layers` e `conventions` do `sugomi.json`, e o `.archwarden/baseline.json` para o `sugomi.baseline.json`:

| archwarden | sugomi |
|---|---|
| `import-boundary` com `forbid_import_from(_packages)` | uma regra `forbid` de `layers` |
| `import-boundary` com `only_import_from` | uma regra `allow` de `layers` |
| `import-boundary` com `forbid_reaching` | uma regra `reaching` de `layers` |
| `import-cycle` | uma regra `cycles` de `layers` |
| `structure`, `presence`, `spec-pair`, `naming`, `call-obligation`, `no-passthrough`, `chokepoint` | a mesma regra em `conventions` |
| `archwarden check` | `sugomi check` |
| `archwarden config doctor --strict`, `config verify-rules` | `sugomi doctor --strict`, `sugomi doctor --verify` |
| `archwarden describe`, `scaffold`, `agent-guide` | `sugomi describe`, `scaffold`, `agent-guide` |
| `archwarden install-hooks --claude-code` | `sugomi hooks install --claude-code` |
| `archwarden baseline` | `sugomi baseline` |
| `archwarden decisions` (as páginas de `.archwarden/decisions/`) | `sugomi decisions --write [<dir>]` (`--check` no CI) |
| `archwarden mcp` e `hook claude-code` num container | `sugomi mcp --host <dir>`; o hook lê o `cwd` do que recebe |

As regras de cada módulo são postas numa lista só, e as chaves viram camelCase; ele confere se o resultado carrega antes de escrever qualquer coisa.

O `sugomi decisions --write` mantém o que as pessoas escreveram entre os marcadores de uma página, inclusive os do archwarden. Para mover as páginas, rode `git mv .archwarden/decisions docs/decisions` e escreva-as uma vez.

## prunr, envdrift e modmap

Eram pacotes próprios, e agora são comandos do `sugomi`. As opções são as mesmas. Três nomes mudaram:

| Antes | Agora |
|---|---|
| `prunr.json` | a seção `dead` do `sugomi.json` |
| `// prunr-ignore-next-line`, `prunr-ignore-file` | `// sugomi-ignore-next-line`, `sugomi-ignore-file` |
| `<!-- modmap:start -->`, `<!-- modmap:end -->` | `<!-- sugomi:map:start -->`, `<!-- sugomi:map:end -->` |
