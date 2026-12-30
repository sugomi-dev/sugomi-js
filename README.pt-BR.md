<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/mark-dark.svg">
    <img src="assets/brand/mark.svg" alt="" width="96">
  </picture>
</p>

<h1 align="center">sugomi</h1>

<p align="center">
  Ferramentas que leem o grafo de módulos do seu projeto JavaScript ou TypeScript.
</p>

<p align="center">
  <a href="https://www.npmjs.com/package/sugomi"><img src="https://img.shields.io/npm/v/sugomi" alt="npm"></a>
  <a href="LICENSE"><img src="https://img.shields.io/npm/l/sugomi" alt="Licença MIT"></a>
</p>

<p align="center">
  <a href="https://github.com/sugomi-dev/sugomi-js/blob/main/README.md"><img src="https://img.shields.io/badge/lang-English-blue" alt="Read in English"></a>
  <a href="https://github.com/sugomi-dev/sugomi-js/blob/main/README.pt-BR.md"><img src="https://img.shields.io/badge/lang-Portugu%C3%AAs%20(BR)-green" alt="Leia em português"></a>
</p>

<p align="center">
  <a href="https://sugomi-js.sugomi.dev/pt-br/">Site</a> · <a href="https://sugomi-js.sugomi.dev/docs/pt-br/">Documentação</a>
</p>

---

O sugomi lê cada `require()` e `import` de um projeto, resolve cada um como o Node.js e o
TypeScript resolvem, e responde perguntas sobre o grafo que sai daí: o que nada usa, que imports
atravessam uma fronteira, até onde uma mudança chega, se uma pasta tem motivo para existir.

É um binário em Rust, um pacote npm e um arquivo de configuração, o `sugomi.json`, com uma seção
por comando. Ocupa o lugar do Knip ou do depcheck para código morto, do dependency-cruiser ou do
madge para fronteiras e ciclos, e do archwarden para regras e decisões de arquitetura.

- **Resolução de verdade, nunca por nome:** `paths` do `tsconfig`, `imports` e `exports` do
  `package.json`, um `.js` escrito no lugar de um `.ts`, os pacotes de um monorepo (instalados ou
  não), e CommonJS como ele é escrito de verdade: `require('./routes')(app)`,
  `module.exports = { ... }`, `` require(`./handlers/${nome}`) ``.
