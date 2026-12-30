<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="../../assets/brand/logo-dark.svg">
    <img src="../../assets/brand/logo.svg" alt="prunr" width="360">
  </picture>
</p>

<p align="center">
  Detector de código morto para Node.js, com CommonJS como cidadão de primeira classe.
</p>

<p align="center">
  <a href="https://www.npmjs.com/package/sugomi"><img src="https://img.shields.io/npm/v/sugomi" alt="npm"></a>
  <a href="../../LICENSE"><img src="https://img.shields.io/npm/l/sugomi" alt="licença MIT"></a>
</p>

<p align="center">
  <a href="https://github.com/sugomi-dev/sugomi-js/blob/main/crates/prunr/README.md"><img src="https://img.shields.io/badge/lang-English-blue" alt="Read in English"></a>
  <a href="https://github.com/sugomi-dev/sugomi-js/blob/main/crates/prunr/README.pt-BR.md"><img src="https://img.shields.io/badge/lang-Portugu%C3%AAs%20(BR)-green" alt="Leia em português"></a>
</p>

---

O prunr monta um grafo de módulos a partir dos pontos de entrada do projeto e encontra o que
nada usa: arquivos, exports, imports e dependências. No mesmo grafo, ele aponta dependências não
declaradas, imports circulares e `require` que não dá para seguir.

É um binário em Rust, um arquivo de configuração e um comando, no lugar da combinação de
depcheck + madge + scripts próprios.

O prunr vem como `sugomi dead`, um comando do [sugomi](../../README.pt-BR.md): o binário único
das ferramentas sugomi, no pacote npm `sugomi`. Antes era o pacote `@prunr/prunr` e o comando
`prunr`; as opções e o `sugomi.json` são os mesmos.

- **CommonJS de verdade:** `module.exports`, `exports.x`, desestruturação de `require`, métodos
  estáticos e `require` com caminho montado (`` require(`./handlers/${nome}`) ``).
- **ESM e TypeScript no mesmo grafo**, com `paths` do `tsconfig.json` e interop CJS/ESM como no
  Node.
- **Entende o seu stack** sem configuração: Jest, Vitest, Mocha, `node --test`, tap, AVA,
  Playwright, Cypress, Storybook, Vite, React, Next.js, NestJS, Nuxt, SvelteKit, Astro, React
  Router/Remix, VitePress, Angular, TypeScript (`tsconfig`), arquivos
  `.vue`/`.svelte`/`.astro`/`.mdx`, ESLint, Biome, oxlint, Prettier, Babel, commitlint, husky,
  lefthook, lint-staged, Tailwind, Prisma, tsup, Rollup, webpack, Rspack, Rsbuild, Wrangler,
  Drizzle Kit, PostCSS, Stryker, c8, TypeDoc, changesets, semantic-release, release-it, Knex,
  Sequelize CLI, TypeORM, PM2, nodemon, Serverless, GraphQL Code Generator, Docusaurus, Gatsby,
  Eleventy, Electron, electron-builder, Expo, Sentry e monorepos (npm, yarn, pnpm, bun, lerna,
  rush, nx, turbo).
- **Conserta sozinho:** `sugomi dead fix` apaga o que está morto e limpa o `package.json`.
- **Feito para CI:** anotações no diff do PR, só os achados novos com `--since`, e um baseline
  para adotar em código legado.

## Início rápido

```sh
npm i -D sugomi   # ou pnpm add -D / yarn add -D / bun add -d
npx sugomi dead init          # cria um sugomi.json a partir do package.json
npx sugomi dead
```

```console
$ npx sugomi dead
unused-file           src/legacy-report.js
unused-export         src/invoices.js: cancelInvoice
unused-export         src/money.js: Money.fromCents
unused-export         src/money.js: Money.invoiceFor
unused-dependency     left-pad
missing-dependency    src/index.js: dotenv
circular-import       src/invoices.js -> src/money.js -> src/invoices.js
unresolved-require    src/index.js: require(process.env.PLUGIN) (warning)

errors: 7, warnings: 1
```

(É a saída do projeto em [`tests/fixtures/example/`](tests/fixtures/example/).)

