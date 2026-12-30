# Configuração

Crie um `sugomi.json` na raiz do projeto (`sugomi dead init` gera um primeiro, a partir do
`package.json`) e rode `sugomi dead` nela. Exemplos, benchmarks e testes de tipos (`examples/`,
`benchmarks/`, `*.test-d.ts`...) vão para o `entries.test` dele: nada os importa, mas não estão
mortos.

A configuração do `sugomi dead` é a seção `dead` do `sugomi.json`: toda chave deste guia
(`entries`, `rules`, `ignore`...) fica dentro dela. Os outros comandos terão seções próprias.

Vindo do Knip, o `sugomi dead init` traduz a config dele (`knip.json`, `knip.jsonc`, `knip.ts`,
`knip.config.ts`... ou a chave `knip` do `package.json`, lida sem ser executada):

- `entry` vira `entries.production`, ou `entries.test` quando o padrão é de teste
  (`test/**/*.test.ts`); o `!` no fim, que marca produção no Knip, sai, e um padrão negado
  (`!src/gen/**`) continua negado;
- as `entry` de cada pacote em `workspaces` ganham a pasta dele na frente;
- `ignoreDependencies` vira `dependencies.ignore`, com cada expressão regular (`^@acme/`) trocada
  pelos pacotes do projeto que ela pega;
- `ignore` vira `ignore`, com a pasta do pacote na frente quando está dentro de `workspaces`;
- as `rules` da raiz viram `rules`, com cada tipo de problema do Knip trocado pelo achado
  equivalente: `files` → `unused-file`, `dependencies` e `devDependencies` →
  `unused-dependency`, `unlisted` → `missing-dependency`, `binaries` → `missing-binary`,
  `unresolved` → `unresolved-require`, `exports` → `unused-export`, `types` → `unused-type`,
  `nsExports` e `nsTypes` → `namespace-export`, `enumMembers` → `unused-enum-member`, `classMembers` →
  `unused-class-member`, `duplicates` → `duplicate-export` e `catalog` →
  `unused-catalog-entry`;
- um plugin da raiz com o mesmo nome de um do prunr (`jest`, `mocha`, `webpack`...) vira
  `plugins`: `true`, `false`, ou o `config` e o `entry` dele.

O que não tem equivalente (`project`, as outras opções dos plugins, um tipo de
problema sem achado correspondente ou com severidade que não é texto, as `rules` de dentro de um
pacote de `workspaces`) sai listado depois de `created sugomi.json from knip.json`, para você
decidir: o prunr lê todo arquivo-fonte, e um arquivo de propósito sem uso pede um
`// sugomi-ignore-file`. Veja [Migrando do Knip](en/migrating-from-knip.md) (em inglês).

```json
{
  "$schema": "https://unpkg.com/sugomi/schema.json",
  "dead": {
    "entries": {
      "production": ["src/index.js", "bin/cli.js"],
      "test": ["test/**", "**/*.test.js"]
    },
    "dependencies": {
      "ignore": ["eslint-plugin-import"]
    },
    "ignore": ["src/generated/**"],
    "rules": {
      "unused-class-member": "warn",
      "circular-import": "off"
    },
    "baseline": ".prunr-baseline.json"
  }
}
```

## Opções

