# Migrando do Knip

Esta página é para um projeto que já roda o [Knip](https://knip.dev) e quer experimentar o prunr. Os dois montam um grafo de módulos a partir das entradas e reportam o que nada alcança. As diferenças estão em como cada um lê o código e as configs das ferramentas, e no que cada um escolhe não reportar.

## Antes de trocar

O Knip é a referência para ESM e TypeScript. Num projeto só de ESM e TypeScript, ele tem mais estrada, e executa as configs, então vê o que uma config monta com código. O prunr cobre todas as ferramentas para as quais o Knip tem plugin ([Frameworks](frameworks.md)), lendo as configs sem executá-las. O prunr compensa quando há CommonJS no meio, ou quando velocidade e uma ferramenta só importam mais. Os motivos estão no README, em [Why prunr, and not Knip](https://github.com/sugomi-dev/sugomi-js/blob/main/crates/prunr/README.md#why-prunr-and-not-knip-or-other-tools) (em inglês).

## Passo a passo

### 1. Instale e crie o `sugomi.json`

```sh
npm i -D sugomi   # ou pnpm add -D / yarn add -D / bun add -d
npx sugomi dead init
```

O `sugomi dead init` lê a config do Knip (`knip.json`, `knip.jsonc`, `.knip.json`, `.knip.jsonc`, `knip.ts`, `knip.js`, `knip.config.ts`, `knip.config.js`, ou a chave `knip` do `package.json`). Uma config em TypeScript ou JavaScript é lida como texto, nunca executada. Ele traduz:

- `entry` para `entries.production`, ou `entries.test` quando o padrão é de teste (`test/**/*.test.ts`). O `!` no fim, que marca produção no Knip, sai; um padrão negado (`!src/gen/**`) continua negado, e tira os seus arquivos das entradas.
- o `entry` de cada pacote em `workspaces`, com a pasta do pacote na frente.
- `ignoreDependencies` para `dependencies.ignore`.
- `ignore` para `ignore`, com a pasta do pacote na frente para um pacote em `workspaces`.
- as `rules` da raiz para `rules`, cada tipo de issue trocado pelo seu achado (a tabela em [Tipos de issue](#tipos-de-issue)). Quando dois tipos viram um achado só (`nsExports` e `nsTypes`), vale o primeiro.
- um plugin da raiz com o nome de um do prunr para `plugins`: `true`, `false`, ou o `config` e o `entry` dele.

O resto é listado, para você decidir. Com este `knip.jsonc`:

```jsonc
{
  "entry": ["src/server.ts!", "./scripts/*.ts", "test/**/*.test.ts", "!src/gen/**"],
  "ignoreDependencies": ["left-pad"],
  "ignore": ["dist/**"],
  "rules": { "types": "off", "dependencies": "warn", "optionalPeerDependencies": "off" },
  "jest": { "config": "config/jest.config.js", "project": ["src/**"] }
}
```

O `sugomi dead init` escreve:

```json
{
  "$schema": "https://unpkg.com/sugomi/schema.json",
  "dead": {
    "entries": {
      "production": ["!src/gen/**", "scripts/*.ts", "src/server.ts"],
      "test": ["test/**/*.test.ts"]
    },
    "dependencies": { "ignore": ["left-pad"] },
    "ignore": ["dist/**"],
    "plugins": { "jest": { "config": ["config/jest.config.js"] } },
    "rules": { "unused-type": "off", "unused-dependency": "warn", "optional-peer-import": "off" }
  }
}
```

e imprime:

```console
created sugomi.json from knip.jsonc
not translated (no equivalent in prunr): jest.project
```

O `sugomi dead init` para se já existe um `sugomi.json`.

### 2. Revise as entradas

O prunr acha muitas entradas sozinho, então a lista traduzida costuma ser maior do que precisa:

- os arquivos que os `scripts` do `package.json` rodam (`node src/server.js`, `tsx watch src/index.ts`);
- num pacote publicado (sem `"private": true`), as entradas que o `package.json` declara (`exports`, `main`, `module`);
- as entradas dos frameworks que ele conhece (Vite, Next.js, NestJS, Nuxt, SvelteKit, Astro...) e os arquivos de teste dos runners que ele conhece (Jest, Vitest, Mocha, `node --test`, Playwright...).

Tire o que já está coberto, e deixe só o resto. `entries.production` pode ser vazio (`[]`). Veja [Configuração](configuration.md) e [Frameworks](frameworks.md).

Para cada item da linha "not translated":

- `project`: o prunr lê todos os arquivos-fonte. Um arquivo sem uso de propósito precisa de um `/* sugomi-ignore-file */` (ou de um glob em `ignore`), e um export público de propósito, de um `// sugomi-ignore-next-line` ou de uma tag `@public` ([Ignorar no código](ignore.md)).
- um `entry` de arquivos que o prunr não lê (`src/styles/*.scss`): o Knip compila folhas de estilo para achar os imports delas; o prunr lê os imports das que o seu código importa, e uma entrada delas não encontraria nenhum arquivo-fonte.
- `rules.<nome>`: um tipo de issue sem achado no prunr, ou uma severidade que não é `error`, `warn` nem `off`. As `rules` de um pacote em `workspaces` são listadas como `workspaces.<pasta>.rules`: no prunr, as `rules` valem para o repositório inteiro.
- `<plugin>.<opção>`: uma opção de plugin que não é `config` nem `entry` (`project`, uma config que não é um caminho), sem equivalente; e `<plugin>`, um plugin do Knip cujo nome não é o de um do prunr (o prunr dá ao plugin o nome do pacote: `@playwright/test`, não `playwright`). Configure à mão em `plugins` ([Configuração](configuration.md#opcoes)).

### 3. Rode a checagem

```sh
npx sugomi dead
```

Se algo parece vivo para você, pergunte antes de apagar:

```sh
npx sugomi dead why src/money.js            # a cadeia de imports a partir de uma entrada
npx sugomi dead why src/money.js:Money.format   # quem usa o export
npx sugomi dead why express                 # os arquivos, scripts e ferramentas que precisam do pacote
```

Um pacote nomeado só na config de uma ferramenta que o prunr não conhece aparece como `unused-dependency`. Liste-o em `dependencies.ignore`.

### 4. Registre um baseline

Para adotar o prunr sem corrigir tudo de uma vez, ponha `"baseline": ".prunr-baseline.json"` na seção `dead` do `sugomi.json`, rode `npx sugomi dead baseline` e faça o commit do arquivo. Os achados conhecidos deixam de falhar a checagem; os novos falham, e também os itens que não são mais encontrados, até você rodar `sugomi dead baseline` de novo. Veja [CI e código legado](ci.md#adotando-num-codigo-legado).

O `sugomi dead fix` apaga o que está morto e limpa o `package.json` quando você quiser diminuir a lista ([`sugomi dead fix`](fix.md)).

### 5. Troque o Knip no CI

```yaml
- uses: actions/checkout@v4
  with:
    fetch-depth: 0
- run: npm ci
- run: npx sugomi dead --github --since origin/${{ github.base_ref }}
```

Ou com a Action, que dispensa o passo de instalação:

```yaml
- uses: actions/checkout@v4
  with:
    fetch-depth: 0
- uses: sugomi-dev/prunr@v0
  with:
    since: origin/${{ github.base_ref }}
```

Depois tire o `knip` das `devDependencies` e apague a config dele.

## Correspondências

Só o que existe no prunr hoje. "Sem equivalente" quer dizer que não há opção nem achado para isso.

### Configuração {#correspondencia-config}

| Knip | prunr |
|---|---|
| `knip.json`, `knip.ts`, a chave `knip`... | `sugomi.json` (o `sugomi dead init` traduz a config do Knip) |
| `entry` | `entries.production` e `entries.test` |
| `entry` com `!` no fim (produção) | `entries.production` |
| um padrão negado em `entry` (`!src/gen/**`) | O mesmo padrão negado em `entries` (ou `ignore`) |
| `project` | Sem equivalente: todo arquivo-fonte é lido |
| `ignore` | `ignore` (os arquivos continuam no grafo; ele nunca ignora achados de dependência), ou `/* sugomi-ignore-file */` no arquivo |
| `ignoreDependencies` | `dependencies.ignore` |
| `ignoreBinaries` | Sem equivalente; comandos que nenhum pacote instalado fornece (`git`, `docker`) nunca são reportados |
| `ignoreExportsUsedInFile` | Ligado por padrão; `"exports": { "reportUsedInFile": true }` os reporta, como o padrão do Knip |
| `workspaces` | Os pacotes são achados pelas declarações do gerenciador de pacotes ([Monorepos](monorepos.md)); `workspaces.<pasta>` no `sugomi.json` aceita `entries`, `ignore` e `dependencies.ignore` por pacote; o `sugomi dead init` leva o `entry` de cada pacote para as `entries` da raiz |
| `rules` | `rules`, com `error`, `warn` e `off` por tipo de achado, para o repositório inteiro (o `sugomi dead init` traduz as da raiz) |
| opções de plugin (`jest: { config, entry }`) | `plugins` com os mesmos `config` e `entry` (`{ "jest": { "config": [...], "entry": [...] } }`); as outras opções de um plugin não têm equivalente |
| `@public` do JSDoc | `@public` do JSDoc |

### Linha de comando

| Knip | prunr |
|---|---|
| `knip` | `sugomi dead` |
| `knip --production` | `sugomi dead --production` |
| `knip --strict` | `sugomi dead --strict` ([modo estrito](monorepos.md#modo-estrito)) |
| `knip --fix` | `sugomi dead fix` (`--dry-run` para ver as mudanças antes) |
| `knip --fix --format` | `sugomi dead fix --format` (Biome ou Prettier, instalado em `node_modules`) |
| `--reporter` | Uma flag por formato: `--json`, `--github`, `--sarif`, `--codeclimate`, `--markdown` |
| as opções de trace | `sugomi dead why <arquivo>`, `sugomi dead why <arquivo>:<export>`, `sugomi dead why <pacote>` |
| `--workspace` | `sugomi dead --workspace <pasta>`: o repositório inteiro é analisado, e só os achados daquele pacote aparecem ([Monorepos](monorepos.md#um-pacote-de-cada-vez)) |
| `--include`, `--exclude` | `--include`, `--exclude` com os tipos do prunr (`--include unused-file,unused-export`), no `check` e no `fix` |
| `--watch` | `sugomi dead --watch` |
| `--cache` | Sem equivalente: uma checagem leva milissegundos |
| a extensão do VS Code e o servidor de linguagem | `sugomi dead lsp`, um servidor de linguagem para qualquer editor com cliente LSP, e uma [extensão do VS Code](https://marketplace.visualstudio.com/items?itemName=sugomi-dev.prunr) ([Editores](editors.md)) |

### Tipos de issue

| Knip | prunr |
|---|---|
| `files` | `unused-file` |
| `dependencies`, `devDependencies` | `unused-dependency`; um pacote em `dependencies` que só os testes usam é `misplaced-dependency` |
| `optionalPeerDependencies` | `optional-peer-import` (um aviso) |
| `unlisted` | `missing-dependency` |
| `binaries` | `missing-binary` |
| `unresolved` | `unresolved-require` (um aviso) |
| `exports` | `unused-export` (enums incluídos) |
| `types` | `unused-type` (tipos e interfaces) |
| `nsExports`, `nsTypes` | `namespace-export`, desligado por padrão (ligue em `rules` ou com `--include`) |
| `enumMembers` | `unused-enum-member` |
| `classMembers` | `unused-class-member` (só numa aplicação, não num pacote publicado) |
| `duplicates` | `duplicate-export` |
| `catalog` | `unused-catalog-entry` (catálogos do pnpm) |

O prunr também reporta `unused-import`, `circular-import`, `unused-ignore` e `unparsed-file`. Cada um está descrito em [Achados](checks.md).

## O que muda no comportamento

Espere menos arquivos e exports do que o Knip reporta. A maior parte da diferença é de propósito. No [benchmark](https://github.com/sugomi-dev/sugomi-js/blob/main/docs/benchmark.md), todo achado que só o Knip reporta foi classificado (nenhum ficou sem categoria, [item 33 do roadmap](https://github.com/sugomi-dev/sugomi-js/blob/main/docs/roadmap/33-knip-only-triage.md)).

- **Fixtures de teste não são reportadas.** Os arquivos de uma pasta de fixtures dentro de uma pasta de testes (`test/fixtures/`, `__tests__/__fixtures__/`, `test/samples/`) são dados que os testes leem: o que eles importam conta como uso, mas nada neles é reportado. No benchmark, 19.996 dos arquivos que só o Knip reporta estão numa pasta assim.
- **Exports usados no próprio arquivo não são reportados.** No benchmark, são 997 dos exports que só o Knip reporta. O `sugomi dead why arquivo:export` diz quando um export é usado no próprio arquivo.
- **Os exports de uma entrada são a interface dela,** e não são reportados (233 no benchmark).
- **Na dúvida, o módulo inteiro conta como usado.** Um módulo passado adiante ou lido por uma chave calculada (`ErrorCodeToName[code]`) mantém vivos todos os seus exports (3.817 no benchmark, quase todos das tabelas de constantes do mysql e do mysql2). É melhor deixar passar um export morto do que reportar um vivo.
- **CommonJS é lido como é escrito.** Cada chave de `module.exports = { a, b: fn, c() {} }` é um export, e `const x = require("./x")` seguido de `x.name` usa `name`. O Knip trata um objeto assim como um export default só. No benchmark, 713 exports que só o Knip reporta são usados pelo nome desse jeito.
- **As configs das ferramentas são lidas como texto, nunca executadas.** O Knip as carrega executando, e em 7 projetos do benchmark parou num erro ao carregar uma (ESLint, Vite, tRPC, TanStack Query, Excalidraw, browserify, markdown-it). O prunr lê só valores literais; uma config montada em execução cai nos padrões da ferramenta, e você cobre o resto com `entries.test`.
- **Dependências instaladas.** Em 8 projetos do benchmark a instalação falhou, e o Knip não roda sem as dependências; o prunr rodou nos 100. Algumas checagens leem o `node_modules`: `missing-binary`, o campo `bin` de um pacote e as peer dependencies.
- **Testes não mantêm código vivo.** O que só os testes usam é reportado com `(only tests use it)` (`"testOnly": true` no JSON). O `sugomi dead fix` não mexe neles.
- **Arquivos `.d.ts` não estão no grafo,** então nunca são reportados.
- **Test runners que o Knip não conhece.** No benchmark, 5.337 arquivos que só o Knip reporta são de teste, e um runner os roda (borp, o Mocha do node-redis, tsd).

## Velocidade

Nos 85 projetos do benchmark em que os dois rodaram, numa máquina Linux de 32 núcleos, com o Knip 5 rodado por `npx` (o tempo dele inclui iniciar o Node):

| Projeto | prunr | Knip |
|---|---|---|
| webpack | 1,14 s | 6,86 s |
| date-fns | 0,10 s | 4,75 s |
| mongoose | 0,03 s | 2,93 s |
| rollup | 0,33 s | 2,51 s |
| express | 0,01 s | 1,75 s |

A maioria dos projetos leva de 0,01 a 0,03 s com o prunr. Num monorepo privado de 13 mil arquivos, fora do benchmark, a checagem leva 0,6 s. A tabela completa está no [benchmark](https://github.com/sugomi-dev/sugomi-js/blob/main/docs/benchmark.md).

## Concordância

Nos mesmos 85 projetos, somando todos:

| | Os dois | Só o prunr | Só o Knip |
|---|---|---|---|
| Arquivos sem uso | 20.951 | 840 | 26.039 |
| Exports sem uso | 193 | 104 | 5.983 |
| Dependências sem uso | 511 | 135 | 455 |

Os 102 exports que só o prunr reporta foram conferidos um a um ([item 23 do roadmap](https://github.com/sugomi-dev/sugomi-js/blob/main/docs/roadmap/23-validation-corpus.md)). Das 455 dependências que só o Knip reporta, 432 são importadas por um arquivo do pacote (no npm CLI, os workspaces que o Knip não lê), e 23 são tipos, scripts e peers de um pacote usado.
