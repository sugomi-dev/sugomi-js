# sugomi dead

O `sugomi dead` parte das entradas do seu projeto, segue cada import e reporta o que sobra: arquivos, exports, tipos e dependências que nada usa. No mesmo grafo, ele aponta dependências não declaradas e imports circulares.

::: info Ele também se chama prunr
prunr era o nome desta ferramenta quando ela era um pacote próprio. Algumas mensagens, a extensão do VS Code e partes destas páginas ainda o usam.
:::

## Começar

```sh
npx sugomi dead init   # escreve o sugomi.json, a partir do package.json ou da config do Knip
npx sugomi dead
```

O `sugomi.json` diz onde o programa começa:

```json
{
  "$schema": "https://unpkg.com/sugomi/schema.json",
  "dead": {
    "entries": {
      "production": ["src/index.js", "bin/cli.js"],
      "test": ["test/**"]
    }
  }
}
```

Os arquivos que os seus `scripts` rodam já são entradas, e também os que o seu [framework ou test runner](./frameworks) acha sozinho. Liste só o resto.

O que só os testes usam conta como morto em produção, e vem marcado com `(only tests use it)`.

## Achados demais?

Normalmente falta uma entrada. Olhe primeiro os `unused-file`: um arquivo que você sabe que está vivo mostra o que não está sendo seguido. Depois:

- O `sugomi dead why <arquivo>` mostra [quem o importa](./checks#por-que-algo-esta-vivo-sugomi-dead-why).
- Ponha em `entries.production` o que começa sozinho, como um worker ou uma migration.
- Deixe de fora código gerado com [`ignore`](./configuration#opcoes), e um export só com [um comentário](./ignore).
- Registre o que sobrar num [baseline](./ci#adotando-num-codigo-legado), para que só achados novos falhem.

## Comandos

| | |
|---|---|
| `sugomi dead` | Lista os achados |
| `sugomi dead fix` | [Remove o que foi achado](./fix). O `--dry-run` mostra as mudanças antes |
| `sugomi dead why <alvo>` | Explica por que um arquivo, um `arquivo:export` ou um pacote está vivo |
| `sugomi dead init` | Escreve um primeiro `sugomi.json` |
| `sugomi dead baseline` | Aceita os achados de hoje |
| `sugomi dead lsp` | Os achados [no seu editor](./editors) |

Estas opções vão com o `sugomi dead`:

| | |
|---|---|
| `--since <ref>` | Só o que aquela ref do git não tinha |
| `--production` | [Só o que vai para produção](./ci#so-o-que-vai-para-producao) |
| `--strict` | [Cada pacote de um monorepo limitado às próprias dependências](./monorepos#modo-estrito) |
| `--workspace <pasta>` | Só os achados de um pacote do monorepo |
| `--include`, `--exclude <tipos>` | Que tipos de achado reportar |
| `--summary` | Contagem por tipo e por pacote |
| `--watch` | Checa de novo a cada mudança |
| `--json`, `--github`, `--sarif`, `--codeclimate`, `--markdown` | [Outros formatos](./ci#outros-formatos) |
