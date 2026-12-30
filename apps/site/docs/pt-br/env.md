# Variáveis de ambiente

**O `sugomi env` mantém o seu `.env.example` honesto.** Ele lê cada `process.env` e `import.meta.env` do seu JavaScript e TypeScript, e diz quais variáveis o código lê e o `.env.example` não documenta, e quais ele documenta e nada mais lê. Cada achado vem com `arquivo:linha`.

```console
$ npx sugomi env
Missing from .env.example: read by the code, not documented
  DB_POOL_SIZE    src/db.js:3:23
  SMTP_PASS       src/mailer.js:7:38
  SMTP_USER       src/mailer.js:7:17

Orphans in .env.example: documented, read by nothing
  SENTRY_DSN      .env.example:13
  LEGACY_API_KEY  .env.example:16

Unresolvable: a name only known at runtime
  src/features.js:2:10  process.env[`FEATURE_${name}`]

3 missing, 2 orphans, 1 unresolvable
```

(É a saída do projeto em [`tests/fixtures/commonjs-api/`](https://github.com/sugomi-dev/sugomi-js/tree/main/crates/envdrift/tests/fixtures/commonjs-api/).)

- **Sem configuração:** rode na raiz do projeto. Ele lê o `.env.example`, o `.env.sample` ou o `.env.template`, e todos os arquivos-fonte, menos `node_modules` e o que o `.gitignore` deixa de fora.
- **Monorepos também:** cada arquivo é checado contra o exemplo mais próximo acima dele: `apps/web/.env.example` documenta `apps/web/`, e o da raiz documenta o resto.
- **Lê código, não texto:** ele faz o parse de cada arquivo (com o [oxc](https://oxc.rs)), então uma variável local chamada `process`, um comentário ou uma string não são uma leitura, e um alias é seguido.
- **CommonJS e ESM por igual**, TypeScript incluído.
- **Rápido:** um binário em Rust, com os arquivos lidos em paralelo.
- **Feito para o CI:** anotações no pull request, JSON para scripts, e um código de saída que falha o build.

## O que ele lê

```js
process.env.DATABASE_URL
process.env['API_KEY']
const { PORT, HOST = 'localhost', ...rest } = process.env   // e rest.X
const env = process.env; env.SMTP_HOST                       // qualquer alias, em qualquer profundidade
const { env } = process                                      // ou require('node:process')
import { env } from 'node:process'                           // ou import process from 'process'
'FLAG' in process.env
import.meta.env.VITE_API_URL                                  // o Vite e os frameworks sobre ele
```

Um nome que só se conhece em execução, como `process.env[name]` ou ``process.env[`FEATURE_${name}`]``, não pode ser checado: o sugomi o reporta como **unresolvable**, com o lugar, em vez de pular.

Não são uma leitura:

- escrever uma variável (`process.env.X = '1'`, `delete process.env.X`), como fazem os testes;
- chamar um método do objeto (`process.env.hasOwnProperty('X')`), e passá-lo inteiro (`spawn(cmd, { env: process.env })`);
- um parâmetro ou uma variável que se chama `process` mas não é o global.

## O que ele reporta

- **Missing:** lida pelo código, não documentada. Cada leitura é listada. Algumas não precisam de documentação, porque outro programa as define: `NODE_ENV` e, do Vite, `import.meta.env.MODE`, `DEV`, `PROD`, `SSR` e `BASE_URL`, pelas ferramentas; `PATH`, `HOME`, `USER`, `USERNAME`, `USERPROFILE`, `SHELL`, `PWD`, `TMPDIR`, `TEMP`, `TMP`, `HOSTNAME`, `LANG`, `TERM` e `CI`, pelo sistema operacional, por um shell ou por um runner de CI. Liste outras que uma ferramenta ou a plataforma define na seção `env` do `sugomi.json`, e elas não serão nem missing nem órfãs:

  ```json
  { "env": { "ignore": ["GITHUB_TOKEN", "K_SERVICE"] } }
  ```
- **Orphans:** documentada, lida por nada. Uma variável está em uso, e não é órfã, quando:
  - o código a nomeia como chave de um objeto ou numa string, como faz um schema que valida o `process.env` inteiro (`z.object({ PORT: z.coerce.number() }).parse(process.env)`, envalid, t3-env);
  - um arquivo que não é código a nomeia, como um `docker-compose.yml`, um `Dockerfile` ou um workflow de CI. Os outros arquivos `.env*`, Markdown e lockfiles não contam.
- **Unresolvable:** uma leitura cujo nome só se conhece em execução. É um aviso: não falha a checagem.

No `.env.example`, uma atribuição comentada documenta uma variável opcional:

```sh
DATABASE_URL=postgres://localhost:5432/app
export PORT=3000
# SENTRY_DSN=        documentada: opcional
# Set it to debug    não é uma variável
```

## Uso

```sh
npx sugomi env                    # na raiz do projeto
npx sugomi env --example config/.env.defaults   # um arquivo para o projeto inteiro
npx sugomi env --json             # para scripts
npx sugomi env --github           # anotações do GitHub Actions
```

| Código de saída | Significado |
| --- | --- |
| 0 | Nada fora do lugar (só leituras unresolvable não falham) |
| 1 | Uma variável está missing ou órfã |
| 2 | Um erro: nenhum arquivo de exemplo, ou um argumento errado |

As cores ficam ligadas num terminal e desligadas quando a saída vai para um pipe ou `NO_COLOR` está definida. Um arquivo com erro de sintaxe é pulado, com um aviso na saída de erro.

## No CI

```yaml
- uses: actions/checkout@v4
- uses: sugomi-dev/sugomi-js/envdrift@v0
```

Cada variável missing é um erro na linha que a lê, e cada órfã, um aviso na linha dela no `.env.example`, direto no diff do pull request. Os inputs:

| Input | Padrão | |
| --- | --- | --- |
| `working-directory` | `.` | A raiz do projeto |
| `example` | | O arquivo que documenta as variáveis, se não for o padrão |
| `version` | `latest` | A versão do `sugomi` a rodar |

## O que fica de fora, por enquanto

- Os scripts de arquivos `.vue`, `.svelte` e `.astro` ainda não são lidos.
- `Bun.env` e `Deno.env.get()` ainda não são lidos.
