# O que uma branch mudou

```sh
sugomi diff --since main               # os imports, ciclos, achados e instabilidade que mudaram
sugomi diff --since main --depth 2     # entre pastas dois níveis abaixo
sugomi diff --since main --markdown    # para um comentário no pull request
```

Ninguém lê um grafo de módulos inteiro, mas quem revisa lê "este pull request faz o `domain` importar o `service`". O `sugomi diff` escreve o projeto como estava na ref do git numa pasta temporária, lê os dois grafos do mesmo jeito e reporta:

- os imports entre arquivos que a branch acrescentou e removeu, ou entre pastas com `--depth`;
- os ciclos de import novos;
- os achados novos das regras: os dois lados são checados com o `sugomi.json` de agora;
- os módulos, presentes antes e depois, cuja instabilidade (veja [`sugomi metrics`](./metrics)) subiu.

O `--json` dá `{"since", "imports": {"added", "removed"}, "loops", "findings", "unstable"}`. O comando relata e sai com 0, ou com 2 num erro.

## A Action

A `sugomi-dev/sugomi-js/diff@v0` publica o relatório como um comentário em cada pull request, e edita esse comentário a cada push:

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

| Input | Padrão | O que é |
|---|---|---|
| `since` | `origin/<base>` | a ref do git com que comparar; a branch em que o pull request entra |
| `depth` | um arquivo | um módulo por pasta, tantos níveis abaixo, como em `sugomi map --depth` |
| `comment` | `false` | publica o relatório como comentário (precisa de `pull-requests: write`) |
| `pull-request` | o do evento | o número do pull request a comentar |
| `github-token` | `github.token` | o token que publica o comentário |
| `working-directory` | `.` | a raiz do projeto |
| `version` | `latest` | a versão do sugomi a rodar |

O comentário começa com `<!-- sugomi diff -->`: a Action o acha por esse marcador e o edita. Enquanto nada muda no grafo de módulos, ela não comenta, e edita o que já tinha publicado. A saída `exit-code` é `0` quando ela relatou e `2` num erro, como uma ref que o checkout não baixou.

Um pull request de um fork recebe um token que não pode escrever: ali o comentário falha, e o resumo do job ainda tem o relatório.
