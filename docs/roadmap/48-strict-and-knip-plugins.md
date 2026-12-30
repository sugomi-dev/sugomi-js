# 48. `--strict` e os plugins do Knip

## Objetivo

Fechar as duas lacunas que a [comparação com o Knip](../../apps/site/docs/pt-br/dead/prunr-vs-knip.md) ainda listava:
o modo estrito e os plugins. Depois deste item, o que o Knip tem a mais é o relatório de exports
em namespaces e o que só aparece executando uma configuração.

## Feito

### `prunr check --strict`

Como o `--strict` do Knip: implica o `--production` e checa cada pacote do repositório como ele
fica instalado sozinho ([Monorepos](../../apps/site/docs/pt-br/dead/monorepos.md#modo-estrito)).

- O código de produção de um pacote precisa que o próprio pacote declare o que importa; o que a
  raiz declara deixa de valer.
- O que um pacote publicado entrega (o que o `main`, o `exports` e o `bin` alcançam) precisa das
  `dependencies` ou das peer dependencies. Um peer que também está em `devDependencies` vale;
  scripts de build e outro código que o pacote não entrega continuam podendo usar
  `devDependencies`; um import só de tipos pode, a não ser que um `.d.ts` publicado o tenha.
- As dependências da raiz servem só aos arquivos da raiz.
- Uma peer dependency obrigatória que nada usa é `unused-dependency`.

No corpus, sem a flag a saída não mudou. Com ela, nos monorepos: tRPC +2, jest +1, Nest +4,
TanStack Query 0 e Vite +155. Os do Vite são o código publicado importando `devDependencies` que
ele empacota no build, o que o `--strict` do Knip também aponta; os do Nest, o `packages/core`
importando tipos de `@standard-schema/spec`, que só a raiz declara. Os dois falsos positivos que
apareceram no caminho (um peer também em `devDependencies` e os scripts de build do `www` do tRPC)
viraram casos da fixture `strict-mode`.

### Os plugins

O Knip tem 223 plugins; o prunr tinha os de 62 deles. Os outros 161 entraram, em seis grupos, cada
um com fixtures e a saída esperada ([Frameworks](../../apps/site/docs/pt-br/dead/frameworks.md)):

- wrappers de comando, executores de tarefas, CI e hooks de git: `env-cmd`, `dotenv`,
  `start-server-and-test`, `tsx --test`, `bun test`, wireit, moon, Taskfile, mise, pnpm e yarn,
  GitHub Actions, Travis, Railway, simple-git-hooks, e os comandos que o `execa`, o `nano-spawn` e
  o `zx` rodam do código;
- test runners, linters e checagens do repositório: Cucumber, Jasmine, Karma, nyc, WebdriverIO,
  Playwright CT, Web Test Runner, MSW, Stylelint, markdownlint, remark, textlint, CSpell, xo,
  Danger, dependency-cruiser, size-limit, Commitizen e outros;
- bundlers e geradores de código: esbuild, Parcel, Rolldown, tsdown, unbuild, SWC, UnoCSS, Panda,
  Relay, Buf, orval, openapi-ts, Lingui e outros;
- o ecossistema do Vite e do Vue e outros frameworks web: os plugins do Vite (páginas, layouts,
  PWA, ícones, Laravel, Solid), os `unplugin-vue-*` e o auto-import, Quasar, Qwik, Vike, Nitro,
  WXT, Marko, Lit, FAST, Catalyst, Stencil, Ember e o `@sveltejs/package`;
- plataformas e serviços: AWS CDK, SST, Firebase, Netlify, Vercel, Convex, Hardhat, MikroORM,
  oclif, Payload, Sanity, Mastra, MCP, Temporal, Trigger.dev, Raycast, Tauri, Capacitor e outros;
- React, mobile e sites de documentação: next-intl, MDX do Next, Expo Router, React Native,
  Metro, React Email, Remotion, TanStack Router, Fumadocs, Rspress, Electron Forge,
  electron-vite, Starlight e as integrações do Astro.

Alguns leem menos que no Knip, porque o resto só aparece executando a configuração ou pede um
compilador (a lista está na [comparação](../../apps/site/docs/pt-br/dead/prunr-vs-knip.md#plugins)).

Os comandos dos workflows do GitHub, do Travis e do Railway passaram a ser lidos como scripts,
o que revoga a decisão de não ler arquivos de CI (abaixo, em [README](README.md)).

No corpus, os plugins tiraram 722 achados e acrescentaram 90. Os acrescentados são, quase todos,
achados mais finos em arquivos que antes saíam inteiros como `unused-file` e agora são alcançados
(por um workflow, um hook ou um `start-server-and-test`). Dois erros antigos apareceram e viraram
teste e correção: um `.mdx` não recebia os `paths` do `tsconfig.json` (o Fumadocs passou a
alcançar o conteúdo do site do zod), e um JSONC com vírgula antes do `}` não era lido (o
`wrangler.jsonc` de um exemplo do tRPC perdia o `main`). O tempo do corpus não mudou.

## Critérios de aceite

- [x] `prunr check --strict` aponta o que cada pacote precisaria declarar instalado sozinho, e
  sem a flag a saída do corpus não muda.
- [x] Cada plugin do Knip tem um equivalente no prunr, com fixture.
- [x] Cada achado novo no corpus foi conferido, e cada falso positivo virou teste e correção.
