# Mapa de módulos

**O `sugomi map` desenha o grafo de módulos do seu projeto, em Mermaid, dentro da sua documentação.** Ele lê cada `require()` e `import`, e mantém em dia o diagrama entre dois marcadores do seu README. O GitHub o renderiza, e um pull request com o diagrama desatualizado falha.

````md
<!-- sugomi:map:start src/db -->
```mermaid
flowchart LR
  n0["index.js"]
  n1["models.js"]
  n0 --> n1
  n1 --> n0
  classDef cycle stroke:#cf222e,stroke-width:2px
  class n0,n1 cycle
  linkStyle 0,1 stroke:#cf222e,stroke-width:2px
```
<!-- sugomi:map:end -->
````

- **Sem configuração:** as opções de um diagrama ficam no marcador dele, e não há arquivo de config.
- **Legível por padrão:** um nó por arquivo até 30 arquivos; acima disso, um nó por pasta, no nível mais fundo que ainda dá até 30 nós. Testes e pacotes ficam de fora até você pedir, e os módulos do Node.js, sempre.
- **Ciclos em vermelho**, entre arquivos ou entre pastas, mas não por `import type`: esses somem quando o TypeScript compila.
- **Lê código, não texto:** ele faz o parse de cada arquivo (com o [oxc](https://oxc.rs)), e cada import é resolvido como o Node.js e o TypeScript resolvem: `paths` do `tsconfig`, `imports` do `package.json`, `.js` escrito no lugar de um `.ts`.
- **CommonJS e ESM por igual**, TypeScript e JSX incluídos.
- **Rápido:** um binário em Rust, com os arquivos lidos em paralelo.

## Início rápido

Escreva os dois marcadores onde o diagrama deve ficar, em qualquer arquivo Markdown, cada um na sua linha:

```md
## Módulos

<!-- sugomi:map:start -->
<!-- sugomi:map:end -->
```

Depois rode na raiz do projeto. Ele desenha todos os diagramas de todos os arquivos Markdown:

```console
$ npx sugomi map
Updated README.md:3
```

Rode de novo quando quiser: ele só escreve um diagrama que mudou.

## Opções

As opções de um diagrama vão no marcador de início, como flags:

```md
<!-- sugomi:map:start src/api --depth 2 --exclude **/*.generated.ts -->
<!-- sugomi:map:end -->
```

| Opção | Padrão | |
| --- | --- | --- |
| `<folder>` | a pasta do arquivo Markdown | A pasta desenhada, a partir da do arquivo Markdown |
| `--depth <n>` | | Um nó por pasta, `<n>` níveis abaixo da pasta desenhada |
| `--files` | | Um nó por arquivo, quantos forem |
| `--include <glob>` | todos os arquivos | Só os arquivos que casam, a partir da pasta desenhada (`api/**`) |
| `--exclude <glob>` | | Menos os arquivos que casam (`**/*.stories.tsx`); repita para mais |
| `--packages` | | Os pacotes npm que cada módulo importa, como nós |
| `--tests` | | Os testes também: `test/`, `tests/`, `__tests__/`, `__mocks__/`, `*.test.*`, `*.spec.*` |
| `--focus <path>` | | Só este arquivo ou pasta, a partir da pasta desenhada, e os arquivos que ele importa ou que o importam |
| `--reaches <path>` | | Só este arquivo ou pasta, e os arquivos que chegam a ele por imports: o que uma mudança nele pode quebrar |
| `--format <name>` | `mermaid` | `dot` imprime um grafo do Graphviz, e `html`, uma página para explorar ([abaixo](#uma-pagina-para-explorar-o-grafo)); só com `--print` |

`--focus` e `--reaches` podem ser repetidos e combinados (um arquivo é desenhado quando os dois o mantêm), e `--depth` agrupa em pastas o que eles mantêm.

Assim, num monorepo, `apps/web/README.md` com os marcadores sem opções desenha `apps/web`, e `docs/architecture.md` pode desenhar o repositório inteiro por pasta com `<!-- sugomi:map:start .. --depth 2 -->`.

## O que o diagrama mostra

| No código | No diagrama |
| --- | --- |
| Um arquivo | Um nó, dentro da caixa da sua pasta |
| Uma pasta, com `--depth` ou quando há muitos arquivos | Um nó chamado `pasta/`, dentro da caixa da pasta acima |
| `require()`, `import`, `import()`, `export ... from` | Uma seta `-->` para o módulo importado |
| `import type`, ou um import só de tipos | Uma seta tracejada `-.->` |
| Módulos que importam um ao outro, em ciclo | Nós e setas vermelhos |
| Uma pasta com um ciclo dentro | Um nó vermelho |
| Um pacote (com `--packages`) | Um hexágono |

Não são desenhados: imports de JSON, CSS e outros arquivos que não são código, de um arquivo fora da pasta desenhada, e um `import()` ou `require()` de um nome que só se conhece em execução. Um import de um arquivo que não existe (em geral um alias que só o bundler conhece) fica de fora, com um aviso na saída de erro; e também um arquivo com erro de sintaxe.

## Uso

```sh
npx sugomi map                       # desenha todos os diagramas de todos os arquivos Markdown
npx sugomi map README.md             # só os diagramas do README.md
npx sugomi map --check               # não escreve nada; sai com 1 quando um está desatualizado
npx sugomi map --print src --depth 1 # imprime um diagrama, com as opções de um marcador
npx sugomi map --print --focus src/db --format dot | dot -Tsvg > db.svg # com o Graphviz
npx sugomi map --print --format html > map.html                       # uma página para explorar
```

Sem nenhum diagrama nos arquivos Markdown, `npx sugomi map` imprime o do projeto e como mantê-lo.

| Código de saída | Significado |
| --- | --- |
| 0 | Os diagramas foram desenhados, ou estão em dia |
| 1 | `--check`: um diagrama está desatualizado |
| 2 | Um erro: um marcador ou argumento errado, uma pasta que não existe |

## Uma página para explorar o grafo

O `npx sugomi map --print --format html > map.html` escreve um arquivo HTML que não busca nada na rede. O Mermaid vem dentro dele e desenha o grafo, com as pastas como caixas e uma cor para cada pasta do topo. O arquivo tem cerca de 3,6 MB, com o Mermaid incluído. Ele aceita todas as opções do `--print`, inclusive `--depth`, `--focus` e `--reaches`.

- O painel lateral dá os números: módulos, imports, arquivos em ciclos e achados.
- **Clique num nó** para vê-lo num painel: o que ele importa, o que o importa e os achados dele. Os imports e quem o importa continuam acesos, e o resto apaga.
- **Navegar:** arraste para mover, role para dar zoom, e `⤢` ajusta o grafo à tela.
- **Busca:** a caixa (ou `/`) marca os arquivos e pastas cujo caminho contém o que você digita, e Enter vai para o primeiro.
- **Pastas:** clique numa pasta da lista para dobrá-la num nó só, e no nó para abri-la. Um projeto com mais de 60 arquivos abre com as pastas do topo dobradas.
- **Marcas:** ciclos de import são vermelhos com `↻`, e imports só de tipos são tracejados.
- **Achados:** com uma seção `layers` no `sugomi.json`, a página lista o que o `sugomi layers` acha no projeto inteiro. Clique num achado para selecionar o arquivo. Um import apontado por um achado é desenhado grosso e laranja.
- **Temas:** claro e escuro, seguindo o sistema, com `◐` para trocar.

## No CI

Falhe um pull request cujos diagramas não são o grafo do código; cada um desatualizado é um erro no marcador dele:

```yaml
- uses: actions/checkout@v4
- uses: sugomi-dev/sugomi-js/modmap@v0
  with:
    check: true
```

Ou redesenhe e faça o commit, a cada push na `main`:

```yaml
on:
  push:
    branches: [main]

permissions:
  contents: write

jobs:
  modmap:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: sugomi-dev/sugomi-js/modmap@v0
        with:
          commit: true
```

| Input | Padrão | |
| --- | --- | --- |
| `check` | `false` | Não escreve nada; falha quando um diagrama está desatualizado |
| `commit` | `false` | Faz commit e push dos arquivos Markdown quando um diagrama mudou; precisa de `contents: write` |
| `commit-message` | `docs: redraw the module diagrams` | |
| `files` | todos os arquivos Markdown | Só estes arquivos Markdown, separados por espaços |
| `working-directory` | `.` | A raiz do projeto |
| `version` | `latest` | A versão do `sugomi` a rodar |

Um push com o `GITHUB_TOKEN` do workflow não dispara outro workflow, então o commit não entra em loop.