| Opção | Obrigatória | O que é |
|---|---|---|
| `entries.production` | sim | Caminhos ou globs dos arquivos por onde o programa começa. Tudo o que eles alcançam, direta ou indiretamente, está vivo. Os arquivos que os `scripts` rodam já são entradas, e os de Vite, Next.js e NestJS também ([Frameworks](frameworks.md)); num pacote publicado (sem `"private": true`), as entradas que o `package.json` declara (cada subcaminho de `exports`, `main`, `module`) também, procuradas no fonte quando apontam para um build. Liste só o resto, ou deixe vazio (`[]`). |
| `$schema` | não | O JSON Schema do arquivo, para autocompletar e validar no editor. |
| `entries.test` | não | Caminhos ou globs do código de teste, incluindo helpers e mocks. Código de teste nunca é reportado, e o que só ele alcança está morto em produção. Com Jest ou Vitest, liste só o que o runner não acha sozinho. |
| `dependencies.ignore` | não | Pacotes que ficam de fora das verificações de dependência: os carregados de um jeito que nem o grafo nem os `scripts` mostram (um plugin citado no arquivo de configuração de outra ferramenta). |
| `plugins` | não | Plugins desligados (`false`) ou ligados (`true`) pelo nome, como em `{ "jest": false, "mocha": true }`: cada um se liga sozinho quando o `package.json` declara o pacote dele, e esta chave vale mais. O nome é o do pacote que o liga (`jest`, `@playwright/test`, `eslint`, os da lista em [Frameworks](frameworks.md)); um nome desconhecido é erro. Em vez de `true`, opções também ligam o plugin: `{ "jest": { "config": ["config/jest.config.js"], "entry": ["test/**/*.it.js"] } }`. `config` são os arquivos de configuração da ferramenta, lidos no lugar dos que o plugin procura pelo nome (`jest.config.*`); `entry` são globs dos arquivos que ela roda, código de teste, ou entradas de produção com um `!` no fim (`src/worker.ts!`). Os dois são relativos ao pacote. |
| `ignore` | não | Caminhos ou globs de arquivos cujos achados nunca são reportados (código gerado, arquivos copiados de terceiros). Eles continuam no grafo: o que usam segue usado. Um achado de dependência nunca é ignorado por esta chave, e um `circular-import` só quando todos os arquivos do ciclo estão nela. Para um export ou um arquivo só, prefira um comentário ([Ignorar no código](ignore.md)). |
| `testSupport` | não | Caminhos ou globs de código de teste que não é entrada: mocks, fakes e implementações em memória guardados junto do código de produção (`["**/*.in-memory.ts", "**/mocks/**"]`). O que os testes usam deles não é reportado, ao contrário do código de produção que só os testes usam (`only tests use it`); o que nem os testes usam continua `unused-file` ou `unused-export`. Um arquivo que, fora dos testes, só esse código usa (o helper de um mock) também é código de apoio. Vale também dentro de `workspaces`. |
| `rules` | não | A severidade de cada tipo de achado, como em `{ "unused-class-member": "warn", "circular-import": "off" }`: `error` reporta e falha o check, `warn` reporta sem falhar, `off` não reporta. Os tipos que ficam de fora mantêm a própria (`unresolved-require` e `unparsed-file` são avisos, o resto é erro), e `error` também transforma esses dois avisos em erro. O `namespace-export` vem desligado: `error` ou `warn` o ligam. Um tipo desconhecido é erro. Os nomes estão em [Achados](checks.md). |
| `exports.reportUsedInFile` | não | `true` reporta como `unused-export` (ou `unused-type`) um export que só o próprio arquivo usa (`export const a = 1; f(a)`): o valor é usado, o `export` não. Desligado por padrão. O `sugomi dead fix` não mexe nesses: remover o export removeria o que o arquivo usa. |
| `workspaces` | não | Opções de um pacote do monorepo, pela pasta dele: `{ "packages/api": { "entries": { "production": ["src/main.ts"] }, "ignore": ["src/gen/**"], "dependencies": { "ignore": ["pg-native"] } } }`. Os caminhos são relativos à pasta, e as dependências ignoradas valem só naquele pacote. Uma pasta que não é pacote do repositório é erro. Veja [Monorepos](monorepos.md). |
| `baseline` | não | Arquivo de baseline, relativo à raiz. Veja [CI e código legado](ci.md#adotando-num-código-legado). |

Caminhos e globs são relativos à raiz; num glob, `*` não atravessa `/` e `**` atravessa. Um
padrão com `!` na frente tira arquivos dos que os outros casam, em `entries` e em `ignore`
(`["src/**/*.ts", "!src/gen/**"]`). Cada outra entrada precisa casar com pelo menos um arquivo-fonte (`.js`, `.cjs`, `.mjs`, `.jsx`, `.ts`, `.cts`,
`.mts` ou `.tsx`).

Uma opção só entra no arquivo quando alguma funcionalidade precisa dela. Uma chave desconhecida é
erro, para que um erro de digitação não passe em silêncio.

## Os `scripts` do `package.json`

### Os arquivos que eles rodam

O arquivo que um script roda com `node`, `tsx`, `ts-node`, `bun`, `nodemon`, `babel-node`,
`vite-node` ou `jiti`, ou direto pelo caminho (`scripts/build.ts`, pela linha `#!` dele), é uma
entrada, sem listá-lo no `sugomi.json`:

```json
{
  "scripts": {
    "start": "NODE_ENV=production node --env-file .env -r ./src/tracing.js src/server.js",
    "dev": "tsx watch ./src/server.ts",
    "seed": "cross-env SIZE=3 ts-node src/seed",
    "gen": "pnpm --filter @app/tools exec tsx src/gen.ts",
    "test:e2e": "node --test e2e/run.js"
  }
}
```

- O arquivo é o primeiro argumento que é um arquivo-fonte do projeto, com ou sem extensão; os
  argumentos seguintes são do programa. Os arquivos carregados com `-r`/`--import ./x` também
  contam.
- Os scripts cujo nome começa com `test` rodam código de teste; os outros, código de produção.
- `npx`, `pnpm exec`, `yarn`, `cross-env`, `env` e `dotenv --` são atravessados. `pnpm --filter
  <pacote>`, `npm -w <pacote>` e `yarn workspace <pacote>` rodam o arquivo no diretório daquele
  pacote do monorepo.
- `node -e` e `node -p` não rodam arquivo.

### Os pacotes que eles usam

Os `scripts` também usam pacotes, e o prunr os lê:

- o binário de cada comando (`jest`, `tsc`, `npx nodemon`, `cross-env NODE_ENV=test jest`,
  `dotenv -- jest`) conta como uso do pacote que o declara no campo `bin` (lido em
  `node_modules`; sem ele, vale o nome do pacote);
- `node -r dotenv/config` ou `--import tsx` conta como uso do pacote carregado;
- um caminho dentro de `node_modules` (`node node_modules/jest/bin/jest.js`) conta como uso do
  pacote dele.

Um pacote usado por script não é `unused-dependency` nem `misplaced-dependency`, e um binário sem
pacote declarado (`docker`, `git`) não é `missing-dependency`.

## Códigos de saída

| Código | Significado |
|---|---|
| `0` | Nenhum achado, ou só avisos. |
| `1` | Há achados novos, ou entradas obsoletas no baseline. |
| `2` | O comando não pôde rodar: `sugomi.json` ausente ou inválido, `package.json` inválido ou argumento desconhecido. Um arquivo com erro de sintaxe não impede o check (veja `unparsed-file` em [Achados](checks.md)). |
