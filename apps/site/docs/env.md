# Environment variables

**`sugomi env` keeps your `.env.example` honest.** It reads every `process.env` and `import.meta.env` in
your JavaScript and TypeScript, and tells you which variables the code reads that `.env.example`
does not document, and which ones it documents that nothing reads anymore. Every finding has its
`file:line`.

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

(That is the output for the project in
[`tests/fixtures/commonjs-api/`](https://github.com/sugomi-dev/sugomi-js/tree/main/crates/envdrift/tests/fixtures/commonjs-api/).)

- **Zero config:** run it at the root of the project. It reads `.env.example`, `.env.sample` or
  `.env.template`, and every source file but `node_modules` and what `.gitignore` leaves out.
- **Monorepos too:** each file is checked against the closest example above it, so
  `apps/web/.env.example` documents `apps/web/` and the root one documents the rest.
- **Reads code, not text:** it parses each file (with [oxc](https://oxc.rs)), so a local
  variable named `process`, a comment or a string is not a read, and an alias is followed.
- **CommonJS and ESM alike**, TypeScript included.
- **Fast:** one Rust binary, files parsed in parallel.
- **Built for CI:** annotations on the pull request, JSON for scripts, and an exit code that fails
  the build.

## What it reads

```js
process.env.DATABASE_URL
process.env['API_KEY']
const { PORT, HOST = 'localhost', ...rest } = process.env   // and rest.X
const env = process.env; env.SMTP_HOST                       // any alias, any depth
const { env } = process                                      // or require('node:process')
import { env } from 'node:process'                           // or import process from 'process'
'FLAG' in process.env
import.meta.env.VITE_API_URL                                  // Vite and the frameworks on it
```

A name only known at runtime, like `process.env[name]` or
``process.env[`FEATURE_${name}`]``, cannot be checked: sugomi reports it as **unresolvable**,
with where it is, instead of skipping it.

What is not a read:

- writing a variable (`process.env.X = '1'`, `delete process.env.X`), as tests do;
- calling a method of the object (`process.env.hasOwnProperty('X')`), and passing the whole of it
  (`spawn(cmd, { env: process.env })`);
- a parameter or a variable that is named `process` but is not the global.

## What it reports

- **Missing:** read by the code, not documented. Each read is listed.
  `NODE_ENV`, and Vite's `import.meta.env.MODE`, `DEV`, `PROD`, `SSR` and `BASE_URL`, are set by
  the tools, and `PATH`, `HOME`, `USER`, `USERNAME`, `USERPROFILE`, `SHELL`, `PWD`, `TMPDIR`,
  `TEMP`, `TMP`, `HOSTNAME`, `LANG`, `TERM` and `CI` by the operating system, a shell or a CI
  runner, so they need no documentation. Others that a tool or the platform sets list in the
  `env` section of `sugomi.json`, and are then neither missing nor orphans:

  ```json
  { "env": { "ignore": ["GITHUB_TOKEN", "K_SERVICE"] } }
  ```
- **Orphans:** documented, read by nothing. A variable is in use, and no orphan, when:
  - the code names it as an object key or a string, as a schema that validates `process.env`
    as a whole does (`z.object({ PORT: z.coerce.number() }).parse(process.env)`, envalid,
    t3-env);
  - a file other than code names it, like a `docker-compose.yml`, a `Dockerfile` or a CI
    workflow. The other `.env*` files, Markdown and lockfiles do not count.
- **Unresolvable:** a read whose name is only known at runtime. It is a warning: it does not fail
  the check.

In `.env.example`, a commented assignment documents an optional variable:

```sh
DATABASE_URL=postgres://localhost:5432/app
export PORT=3000
# SENTRY_DSN=        documented: optional
# Set it to debug    not a variable
```

## Usage

```sh
npx sugomi env                    # in the root of the project
npx sugomi env --example config/.env.defaults   # one file for the whole project
npx sugomi env --json             # for scripts
npx sugomi env --github           # GitHub Actions annotations
```

| Exit code | Meaning |
| --- | --- |
| 0 | No drift (unresolvable reads alone do not fail) |
| 1 | A variable is missing or orphan |
| 2 | An error: no example file, or a wrong argument |

Colors are on in a terminal and off when the output is piped or `NO_COLOR` is set. A file that
does not parse is skipped, with a warning on stderr.

## In CI

```yaml
- uses: actions/checkout@v4
- uses: sugomi-dev/sugomi-js/envdrift@v0
```

Each missing variable is an error on the line that reads it, each orphan a warning on its line of
`.env.example`, right in the diff of the pull request. The inputs:

| Input | Default | |
| --- | --- | --- |
| `working-directory` | `.` | The root of the project |
| `example` | | The file that documents the variables, if not the default |
| `version` | `latest` | The version of `sugomi` to run |

## What it leaves out, for now

- The scripts of `.vue`, `.svelte` and `.astro` files are not read yet.
- `Bun.env` and `Deno.env.get()` are not read yet.