- **Rápido, e não executa nada:** os arquivos são lidos com o [oxc](https://oxc.rs) em paralelo,
  e as configs das suas ferramentas são lidas como texto, nunca executadas. Um monorepo de 17 mil
  arquivos leva cerca de um segundo.
- **Feito para adotar em código existente:** um baseline para a dívida de hoje, `--since <ref>`
  para só o que uma branch acrescenta, e anotações nas linhas do pull request.
- **Feito também para agentes de IA:** um servidor MCP que responde com o grafo real, e hooks que
  mantêm as regras enquanto um agente escreve.

## Início rápido

```sh
npm i -D sugomi   # ou pnpm add -D / yarn add -D / bun add -d
npx sugomi dead init      # um sugomi.json a partir do package.json
npx sugomi dead           # arquivos, exports e dependências que nada usa
npx sugomi affected --since main --tests
```

O pacote baixa só o binário da sua plataforma (Linux x64/arm64, macOS x64/arm64, Windows x64),
sem script de instalação. Os binários também vão anexados a cada
[release](https://github.com/sugomi-dev/sugomi-js/releases), cada um com um `.sha256`.

## O que ele faz

### Achar o que nada usa

| Comando | O que faz |
|---|---|
| [`sugomi dead`](crates/prunr/README.pt-BR.md) | Arquivos, exports, tipos, membros de enum e de classe, imports e dependências sem uso; dependências não declaradas ou no lugar errado; imports circulares. O `fix` apaga o que está morto, e o `why` explica por que algo está vivo. |
| [`sugomi env`](crates/envdrift/README.md) | As variáveis de ambiente que o código lê e o `.env.example` não documenta, e as que ele documenta e nada lê. |
| [`sugomi licenses`](crates/sugomi/README.md#licenses-of-the-dependencies-sugomi-licenses) | As dependências cuja licença o projeto proíbe ou não permite, lidas do `node_modules`; `--list` para a licença de cada dependência. |

### Manter a arquitetura

| Comando | O que faz |
|---|---|
| [`sugomi layers`](crates/layers/README.md) | Os imports que vão contra as camadas que você declara: uma ordem de cima para baixo, `forbid`, `allow`, cadeias que não podem chegar a um lugar, e pastas sem ciclo de import. |
| [`sugomi conventions`](crates/conventions/README.md) | O que não é sobre imports: as pastas e arquivos que um diretório tem, o spec que cada unidade precisa, os nomes que os arquivos exportam, as chamadas que fazem. |
| [`sugomi check`](crates/sugomi/README.md#a-page-for-a-human-sugomi-check---html) | Todas as regras de `layers` e de `conventions` de uma vez, no projeto ou num arquivo (`--file`, `--stdin`), com `--html` para uma página que uma pessoa lê. |
| `sugomi decisions` | As decisões de arquitetura do `sugomi.json`, as regras que mantêm cada uma, e uma página por decisão (`--write`) que preserva o que as pessoas escreveram nela. |
| [`sugomi baseline`](crates/sugomi/README.md#exceptions-sugomi-allow-and-the-baseline) | Aceita os achados de hoje, para as checagens falharem só no que é novo. |
| `sugomi doctor` | Se o `sugomi.json` quer dizer o que você pensa (`--strict`), e se cada regra barra uma violação plantada (`--verify`). |
| `sugomi explain` | Para que serve uma regra ou uma decisão, o que ela governa e o que ela acha agora. |

### Antes e depois de uma mudança

| Comando | O que faz |
|---|---|
| [`sugomi affected`](crates/sugomi/README.md#sugomi-affected) | Os arquivos e testes que uma mudança alcança pelos imports: rode só os testes que uma branch afeta. |
| [`sugomi impact`](crates/sugomi/README.md#before-you-move-a-file-sugomi-impact) | O que mover um arquivo ou uma pasta mudaria, regras e imports incluídos; o `--apply` move e reescreve cada import. |
| [`sugomi orphans`](crates/sugomi/README.md#does-this-folder-have-a-reason-to-exist-sugomi-orphans) | Quem importa cada pasta: só o próprio módulo, só os outros, os dois, ou ninguém. |
| `sugomi describe`, `scaffold` | As regras de um caminho que ainda não precisa existir, e a forma que um arquivo novo ali deve ter. |
| [`sugomi map`](crates/modmap/README.md) | O grafo de módulos como diagrama Mermaid, mantido em dia na sua documentação. |
| [`sugomi metrics`](crates/sugomi/README.md#how-coupled-is-each-module-sugomi-metrics) | O acoplamento de cada arquivo ou pasta: quem o importa, o que ele importa e quão instável ele é. |
| [`sugomi hotspots`](crates/sugomi/README.md#where-is-a-change-risky-sugomi-hotspots) | Os arquivos que mais mudam e são os mais complexos, pelo git: onde uma mudança pede mais cuidado. |
| [`sugomi diff`](crates/sugomi/README.md#what-a-branch-changed-sugomi-diff) | O que uma branch mudou no grafo de módulos: imports, ciclos, findings e instabilidade, como comentário para a pull request. |

### Para agentes de IA

| Comando | O que faz |
|---|---|
| [`sugomi mcp`](crates/sugomi/README.md#sugomi-mcp) | Um servidor MCP com os comandos acima: o agente pergunta quem importa um arquivo em vez de procurar o nome dele com grep. |
| [`sugomi hooks install --claude-code`](crates/sugomi/README.md#sugomi-hooks-install---claude-code) | Hooks que recusam uma escrita que quebra uma regra, contam as regras ao agente quando a sessão começa, e relatam o que um turno quebrou. `--gemini`, `--codex` e `--cursor` os instalam no Gemini CLI, no Codex e no Cursor. |
| `sugomi agent-guide` | Todas as regras num resumo curto em Markdown para o `AGENTS.md` ou o `CLAUDE.md`. |

Rode `sugomi --help`, ou `sugomi <comando> --help` para as opções de um comando. Cada comando
está descrito no [README do sugomi](crates/sugomi/README.md) (em inglês), e eles também são uma
API JavaScript: [`require("sugomi")`](crates/sugomi/README.md#from-javascript).

## Uma config: `sugomi.json`

Cada comando lê a sua seção; um projeto declara só as que usa.

```json
{
  "$schema": "https://unpkg.com/sugomi/schema.json",
  "dead": {
    "entries": { "production": ["src/index.js"], "test": ["test/**"] }
  },
  "decisions": [
    { "id": "ADR-1", "title": "O domínio não faz I/O", "why": "ele é testado sem mocks" }
  ],
  "layers": {
    "order": [["src/controller", "src/consumers"], "src/service", "src/repository", "src/domain"],
    "forbid": [
      {
        "id": "domain-is-pure",
        "from": "src/domain",
        "packages": ["axios", "fs"],
        "decision": "ADR-1"
      }
    ],
    "ignore": ["**/__mocks__/**"]
  },
  "conventions": {
    "rules": [
      { "type": "presence", "id": "package-declares-itself", "roots": "packages/*", "require": ["package.json"] }
    ]
  }
}
```

O `sugomi schema` imprime o JSON Schema, que os editores usam para completar pelo `$schema`. Uma
config pode partir de presets compartilhados por um time com
[`extends`](crates/sugomi/README.md#presets-extends).

## No CI

```yaml
- uses: actions/checkout@v4
  with:
    fetch-depth: 0
- run: npm ci
- run: npx sugomi dead --github --since origin/${{ github.base_ref }}
- run: npx sugomi check --github
```

O `--github` transforma cada achado numa anotação na linha dele no pull request. Uma checagem sai
com `0` quando nada falha, `1` com achados que falham, e `2` quando não consegue rodar. Alguns
comandos vêm como Actions que dispensam o passo de instalação: `sugomi-dev/prunr@v0` (código
morto), [`sugomi-dev/sugomi-js/envdrift@v0`](envdrift/README.md),
[`sugomi-dev/sugomi-js/modmap@v0`](modmap/README.md) e
[`sugomi-dev/sugomi-js/diff@v0`](diff/README.md) (o que um pull request mudou no grafo de
módulos, como um comentário nele).

## Vindo de outra ferramenta

| De | Para | Como |
|---|---|---|
| Knip, depcheck, unimported, ts-prune | `sugomi dead` | O `sugomi dead init` traduz a config do Knip. Veja [Migrando do Knip](https://sugomi-js.sugomi.dev/docs/pt-br/dead/migrating-from-knip). |
| dependency-cruiser, madge | `sugomi layers` | Uma regra `forbidden` vira uma regra `forbid` (`from.path` → `from`, `to.path` → `to`, `pathNot` → `exceptFrom`/`exceptTo`, `comment` → `why`), e `no-circular` vira uma regra `cycles`. O `sugomi doctor --verify` planta uma violação de cada regra para conferir a tradução. |
| archwarden | `sugomi check` e o resto | `sugomi init --from archwarden`. Veja [Coming from archwarden](crates/sugomi/README.md#coming-from-archwarden) (em inglês). |
| `@prunr/prunr`, `envdrift`, `modmap` | `sugomi dead`, `env`, `map` | As opções são as mesmas; [três nomes mudaram](crates/sugomi/README.md). |

## Contribuindo

O sugomi é feito com TDD e 100% de cobertura de testes. Veja o [CONTRIBUTING.md](CONTRIBUTING.md).

## Licença

[MIT](LICENSE)
