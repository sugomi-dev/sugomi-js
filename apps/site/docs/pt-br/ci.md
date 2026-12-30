# No CI

```yaml
on: pull_request
jobs:
  sugomi:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0 # o --since precisa do histórico
      - run: npm ci
      - run: npx sugomi dead --github --since origin/${{ github.base_ref }}
      - run: npx sugomi check --github
```

O `--github` transforma cada achado numa anotação na linha dele no pull request. Mantenha só os comandos cujas seções você tem no `sugomi.json`.

## Só o que é novo

Um projeto que já tem achados não precisa corrigir todos antes de ligar a checagem:

- **`sugomi dead --since <ref>`** reporta só o que aquela ref não tinha.
- **[`sugomi baseline`](./baseline)** aceita os achados de `layers`, `conventions` e dos limites como estão hoje. O `--ratchet <ref>` falha quando a lista cresce.
- **[`sugomi dead baseline`](./dead/ci#adotando-num-codigo-legado)** faz o mesmo para código morto.

::: warning O `--since` não é igual em todos
No `sugomi dead`, o `--since` decide o que falha. No `sugomi check`, no `layers` e no `conventions`, ele só filtra o que aparece: o código de saída ainda conta todos os erros. Neles, use o baseline.
:::

## Só os testes que a branch afeta

```yaml
- run: |
    tests=$(npx sugomi affected --since origin/${{ github.base_ref }} --tests)
    [ -z "$tests" ] || npx jest $tests
```

## Actions

Estas dispensam o passo de instalação. Elas baixam a versão que você pedir, por padrão a `latest`.

| Action | O que ela roda |
|---|---|
| `sugomi-dev/prunr@v0` | [`sugomi dead`](./dead/ci#a-action) |
| `sugomi-dev/sugomi-js/envdrift@v0` | [`sugomi env`](./env#no-ci) |
| `sugomi-dev/sugomi-js/modmap@v0` | [`sugomi map`](./map#no-ci) |
| `sugomi-dev/sugomi-js/diff@v0` | [`sugomi diff`](./diff#a-action), como comentário no pull request |

## Códigos de saída

| Código | Significado |
|---|---|
| `0` | Nada falha. Só avisos também passa. |
| `1` | Há achados que falham. |
| `2` | O comando não conseguiu rodar. |

`affected`, `impact`, `orphans`, `metrics`, `hotspots` e `diff` relatam e saem com `0`: eles não julgam.