O pacote baixa só o binário da sua plataforma (Linux x64/arm64, macOS x64/arm64, Windows x64),
sem script de instalação. Os binários também estão em cada
[release](https://github.com/sugomi-dev/sugomi-js/releases), com `.sha256`.

## Configuração

O `sugomi.json` diz por onde o programa começa. Tudo o que essas entradas alcançam está vivo; o
que só os testes alcançam está morto em produção.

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

Os arquivos que os `scripts` do `package.json` rodam (`node src/server.js`, `tsx watch
src/index.ts`) já são entradas, e com Jest, Vitest, Vite, Next.js ou NestJS boa parte do resto o
prunr acha sozinho. Todas as opções estão
em [Configuração](https://sugomi-js.sugomi.dev/docs/pt-br/dead/configuration).

## Comandos

| Comando | O que faz |
|---|---|
| `sugomi dead` | Lista os achados. `--json` para máquinas, `--github` para anotações no PR, `--sarif` para code scanning, `--codeclimate` para o Code Quality do GitLab, `--markdown` para um comentário de PR, `--since <ref>` para só o que é novo, `--production` para só o que vai para produção, `--strict` para também cobrar de cada pacote de um monorepo as próprias dependências, `--include`/`--exclude <tipos>` para escolher os tipos de achado, `--workspace <pasta>` para um pacote de um monorepo, `--summary` para a contagem por tipo e por pacote. |
| `sugomi dead fix` | Remove o código morto e as dependências sem uso. `--dry-run` mostra sem mudar nada; `--format` roda o Biome ou o Prettier do projeto no que mudou; `--test-only` remove também o que só os testes usam e lista os imports de teste que quebram; `--include`/`--exclude <tipos>` como no `check`. |
| `sugomi dead why <alvo>` | Explica um arquivo (a cadeia de imports desde uma entrada), um `arquivo:export` (quem o usa) ou um pacote (os arquivos, scripts e ferramentas que precisam dele). |
| `sugomi dead init` | Cria um `sugomi.json` a partir do `package.json`, e da config do Knip quando houver uma. |
| `sugomi dead baseline` | Grava os achados atuais, para adotar o prunr sem consertar tudo de uma vez. |
| `sugomi dead lsp` | Um language server por stdio: os achados viram diagnósticos no editor, com correções rápidas e o `sugomi dead why` ao passar o mouse. |
| `sugomi schema` | Imprime o JSON Schema do `sugomi.json`, com a seção de cada comando. |

O `check` sai com `0` sem achados (ou só com avisos), `1` com achados e `2` quando não consegue
rodar.

## O que ele encontra

| Achado | Quando |
|---|---|
| `unused-file` | Nenhuma entrada de produção alcança o arquivo. |
| `unused-export` | Nenhum código de produção usa o export. |
| `unused-type` | Nenhum código de produção usa o tipo ou a interface exportada. |
| `unused-enum-member` | Nenhum código de produção lê o membro de um enum exportado. |
| `unused-class-member` | Nenhum código de produção chama o método de uma classe exportada, numa aplicação. |
| `duplicate-export` | O mesmo binding é exportado com mais de um nome. |
| `unused-import` | Um `require` ou `import` traz um nome que o arquivo nunca usa. |
| `unused-dependency` | Nada importa o pacote e nenhum script o roda. |
| `misplaced-dependency` | O pacote está em `dependencies`, mas só os testes o usam. |
| `missing-dependency` | O código importa um pacote que o `package.json` não declara. |
| `missing-binary` | Um script roda o binário de um pacote que o `package.json` não declara. |
| `unused-catalog-entry` | Um catálogo do `pnpm-workspace.yaml` tem um pacote que nenhum `package.json` pega. |
| `optional-peer-import` | Aviso: código de produção importa um pacote declarado só como peer opcional. |
| `circular-import` | Há um ciclo de imports. |
| `unused-ignore` | Um comentário `sugomi-ignore` que não ignora mais nada. |
| `unresolved-require` | Aviso: um `require` que não dá para seguir. |
| `unparsed-file` | Aviso: um arquivo que o grafo alcança não faz parse, então o que ele usa é desconhecido. |

Quando o único uso vem dos testes, o achado diz `(only tests use it)`. Os detalhes de cada um
estão em [Achados](https://sugomi-js.sugomi.dev/docs/pt-br/dead/checks).

## No CI

```yaml
- uses: actions/checkout@v4
  with:
    fetch-depth: 0
- run: npm ci
- run: npx sugomi dead --github --since origin/${{ github.base_ref }}
```

Cada achado novo vira uma anotação na linha certa do diff. Para um código legado, comece com
`sugomi dead baseline`: o que já existe não falha, e o que surgir depois falha. Veja
[CI e código legado](https://sugomi-js.sugomi.dev/docs/pt-br/dead/ci).

## Guia

- [Configuração](https://sugomi-js.sugomi.dev/docs/pt-br/dead/configuration): o `sugomi.json` e os `scripts` do `package.json`.
- [Achados](https://sugomi-js.sugomi.dev/docs/pt-br/dead/checks): o que cada um significa, ESM e TypeScript, `require` dinâmico.
- [`sugomi dead fix`](https://sugomi-js.sugomi.dev/docs/pt-br/dead/fix): o que ele remove e o que deixa para você.
- [Frameworks e ferramentas](https://sugomi-js.sugomi.dev/docs/pt-br/dead/frameworks): test runners, frameworks, componentes de
  arquivo único e as configurações de ferramentas que o prunr lê.
- [Monorepos](https://sugomi-js.sugomi.dev/docs/pt-br/dead/monorepos): como os pacotes são encontrados e checados.
- [Ignorar no código](https://sugomi-js.sugomi.dev/docs/pt-br/dead/ignore): exports públicos de propósito.
- [CI e código legado](https://sugomi-js.sugomi.dev/docs/pt-br/dead/ci): anotações, `--since` e baseline.
- [Editores](https://sugomi-js.sugomi.dev/docs/pt-br/dead/editors): o `sugomi dead lsp` no VS Code, no Neovim, no Helix e em outros editores.
- [prunr e Knip em números](https://sugomi-js.sugomi.dev/docs/pt-br/dead/prunr-vs-knip): tempo e achados nos mesmos 100 projetos
  open source.

## O que fica de fora

- **Variáveis e membros privados sem uso dentro de um arquivo** são trabalho de linter. Ligue
  `noUnusedVariables` e `noUnusedPrivateClassMembers` no [Biome](https://biomejs.dev/): junto com
  o `unused-import` do prunr, elas cobrem o que o `noUnusedLocals` do `tsc` pega.
- **Formatação, estilo e tipos:** use Biome e `tsc --noEmit`.
- **Dependências citadas só na configuração de uma ferramenta que o prunr não conhece** aparecem
  como `unused-dependency`. Liste-as em `dependencies.ignore`.

O que vem depois está no [roadmap](../../docs/roadmap/).

## Por que o prunr, e não o Knip ou outras ferramentas

O [Knip](https://knip.dev) é a referência para ESM e TypeScript, e ferramentas como o
`ts-prune` e o `unimported` foram arquivadas recomendando ele. O prunr existe para o caso que o
Knip trata como secundário: **código Node.js em CommonJS**, sozinho ou misturado com ESM.

**CommonJS escrito como ele é escrito de verdade.** O Knip pede que o código siga uma convenção
para entender os exports: pelo [guia de CommonJS dele](https://knip.dev/guides/working-with-commonjs),
só `module.exports.x =` e um objeto com chaves curtas (`{ a, b }`) são exports nomeados;
qualquer outro objeto em `module.exports` vira um único export default, e importar o módulo
inteiro faz todos os exports nomeados aparecerem como sem uso. O prunr lê o código existente,
sem pedir que ele mude:

```js
// invoices.js
module.exports = {
  total,
  cancel: () => {},
  format(value) { return value; },
};

// index.js
const invoices = require("./invoices");
invoices.format(invoices.total());
const handler = require(`./handlers/${name}`);
```

O prunr reporta só `cancel`: lê cada chave do objeto, segue o uso por `invoices.x`, e o
`require` montado em tempo de execução mantém vivos os arquivos de `handlers/`. Na dúvida (o
módulo passado adiante, uma chave computada), ele considera tudo usado: é melhor deixar passar
um export morto do que mandar apagar um vivo.

Não é um caso teórico. O prunr nasceu num projeto Node.js de produção, todo em CommonJS, que
adotou o Knip, ajustou os entry points, apagou o que ele apontou, e acabou removendo a ferramenta
por excesso de falsos positivos. No mesmo projeto, o prunr apontou 26 problemas reais (arquivos e
exports mortos, dependências sem uso e um encerramento de fila que nunca era chamado), todos
resolvidos, e hoje roda no CI sem achados pendentes.

**Uma ferramenta no lugar de várias.** Arquivos, exports, imports e dependências sem uso,
dependências não declaradas ou no lugar errado e imports circulares saem do mesmo grafo, num
comando. É o trabalho que costuma ficar dividido entre `depcheck`, `madge`, `unimported` e
scripts próprios.

**Rápido e sem executar nada.** É um binário nativo, em Rust, que lê e resolve os arquivos em
paralelo; o pacote npm só baixa o binário da sua plataforma, sem script de instalação. Num
monorepo de 13 mil arquivos, o check leva 0,6 s. As configurações das ferramentas (Jest,
Vitest, Playwright, Vite...) são lidas como texto, nunca executadas.

**Feito para adotar num código que já existe.** Baseline para não ter que resolver tudo de uma
vez, `--since` e anotações no diff para barrar só o que é novo no PR, e um `sugomi dead fix` que apaga
o código morto e limpa o `package.json`.

**Quando o Knip é a melhor escolha.** Num projeto só em ESM e TypeScript, o Knip tem mais tempo
de estrada e executa as configurações, então vê o que uma configuração monta com código. O prunr
cobre todas as ferramentas para as quais o Knip tem plugin, lendo as configurações sem
executá-las. O prunr vale a pena quando há CommonJS no meio, ou quando a velocidade e uma
ferramenta só pesam mais.

## Contribuindo

O prunr é feito com TDD e 100% de cobertura de testes. Veja [CONTRIBUTING.md](../../CONTRIBUTING.md).

## Licença

[MIT](../../LICENSE)
