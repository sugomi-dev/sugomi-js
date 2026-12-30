# Frameworks

Each framework turns itself on when its package is declared in `package.json`. prunr reads the
configs without executing them.

## Jest and Vitest

When `jest` or `vitest` is declared, prunr reads the runner's config (`jest.config.*`, the `jest`
key of `package.json`, `vitest.config.*` or `vite.config.*`):

- **Test files:** those of `testMatch` (Jest) or `test.include` (Vitest), or each runner's
  defaults when the option is not there, plus Jest's `__mocks__` folders. They add up to
  `entries.test`.
- **Configs passed by a script:** `jest --config jest.e2e.config.js` (or `-c`, also with
  `node node_modules/jest/bin/jest.js`) is read like the others.
- **Loaded files:** the config itself and the files of `setupFiles`, `setupFilesAfterEnv`,
  `globalSetup` and `globalTeardown` (Jest) or `test.setupFiles` and `test.globalSetup` (Vitest)
  are test code.
- **Packages named as text** (`preset`, `testEnvironment`, `transform`, `reporters`,
  `snapshotSerializers`, `watchPlugins`; in Vitest, `test.environment`, `test.reporters` and
  `test.coverage.provider`) count as a test use: they are not `unused-dependency` and, if they
  are in `dependencies`, they are `misplaced-dependency`. A script that runs `vitest --coverage`
  uses `@vitest/coverage-v8`, the default provider, when no config read names another.

- **Names Jest resolves on its own:** the `moduleNameMapper` (`"^@/(.*)$": "<rootDir>/src/$1"`,
  `"\\.css$": "identity-obj-proxy"`) and the files of the `__mocks__` folders, whose name becomes
  the module's (`require("createRuntime")` lands on `__mocks__/createRuntime.js`; the mock of a
  declared package still belongs to the package).

Only literal values are read. A config built at runtime (a function, an imported variable) falls
back to the runner's defaults; cover the rest with `entries.test`. `testRegex` is not read.

### Configs built by a function

prunr reads configs without executing them. A config built at runtime (a function that returns
the Vitest projects, a `defineConfig(() => ...)`) cannot be read, but the files it loads are still
written in it as text: each relative path (`"./packages/kit/setup.ts"`), or path inside a package
of the repository (`"@app/kit/setup.ts"`), in a config a plugin recognizes, or in a file it
imports directly, that points to a project file counts as test code the tool loads; a path inside
a package also counts as a use of the package. Only there: in the rest of the code, a string that
looks like a path does not prove a use.

## Mocha

With `mocha` declared, prunr reads the Mocha config (`.mocharc.js`, `.cjs`, `.yaml`, `.yml`,
`.jsonc` or `.json`, the `mocha` key of `package.json`, or the one a script passes with
`--config`) and the command line of each script that runs `mocha`:

- **Test files:** the config's `spec` and the paths (folders, files, globs) the script passes;
  with none, Mocha's default (`test/*`, or `test/**` with `recursive`).
- **Loaded first:** `require` and `file` (also `-r`/`--require` and `--file` in the script) are
  test code when they are project files, and a test use when they are packages
  (`ts-node/register`, `should`).
- **Reporters** that do not ship with Mocha count as a test use.

Arguments a script passes on to another (`npm run unit -- --config x`) count as belonging to the
script that runs Mocha, and in Mocha's own repository the `bin` file (`node bin/mocha.js`) is
`mocha`. The same goes for the runners below.

## `node --test`, tap, AVA, lab and borp

A script that runs `node --test`, `tap`, `ava`, `lab` or `borp` (the last four when the package is
declared) runs the paths it passes as tests: folders, files and globs. With none, each runner's
defaults apply (in `node --test`, `*.test.*`, `*-test.*`, `test.*` and `test/**`, among others).
An argument only counts as a path if it exists or has a glob, so the value of a flag
(`--import tsx`) does not hide the defaults. lab's `-a` (the assertion library) counts as a use.

### Vitest with `projects`

The items of `test.projects` are read too: a config file, a folder (or a glob of folders,
`packages/*`) with its `vitest.config.*` or `vite.config.*`, or a project written in the list
itself (`{ test: { include: [...] } }`). The globs and setup files of each project are relative
to the folder of its config, and `include` starts from `test.dir` when it exists.

## Playwright

With `@playwright/test` declared, prunr reads `playwright.config.*` (or the one a script passes
with `-c`/`--config`):

- **Test files:** everything in `testDir` (helpers, fixtures, mock servers), plus the files of
  `testMatch` (by default, `*.spec.*` and `*.test.*`), also those of each item of `projects`.
- **Loaded files:** `globalSetup` and `globalTeardown`.
- **Reporters** that do not ship with Playwright count as a test use.
- **`webServer.command`** is read as a test script: the file it runs is test code and the binary
  counts as a use (see [Configuration](configuration.md#the-scripts-of-packagejson)).

## Drizzle Kit

With `drizzle-kit` declared, `drizzle.config.*` (or the one a script passes with `--config`) is
tool code, and the `schema` files (a file, a folder or a glob) are production entries: the
migrations are generated from them.

## PostCSS

With `postcss` declared, or with a `postcss.config.*` or `.postcssrc*` in the project (Next.js and
Vite load the config without the project declaring `postcss`), the plugins the config names
(`"@tailwindcss/postcss": {}`, `["autoprefixer"]`) and the `parser`, `syntax` and `stringifier`
count as a production use: the config runs in the build, and these dependencies often sit in
`dependencies`.

## Vite

With `vite` declared, the production entries are the `<script type="module" src="...">` of the
project's `.html` pages (`index.html`, and the others of a multi-page app), without listing them
in `sugomi.json`. A `src` that starts with `/` starts from the `root` of `vite.config.*`; a
relative one, from the page's folder. Scripts from another host and scripts without `src` are
left out.

The JS and TS files `vite.config.*` gives the build are production entries too:
`build.rollupOptions.input`, `build.rolldownOptions.input` and `build.lib.entry`. The config can be
an object or a function that returns it (`defineConfig(({ mode }) => ({ ... }))`).

`vite.config.*` is tool code: the plugins it imports (`@vitejs/plugin-react`...) count as used
development dependencies.

An import that starts with `/` (`import logo from "/vite.svg"`) is looked up the way Vite does:
in `publicDir` (`public/` by default) and then in `root`. The names of `resolve.alias` (an object,
or a list of `{ find, replacement }` with `find` as text) too: a target that starts with `/`
starts from `root`, and a relative one, from the config.

## React

With `react` declared, `react` counts as used in production: JSX turns into imports of
`react/jsx-runtime` that the code does not write, so a project may have no `import React` at all.

## Next.js

With `next` declared, routes are production entries by convention, without listing them in
`sugomi.json`: `pages/**`, the app router files (`page`, `layout`, `route`, `loading`, `error`,
`not-found`, `template`, `default`, `sitemap`, `robots`...), `middleware` (`proxy` since
Next.js 16), `instrumentation` and `next.config`, also inside `src/`.

The exports of an entry are its interface, so what Next.js reads (`default`,
`getServerSideProps`, `metadata`, `generateStaticParams`, `GET`...) is never reported. `react` and
`react-dom` count as used, even without `import React`.

With `next-intl` declared, `i18n/request.*` (also in `src/`) is a production entry. With
`@next/mdx`, so is `mdx-components.*`, and the `remarkPlugins`, `rehypePlugins` and
`recmaPlugins` named as text in the options `next.config.*` passes to it (as Turbopack needs), and
its `providerImportSource`, count as used in production.

## NestJS

With `@nestjs/core` declared, the entry is the `main` the Nest CLI starts (`src/main.ts`, or the
`sourceRoot`/`entryFile` of each project in `nest-cli.json`). The classes a `@Module` registers
are already in the graph through the module's `import`s.

The e2e tests (`test/**`, `*.e2e-spec.*`) are test code. `@nestjs/cli` and the schematics
collection count as used, and so do `reflect-metadata` and `rxjs`, because Nest requires them
without the code importing them.

In a Vite, Next.js or NestJS project, `entries.production` can be empty (`[]`).

## TypeScript

With `typescript` declared, or a `tsconfig.json` at the root, the root `tsconfig*.json` files and
the ones scripts pass to `tsc -p` are read, following `extends` and `references`. These count as
used:

- `typescript` itself, in a package with a `tsconfig.json` (`tsc` and the editor read it);
- the packages of `extends` (`@tsconfig/node20`, `@sindresorhus/tsconfig`...);
- those of `compilerOptions.types` (`node` is `@types/node`; `vitest/globals` is `vitest`);
- the one of `compilerOptions.jsxImportSource`;
- the plugins of `compilerOptions.plugins`.

Type tests (`test-d/**` and `*.test-d.*`, from tsd or `tsc` itself) are test code.

## Vue, Svelte, Astro and MDX

With `vue`, `svelte`, `astro` or an MDX compiler (`@mdx-js/*`, `@next/mdx`, `@astrojs/mdx`)
declared, `.vue`, `.svelte`, `.astro` and `.mdx` files are part of the project: the scripts of
each one (the `<script>` tags, the Astro frontmatter, the MDX `import`/`export` blocks) go into
the graph, and a component nothing imports is reported as an unused file.

The imports of one of these files are never reported, because the template may use the name.
Astro pages (`src/pages/**`) are production entries. In a Nuxt or SvelteKit project, components
and routes are found through the framework's conventions (below). In a monorepo, each package
compiles only its own files. In the instance script of a Svelte component, `export let` declares a
prop and is not reported.

## ESLint, Prettier, Babel and commitlint

The packages these tools' configs name count as used, also through each tool's shorthand: the
ESLint `extends`, `plugins` and `parser` (`airbnb` is `eslint-config-airbnb`,
`plugin:react/recommended` is `eslint-plugin-react`), the Prettier `plugins`, the Babel `presets`
and `plugins` (`@babel/env` is `@babel/preset-env`) and the commitlint `extends` and `plugins`.
The config can be in the tool's file (JavaScript, JSON or YAML) or in `package.json`
(`eslintConfig`, `prettier`, `babel`, `commitlint`).

A JavaScript config is a tool file: what it imports counts as used. With a config, the tool's
package (`eslint`, `prettier`, `@babel/core`, `@commitlint/cli`) also counts, even with no script
that runs it.

## SvelteKit

With `@sveltejs/kit` declared, the routes (`src/routes/**/+page.svelte`, `+layout`, `+server`,
`+page.server.js`...), the hooks (`src/hooks.*`), the service worker, the param matchers and what
is in `static/` are production entries. `$lib` and the `kit.alias` names of `svelte.config.js` are
resolved; `$app/*`, `$env/*` and `./$types` are framework modules and do not become findings.

## Nuxt

With `nuxt` declared, what Nuxt loads by convention is a production entry: `app.vue`,
`error.vue`, `pages/`, `layouts/`, `components/`, `composables/`, `utils/`, `plugins/` and
`middleware/` (under `app/` in Nuxt 4, or under `srcDir`), and `server/`, `modules/` and
`shared/` at the root. The `modules` of `nuxt.config` count as used. `~`, `@`, `~~` and `@@` are
resolved, and `#imports`, `#app`, `#components`... are modules Nuxt generates.

## Tailwind, Storybook, Cypress, husky, lefthook, lint-staged, Prisma and bundlers

- **Tailwind:** `tailwind.config.*` is a tool file; the plugins it imports count as used.
- **Storybook:** `.storybook/main.*` and `preview.*` are tool files; the `addons` and the
  `framework` count as used; stories (`*.stories.*`) are test code.
- **Cypress:** `cypress.config.*` is a tool file; `cypress/**` and `*.cy.*` are test code.
- **husky and lint-staged:** the commands of the `.husky/` hooks and of the lint-staged config are
  read like the `scripts` of `package.json`: the binaries they run count as used.
- **lefthook:** `lefthook.yml` (or `.yaml`, `.lefthook.yml`, `.lefthook.yaml`) too: each `run:`
  in it, at any depth, is read like a script.
- **Prisma:** the `seed` command of the `prisma` key of `package.json`, too.
- **tsup, Rollup, webpack and Rspack:** the bundle entries (`entry`, `input`) are production
  entries, and webpack and Rspack loaders (`loader`, `use`, in `rspack.config.*` with
  `@rspack/cli`) count as used.
- **Rsbuild** (`@rsbuild/core`): the values of `entry` in `rsbuild.config.*` are production
  entries.
- **Wrangler:** the `main` of `wrangler.json`, `wrangler.jsonc` or `wrangler.toml` (the one at
  the top of the file, not an `[env.x]` one) is a production entry.

## Astro

With `astro` declared, the production entries are the pages (`src/pages/**`), the content
collections (`src/content/**` and `src/content.config.*`), the middleware, the actions and
`astro.config.*`, whose integrations count as used in production. `astro:content` and the other
`astro:` modules do not become findings.

- **Astro DB** (`@astrojs/db`): `db/config.*` and `db/seed.*` are entries.
- **Markdoc** (`@astrojs/markdoc`): `markdoc.config.*` is tool code, and the components it
  renders `nodes` and `tags` with (`render: component("./src/components/Aside.astro")`) are
  production entries.
- **Starlight** (`@astrojs/starlight`): the `components` it overrides in `astro.config.*` are
  production entries, and a package in `customCss` (`@fontsource/inter`) counts as used.
- **astro-og-canvas:** `canvaskit-wasm`, which it loads by name, counts as used.
- **Expressive Code:** `ec.config.*` is tool code and the package counts as used.
- **Lunaria** (`@lunariajs/core`): with `lunaria.config.json`, the files it tracks (`location`),
  its `renderer` and the dashboard files are production entries.

## React Router and Remix

With `@react-router/dev` or `@remix-run/dev` declared, under `app/` (or the config's
`appDirectory`) the root route (`root.tsx`), the routes (`routes/**`), `routes.ts` and the
`entry.client` and `entry.server` entries are production entries; their exports (`loader`,
`action`, `meta`, the component) are the interface the framework reads. Generated types
(`./+types/...`) do not become findings, and `react-dom`, `isbot` and the server adapter count as
used.

## VitePress

With `vitepress` declared, in each folder with a `.vitepress/` (the root, the one a script passes
to `vitepress dev`, or `docs/`), `theme/index` and the config are production entries, and the
`<script setup>` of the `.md` pages goes into the graph: the components a page imports are in use.
A `<script>` inside a code block or inline code is text. `.md` files are never reported as unused
files.

## Angular

With `@angular/core` declared, prunr reads `angular.json` (it is JSON: read, never run). In each
target of each project (under `architect` or `targets`):

- **Builder:** the package of the `builder` (`@angular-devkit/build-angular:application` is
  `@angular-devkit/build-angular`) counts as used.
- **Entries:** the source files of `main`, `browser`, `server` and `scripts` (a string, a list or
  `{ "input": ... }` objects) are production entries; in the `test` target, test code. A file
  inside `node_modules/` or a package is left out.
- **Polyfills:** a package (`zone.js`) is a production use, or a test use in the `test` target
  (`zone.js/testing`); a project file (`src/polyfills.ts`) is an entry, as above.
- **Karma:** the `karmaConfig` is a test file the tool loads, and `karma` counts as used.

With an `angular.json`, `@angular/cli` and `@angular/compiler-cli` count as used. Even without
it, `**/*.spec.ts` files are test code and `@angular/compiler` and `rxjs` count as used in
production. The components a module or a route uses are already in the graph: `main.ts` imports
them, directly or with `import()`.

## Biome, oxlint, Stryker, c8 and TypeDoc

As with ESLint, with the tool's config in the project its package counts as used, even with no
script that runs it, and so do the packages the config names:

- **Biome** (`@biomejs/biome`): `biome.json` or `biome.jsonc`; the `extends` name packages.
- **oxlint:** `.oxlintrc.json` or `oxlint.config.ts`; the package counts as used, and so do the
  `jsPlugins`, project files or packages.
- **Stryker** (`@stryker-mutator/core`): `stryker.config.*`, `stryker.conf.*` or
  `.stryker.conf.*`; the `plugins` name packages.
- **c8:** `.c8rc`, `.c8rc.json` or the `c8` key of `package.json`.
- **TypeDoc:** `typedoc.json`, `typedoc.jsonc`, `typedoc.config.*` or the `typedocOptions` key of
  `package.json`; the `plugin` names packages, and the `entryPoints` are production entries.

## changesets, semantic-release and release-it

- **changesets** (`@changesets/cli`): `.changeset/config.json`; the `changelog` names a package.
- **semantic-release:** `.releaserc` (and `.json`, `.yaml`, `.yml`, `.js`, `.cjs`, `.mjs`),
  `release.config.*` or the `release` key of `package.json`; the `plugins` and `extends` name
  packages.
- **release-it:** `.release-it.json` (and `.js`, `.cjs`, `.mjs`, `.ts`, `.yaml`, `.yml`) or the
  `release-it` key of `package.json`; the keys of `plugins` are packages, and the commands of
  `hooks` are read like scripts.

## Turborepo, Lerna and Nx

- **Turborepo** (`turbo`) and **Lerna:** with `turbo.json` (or `.jsonc`) or `lerna.json`, the
  tool's package counts as used.
- **Nx:** with `nx` declared, the `project.json` files of the whole repository (outside
  `node_modules`) and `nx.json` are read. The package of each target's `executor`
  (`@nx/vite:build` is `@nx/vite`) and of each item of `plugins` counts as used, also in
  `targetDefaults`; the `main` of a target (also with `{projectRoot}`) is a production entry; and
  the `command`/`commands` of `nx:run-commands` are read like scripts.

## Knex, Sequelize CLI, TypeORM and MikroORM

Migrations, seeds and models are loaded by reading a folder, without an `import`. They are
production entries, since they run against the production database.

- **Knex:** with a `knexfile.*` (tool code), every file in the `migrations.directory` and
  `seeds.directory` of each environment (`./migrations` and `./seeds` by default). The `client`
  of each environment (`pg`, `postgresql`, `mysql2`, `mssql`...) is the driver package Knex
  requires by name, a production use.
- **Sequelize CLI** (`sequelize-cli`): every file in `migrations/`, `seeders/` and `models/`, or
  in the folders `.sequelizerc` (tool code) gives in `migrations-path`, `seeders-path` and
  `models-path`. A JavaScript `config` is tool code.
- **TypeORM:** the globs of `entities`, `migrations` and `subscribers` in `ormconfig.*` (tool
  code) and in the `new DataSource({ ... })` of the file the CLI gets with `-d`/`--dataSource`
  (tool code) or of a `data-source.*` at the root or in `src/`. A glob in a build folder
  (`dist/migration/*.js`) is looked up in the sources (`src/migration/*.{js,ts}`).
- **MikroORM** (any `@mikro-orm/*` package): the `entities` and `entitiesTs` (folders or globs),
  the files of the migrations folder (`migrations.pathTs`, else `migrations.path`, else
  `./migrations`, unless `migrationsList` lists them) and of the seeders folder (`./seeders` by
  default), relative to `baseDir`. The config is `mikro-orm.config.*` (at the root or in `src/`),
  a file of the `configPaths` of the `mikro-orm` key of `package.json`, or the one a script passes
  to the CLI with `--config`, all tool code.

Paths built with `path.join(__dirname, ...)`, `path.resolve(...)`, `__dirname + "/x"` or
`` `${__dirname}/x` `` are read too, relative to the folder of the file.

## PM2, nodemon and Serverless

- **PM2:** the `script` of each app in `ecosystem.config.*` (tool code), or in the config a
  script starts with `pm2 start`/`pm2-runtime start`, is a production entry (relative to its
  `cwd`; a path in a build folder, such as `dist/server.js`, is looked up in the sources). So is
  a file a script starts directly (`pm2 start server.js`).
- **nodemon:** the file that `exec` (`ts-node src/dev.ts`) or `script` in `nodemon.json` or in
  the `nodemonConfig` key of `package.json` runs is a production entry; `exec` and the commands of
  `events` are read like scripts.
- **Serverless** (`serverless`): the `handler` of each function in `serverless.yml` (or `.yaml`,
  `.json`, or a `serverless.ts`/`.js` read statically) is a production entry: `src/handler.hello`
  is the file `src/handler`, whose `hello` is the interface. The `plugins` count as used. `osls`,
  its fork, reads the same config.

## GraphQL Code Generator

With `@graphql-codegen/cli` declared, prunr reads its config (`codegen.ts`, `.js`, `.json`,
`.yml` or `.yaml`, `.codegenrc.*`, the `codegen` key of `package.json`, or the one a script
passes with `--config`). The `plugins` and `preset`s count as used, also in the CLI's shorthand
(`typescript` is `@graphql-codegen/typescript`, the `client` preset is
`@graphql-codegen/client-preset`), and so do the modules of `require`. The commands of `hooks`
(`afterAllFileWrite: prettier --write`) are read like scripts. A config in JavaScript or
TypeScript is tool code.

## TanStack Router, filesystem-routing, React Email and Remotion

- **TanStack Router** (`@tanstack/react-router`, the other routers, `router-cli`,
  `router-plugin` or Start): the route tree it generates (`src/routeTree.gen.ts`, or the
  `generatedRouteTree` of `tsr.config.json`), which imports every route, and `src/router.*`,
  `src/start.*`, `src/client.*` and `src/server.*` are production entries.
- **filesystem-routing** (SolidJS): the routes in `src/routes/` of the Vite root, or in the `dir`
  (with the `extensions`) the plugin gets in `vite.config.*`, are production entries.
- **React Email** (`react-email`): the templates in `emails/`, or in the `--dir` a script passes
  to `email`, are entries; `email dev`, `build` and `start` make the preview server
  (`@react-email/ui`) count as used.
- **Remotion:** `remotion.config.*` is tool code, and the entry point it sets
  (`Config.setEntryPoint(...)`, else `remotion/index.*` or `src/remotion/index.*`) is a production
  entry, like the one a script passes to `remotion render` or `remotion lambda sites create`.
  `remotion lambda` and `remotion cloudrun` make `@remotion/lambda` and `@remotion/cloudrun` count
  as used.

## Docusaurus, Gatsby, Eleventy, Rspress and Fumadocs

These sites are built by code no file imports, so the config and the pages are production
entries and what the config names counts as used in production:

- **Docusaurus** (`@docusaurus/core`): `docusaurus.config.*`, `sidebars.*`, `src/pages/**` and
  the swizzled components of `src/theme/**`. The `presets`, `plugins` and `themes` name packages,
  also in shorthand (`classic` is `@docusaurus/preset-classic`, `sass` is
  `docusaurus-plugin-sass`), and a local plugin (`./src/plugins/x`) is an entry. `@site/...`
  starts at the root; `@theme/...`, `@generated/...` and the client API (`@docusaurus/Link`,
  `@docusaurus/useBaseUrl`...) are modules Docusaurus provides. `react-dom` and `@mdx-js/react`
  count as used.
- **Gatsby:** `gatsby-config`, `gatsby-node`, `gatsby-browser` and `gatsby-ssr`, `src/pages/**`,
  `src/templates/**`, `src/api/**` and `src/html.*`. The `plugins` of `gatsby-config` (a name or
  `{ resolve: ... }`) count as used; a local plugin in `plugins/<name>/` has its API files as
  entries.
- **Eleventy** (`@11ty/eleventy`): `.eleventy.*`, `eleventy.config.*`, the JavaScript templates
  (`*.11ty.*`) and the global data files (`_data/**`).
- **Rspress** (`@rspress/core` or `rspress`): `rspress.config.*` is tool code; the pages of the
  docs folder (its `root`, `docs/` by default, with the `route.extensions` and `route.include`;
  not the `_`-prefixed files) and the theme (`theme/index.*`, or the `themeDir`), which `@theme`
  names, are entries, and so are `globalUIComponents`, `markdown.globalComponents` and
  `search.searchHooks`. The `.mdx` pages go into the graph, and the package, `react` and
  `react-dom` count as used.
- **Fumadocs** (`fumadocs-mdx`, `fumadocs-core` or `fumadocs-ui`): `source.config.*` is tool code
  and the pages in `content/**/*.mdx` are entries, in the graph like any `.mdx`; `fumadocs-mdx`
  counts as used, as the `.source` folder it generates imports it.

## Electron, Expo and React Native

- **Electron:** the `main` of `package.json` (or `index.js`) is the main process, a production
  entry even in a private app; one in a build folder (`dist/main.js`) is looked up in the
  sources. With `electron-vite` declared, `electron.vite.config.*` is tool code and the inputs of
  the `main`, `preload` and `renderer` processes (`build.rollupOptions.input` or `build.lib.entry`;
  by default `src/main/index.*`, `src/preload/index.*` and the module scripts of
  `src/renderer/index.html`) are entries.
- **Electron Forge** (`@electron-forge/cli`): its config (`forge.config.*`, or `config.forge` of
  `package.json`) is tool code; the makers, publishers and plugins given as `{ name, config }`
  count as used, and the Vite and webpack plugins (also `new VitePlugin({ ... })`) name the
  entries of the processes, production entries, and the bundler configs, tool code.
- **electron-builder:** with its config (`electron-builder.*` or the `build` key of
  `package.json`), the package counts as used, and the hooks (`afterSign`, `afterPack`,
  `beforeBuild`...) are tool code when they are project files, or packages otherwise.
- **Expo:** `app.config.*` and `metro.config.*` are entries; the config `plugins` of `app.json`
  or of an `app.config.*` read statically count as used in production, and a local plugin is an
  entry. The entry is the `main` of `package.json`, or, without one, `App.*`. With Expo Router,
  the routes in `app/` (or `src/app/`, or the `root` its config plugin gets) are entries.
- **React Native:** the CLI (`@react-native-community/cli` and its platforms) counts as used;
  `react-native.config.*` is tool code, and the packages in its `dependencies` and the
  `npmPackageName` of its `platforms` count as used in production.
- **Metro** (`metro`, `@react-native/metro-config` or `expo`): `metro.config.*` is tool code; the
  transformer, minifier and asset plugins it names count as used. Metro picks a platform file
  (`button.ios.tsx`) for `./button`, so those in `src/` (with the `resolver.platforms` and
  `sourceExts`; of the `projectRoot`, whose `index.*` is an entry) are production entries.

## Sentry

With `@sentry/nextjs` declared, `sentry.client.config.*`, `sentry.server.config.*`,
`sentry.edge.config.*`, `instrumentation.*` and `instrumentation-client.*` (also in `src/`) are
production entries.

## tsx, ts-node and other runners

A script that runs a file with `tsx` (also `tsx watch`), `ts-node` (and `ts-node-esm`,
`ts-node-script`, `ts-node-transpile-only`, `ts-node-cwd`, `ts-node-dev`/`tsnd`), `vite-node`,
`oxnode` (`@oxc-node/cli`), `zx` or `bun`, or with `node --import tsx`/`node -r ts-node/register`,
makes the file an entry and the package used, like `node` does (see
[Configuration](configuration.md#the-scripts-of-packagejson)).

`tsx --test` runs tests like `node --test`, with the same defaults, and `bun test` runs the paths
it gets, or by default `*.test.*`, `*.spec.*`, `*_test.*` and `*_spec.*`. The `preload` of
`bunfig.toml` (also under `[test]`) is loaded: a project file is test code, a package counts as
used.

## chartjs-node-canvas

`chartjs-node-canvas` `require`s Chart.js plugins by the names it gets in its options:
`new ChartJSNodeCanvas({ plugins: { modern: ["chartjs-plugin-annotation"] } })`. With it declared,
the packages named in `modern`, `requireLegacy`, `globalVariableLegacy` and
`requireChartJSLegacy`, in a call to what it exports, count as used by the file of the call,
without `dependencies.ignore`.

## Build tools, bundlers and code generators

With the tool's config in the project, the config is a tool file and the tool's package counts as
used, and so do the packages the config names:

- **esbuild:** the files a script passes to `esbuild` (`esbuild src/app.ts --bundle`) are
  production entries, and so are the `entryPoints`, in any object, of a build script
  (`esbuild.config.*` or `esbuild.*`, which is a tool file).
- **Parcel:** `.parcelrc`; the plugins in `extends`, `resolvers`, `transformers`, `bundler`,
  `namers`, `runtimes`, `packagers`, `optimizers`, `compressors`, `reporters` and `validators`
  (also by file pattern) count as used.
- **Rolldown, Rslib and tsdown:** the `input` of `rolldown.config.*`, the `entry` of
  `rslib.config.*` (`@rslib/core`) and the `entry` of `tsdown.config.*` or of the `tsdown` key of
  `package.json` are production entries; so are the files a script passes to `tsdown`.
- **unbuild:** the `entries` of `build.config.*` (a path, or the `input` of a builder, a whole
  folder when it ends in `/`) are production entries.
- **Preconstruct** (`@preconstruct/cli`): the `preconstruct.entrypoints` of a package's
  `package.json` are production entries in its `src/`, even in a package that does not declare
  the tool.
- **SWC** (`@swc/core`): `.swcrc`; the plugins of `jsc.experimental.plugins` count as used, and
  with `jsc.externalHelpers` so does `@swc/helpers`, in production.
- **SVGO, SVGR and PurgeCSS:** `svgo.config.*`, the SVGR config (`.svgrrc*`, `svgr.config.*`,
  `.config/svgrrc*` or the `svgr` key of `package.json`, with `@svgr/cli`; its `plugins` name
  packages) and `purgecss.config.js`.
- **Panda CSS** (`@pandacss/dev`): `panda.config.*`; its `presets` and `postcss` count as used.
- **UnoCSS:** `uno.config.*` or `unocss.config.*`; an import of `uno.css`, the module of the
  generated styles, is UnoCSS.
- **bumpp, changelogen, changelogithub and openapi-ts** (`@hey-api/openapi-ts`): their c12 config
  (`bump.config.*`, `changelog.config.*`, `changelogithub.config.*`, `openapi-ts.config.*`, and
  the `.<name>rc` and `.config/<name>rc` variants).
- **Plop, create-typescript-app, kysely-codegen, i18next-parser and Lingui** (`@lingui/cli`):
  `plopfile.*`, `create-typescript-app.config.*`, `kysely-codegen.config.*` (or
  `.kysely-codegenrc.*`), `i18next-parser.config.*` and `lingui.config.*` (or `.linguirc.*`).
- **orval:** `orval.config.*`; a mutator's `path` and an input's `transformer` are production
  entries.
- **Buf** (`@bufbuild/buf` or `@bufbuild/protoc-gen-es`): the plugins of `buf.gen.yaml` are read
  like scripts: a `local` (or `path`) command, or `protoc-gen-<name>` for a `plugin`/`name`, so
  the package of `protoc-gen-es` counts as used.
- **Relay** (`relay-compiler`, `babel-plugin-relay`, `@swc/plugin-relay` or `vite-plugin-relay`):
  with a config (`relay.config.*` or the `relay` key of `package.json`), the generated artifacts
  of each project, in its `artifactDirectory` or else in `__generated__` folders, are production
  entries.
- **TypeScript's content mapper:** the `typescript.contentMapper.exec` of `package.json` is read
  like a production script.
- **tsrs:** enables the TypeScript plugin, and the project it checks (`tsrs -p x.json`) is read
  like `tsc`'s.
- **Vite+** (`vite-plus`): its pages and `vite.config.*` are read as Vite's.

## Cucumber, Jasmine, Karma, WebdriverIO and other test runners

Each one turns on with its package declared; the files it runs are test code, and the packages
its config names count as a test use:

- **Cucumber** (`@cucumber/cucumber`): `features/**/*.{js,cjs,mjs}`, plus what `import` and
  `require` name in each profile of `cucumber.json` (or `.yaml`, `.yml`, `.js`, `.cjs`, `.mjs`):
  globs, files or folders. `requireModule` and the custom formatters of `format` count as used.
- **Jasmine:** the `spec_files` and `helpers` of `spec/support/jasmine.json` (or `.js`, `.cjs`,
  `.mjs`, or the one a script passes with `--config`), relative to `spec_dir`; without it,
  `spec/**/*[sS]pec.{js,mjs}` and `spec/helpers/**`. The `requires` and the `loader` are loaded,
  and so are the files a script passes to `jasmine`.
- **Karma:** `karma.conf.js` (or `.ts`, also in `.config/`, or the one of `karma start <config>`)
  exports a function; the object it passes to `config.set` is read. The `files` (relative to
  `basePath`) are test code, the `frameworks` count as used (`jasmine` is `jasmine-core`), and so
  do the `plugins`, or, without them, every `karma-*` package declared.
- **nyc:** the `extends` and `require` of `.nycrc` (and `.json`, `.yml`, `.yaml`),
  `nyc.config.*` or the `nyc` key of `package.json` count as used, and the command nyc runs
  (`nyc --reporter lcov mocha`) is read like a script.
- **Playwright for components** (`@playwright/experimental-ct-*`): `playwright-ct.config.*` is
  read like Playwright's, and `playwright/index.*` (or the one in `use.ctTemplateDir`) is test
  code.
- **playwright-test and Web Test Runner** (`@web/test-runner`): the paths a script passes to
  `playwright-test`, `wtr` or `web-test-runner` are tests, like with the runners above, and so
  are the `files` of `web-test-runner.config.*` (also in `groups`). `--puppeteer` and
  `--playwright` use `@web/test-runner-puppeteer` and `@web/test-runner-playwright`.
- **WebdriverIO** (`@wdio/cli`): the `config` exported by `wdio.conf.*` (or by the one of
  `wdio run <config>`): the `specs` and `suites` are tests, relative to the config, and the
  `framework`, `runner` (`local` by default), `reporters` and `services` name packages (`mocha` is
  `@wdio/mocha-framework`; `chromedriver` is `wdio-chromedriver-service` when that is the one
  declared).
- **Maestro:** with a `.maestro/` folder, the JavaScript files its flows run with `runScript` are
  test code, relative to the flow.
- **Mock Service Worker** (`msw`): `mockServiceWorker.js`, in each `msw.workerDirectory` of
  `package.json` or at the root, is test code.
- **Evalite:** `**/*.eval.{ts,mts}` are tests; `evalite.config.*` is a tool file and its
  `setupFiles` are loaded.
- **Rstest** (`@rstest/core`): the `include` of `rstest.config.*` (or the one a script passes with
  `--config`), by default `**/*.{test,spec}.*`, and the `__mocks__` folders are tests. Also read:
  `setupFiles` and `globalSetup`, `testEnvironment` (`jsdom`, `happy-dom`), the coverage provider,
  the browser mode, the names of `resolve.alias` and the projects written in `projects`.

## Lost Pixel, Ladle and React Cosmos

- **Lost Pixel:** `lostpixel.config.*` is a tool file.
- **Ladle** (`@ladle/react`): `src/**/*.stories.*` (or the `stories` of `.ladle/config.*`) and
  `.ladle/components.*` are test code.
- **React Cosmos:** the fixtures (`*.fixture.*`, `fixture.*` and the `__fixtures__` folders, or
  the `fixtureFileSuffix` and `fixturesDir` of `cosmos.config.json`) and the decorators
  (`cosmos.decorator.*`) are test code; the `plugins` of the config count as used.

## Stylelint, markdownlint, remark, textlint, CSpell, xo and other linters

As with ESLint, with the tool's config in the project its package counts as used, even with no
script that runs it, and so do the packages the config names (a JavaScript config is a tool file):

- **Stylelint:** `.stylelintrc*`, `stylelint.config.*` (also in `.config/`) or the `stylelint` key
  of `package.json`; the `extends`, `plugins` and `customSyntax`, also in `overrides`.
- **markdownlint** (`markdownlint-cli` and `markdownlint-cli2`): `.markdownlint.*` and
  `.markdownlint-cli2.*`; the `extends`, `customRules`, `markdownItPlugins` and
  `outputFormatters`.
- **remark** (`remark-cli`) and **mdxlint:** `.remarkrc*` or the `remarkConfig` key, and
  `.mdxlintrc*` or the `mdxlint` key; the `plugins` name packages, also in shorthand
  (`preset-lint-recommended` is `remark-preset-lint-recommended`).
- **textlint:** `.textlintrc*` or the `textlint` key; the keys of `rules` (`no-todo` is
  `textlint-rule-no-todo`, `preset-x` is `textlint-rule-preset-x`), `filters`
  (`textlint-filter-rule-*`) and `plugins` (`textlint-plugin-*`).
- **CSpell:** `cspell.json`, `.cspell.json`, `cspell.config.*` and the other names CSpell looks
  for (also in `.vscode/` and `.config/`), or the `cspell` key; the `import` names packages.
- **xo:** `.xo-config*`, `xo.config.*` or the `xo` key, read like an ESLint config.
- **LintHTML** (`@linthtml/linthtml`): `.linthtmlrc*`, `linthtml.config.*` or the `linthtmlConfig`
  key; the `extends` and `plugins`.
- **ember-template-lint:** `.template-lintrc.*`; the `plugins`.
- **Rslint** (`@rslint/core`) and **oxfmt:** `rslint.config.*` or `rslint.json`, and
  `.oxfmtrc.json` or `oxfmt.config.*`.

## Danger, dependency-cruiser, size-limit, Commitizen and other repository checks

- **Danger:** `dangerfile.*` (or `Dangerfile.*`) is a tool file.
- **dependency-cruiser:** `.dependency-cruiser.*`.
- **lockfile-lint, npm-package-json-lint and syncpack:** their cosmiconfig files
  (`.lockfile-lintrc*`, `.npmpackagejsonlintrc*`, `npmpackagejsonlint.config.*`,
  `.syncpackrc*`, `syncpack.config.*`...) or their key in `package.json`; the `extends` of
  npm-package-json-lint names packages.
- **size-limit:** `.size-limit.*`, `size-limit.config.*` or the `size-limit` key; every
  `@size-limit/*` package declared counts as used, because size-limit loads them on its own.
- **Commitizen:** the `path` of `.czrc`, `.cz.json` or the `config.commitizen` key of
  `package.json` is the adapter: a package (also `./node_modules/cz-conventional-changelog`, as
  `commitizen init` writes it) or a project file.

## Command wrappers

A wrapper runs the command after its options, and that command is read like the rest of the
script: `cross-env A=1 node x.js`, `env -u DEBUG node x.js`, `dotenv -e .env node x.js` (with or
without `--`), `env-cmd -f .env node x.js` and `retry -n 3 -- node x.js` (`retry-cli`). The
arguments with spaces of `start-server-and-test` (and `server-test`, `start-test`), of
`env-cmd --use-shell`, of `glob -c`, of `concurrently` and of `nodemon --exec` are commands too:
`start-server-and-test 'node server.js' 3000 'jest'` runs `server.js` and uses `jest`.

## Task runners and package managers

Their commands are read like the `scripts` of `package.json`: the binaries they run count as
used, and the files they run are entries.

- **Wireit:** the `command` of each script in the `wireit` key of `package.json`.
- **moonrepo** (`@moonrepo/cli`): the `command` (a string or a list of words) and the `script` of
  the tasks in `moon.yml`, `.moon/tasks.yml` and `.moon/tasks/*.yml`. With one of them, the
  package counts as used.
- **Taskfile:** the `cmds`, `cmd` and `defer` of the tasks in `Taskfile.yml` (and `taskfile.yml`,
  `.yaml`, `.dist.yml`...). A `task:` item calls another task.
- **mise:** the `run` (and `run_windows`) of the tasks in `mise.toml`, `.mise.toml`, their
  variants (`mise.local.toml`...) and those in `mise/`, `.mise/` and `.config/`, in `[tasks.x]`
  tables or as `[tasks]` entries. A command with a template (`{{arg(name="x")}}`) is left out.
- **node-modules-inspector:** with `node-modules-inspector.config.*`, the config is a tool file and
  the package counts as used.
- **pnpm:** `.pnpmfile.cjs` (or `.mjs`) is loaded: what it requires counts as used. The packages
  in the `peerDependencies` of `packageExtensions` (in the `pnpm` key of `package.json` or in
  `pnpm-workspace.yaml`) count as used.
- **Yarn:** `yarn.config.cjs` is loaded, and so are the `yarnPath` and the `plugins` of
  `.yarnrc.yml`; the `peerDependencies` of its `packageExtensions` count as used.

## CI and deploys

The commands of CI steps and of deploys are read like scripts too:

- **GitHub Actions:** each `run` of `.github/workflows/*.yml` and of the actions in the repository
  (`action.yml` at the root, `.github/**/action.yml`), also a multi-line `run: |`. The files a
  JavaScript action runs (`runs.main`, `pre` and `post`) are production entries; one in a build
  folder (`dist/index.js`) is looked up in the sources.
- **Travis CI:** the commands of the phases of `.travis.yml` (`before_install`, `install`,
  `before_script`, `script`, `after_success`, `before_deploy`...).
- **Railway:** the `buildCommand`, `startCommand` and `preDeployCommand` of `railway.json` or
  `railway.toml`, and the `build`, `start` and `preDeploy` of the services of
  `.railway/railway.ts` (tool code). The file a start command runs is a production entry.

## Git hooks

The commands of the hooks are read like scripts:

- **simple-git-hooks:** the `simple-git-hooks` key of `package.json` or `.simple-git-hooks.*`
  (`simple-git-hooks.*`).
- **yorkie:** the `gitHooks` key of `package.json`.
- **nano-staged:** the `nano-staged` key of `package.json`, `.nano-staged.*`, `nano-staged.*` or
  `.nanostagedrc`.
- **git-hooks:** the files in `.githooks/<hook>/`: a shell script's commands, and a JavaScript one
  is loaded. The package counts as used, since it installs itself.
- **pre-commit** (and `@fastify/pre-commit`): it runs scripts of `package.json` and installs
  itself, so the package counts as used.

## execa, nano-spawn and zx

The commands the code runs through these libraries are read like scripts: the
`` $`tsc -p .` `` tagged templates of `execa` and `zx` (up to the first `${}`), the calls
`execa("tsx", ["x.ts"])`, `execaCommand("tsx x.ts")`, `execaNode("x.js")` (which runs `node`) and
nano-spawn's `spawn("tsx", ["x.ts"])` (a string, then a list of strings). With `zx` declared, the
global `$` of a script `zx` runs counts too. The binaries count as used and the files they run
are production entries.

## Cloud platforms: AWS CDK, SST, Netlify, Vercel, Convex, Firebase, Trigger.dev and Temporal

What these platforms deploy and call is not imported by any file:

- **AWS CDK** (`aws-cdk` or `aws-cdk-lib`): the file the `app` (and `build`) command of
  `cdk.json` runs (`npx ts-node bin/app.ts`) defines the infrastructure, a production entry; the
  commands are read like scripts and the `plugin` list counts as used.
- **SST** (`sst`): `sst.config.ts` is a production entry, and so is the file of each handler it
  names (`handler: "src/api.handler"`, `api.route("GET /", "src/api.handler")`,
  `queue.subscribe("src/queue.handler")`), also in the files it imports (`infra/*`). The command
  after `sst shell`, `sst bind`, `sst dev` or `sst env` is read like a script.
- **Netlify** (`netlify-cli`, `@netlify/functions`, `@netlify/edge-functions`, a
  `@netlify/plugin-*` or `netlify.toml`): the files of the functions folder
  (`netlify/functions/**`, or `functions.directory`) and of the edge functions folder
  (`netlify/edge-functions`, or `build.edge_functions`) are production entries, and so are the
  `included_files`. `netlify.toml` also names the build `plugins` (packages, or local folders that
  are tool code), the `external_node_modules` (used in production) and the `build.command` (read
  like a script).
- **Vercel** (`@vercel/config`): `vercel.ts` (or `.js`, `.mjs`...) is tool code. `@vercel/og`
  needs nothing: its routes are Next.js routes.
- **Convex** (`convex`): every file of the functions folder (`convex/`, or the `functions` of
  `convex.json`) is a production entry.
- **Firebase:** the command `firebase emulators:exec` runs (`firebase emulators:exec "npm test"`)
  is read like a script.
- **Trigger.dev** (`@trigger.dev/sdk`): the files of the `dirs` of `trigger.config.*` (tool code),
  or of every folder named `trigger`, are production entries.
- **Temporal** (`@temporalio/worker`): `src/workflows.*` or `src/workflows/index.*`, which the
  worker bundles from a path, is a production entry.

## Backends and CLIs: Payload, Sanity, oclif, Hardhat, pino and Varlock

- **Payload** (`payload`): `payload.config.*` (also in `src/`), the import map of the admin panel
  (`admin.importMap.importMapFile`, else `app/(payload)<admin route>/importMap.js`, also in
  `src/`), the migrations (`migrations/**`, `src/migrations/**`) and the generated
  `payload-types.ts` are production entries.
- **Sanity** (`sanity`): `sanity.config.*`, from which the studio is built, is a production
  entry; `sanity.cli.*` and `sanity.blueprint.*` are tool code.
- **oclif** (`oclif` or `@oclif/core`): the files under `commands/` or `src/commands/` are
  production entries; the `plugins` of the `oclif` key of `package.json` count as used in
  production, the `devPlugins` as used by tooling.
- **Hardhat** (`hardhat`): `hardhat.config.*` is tool code.
- **pino:** a transport is loaded by the name of its `target` (`pino.transport({ target:
  "pino-pretty" })`, `pino({ transport: { targets: [...] } })`): the package counts as used by the
  file of the call, and a project file (`target: "./transport.js"`) is imported by it.
- **Varlock** (`varlock`): the decorators in the comments at the top of the `.env` files (`.env`,
  `.env.schema`, `.env.*` of the package's folder, or of the `varlock.loadPath` of
  `package.json`): `# @plugin(@varlock/1password-plugin)` counts as used in production (a local
  file is a production entry), and `# @import(./envs/)` reads more `.env` files. The command after
  `varlock run --` is read like a script.

## Agents and MCP: Mastra, eve, Flue, OpenClaw and MCP servers

- **Mastra** (`mastra`): the files it discovers in `src/mastra` (`index.*`, `workflows/*`,
  `tools/**`, and the `config`, `instructions`, `tools`, `scorers`, `schedules`... of each agent
  in `agents/*/`) are production entries.
- **eve** (`eve`): the files of an agent (at the root, in `agent/` or in `agents/*/`): `agent.*`,
  `instructions.*`, `tools/**`, `hooks/**`, `skills/**`, `channels/**`, its `subagents` and
  `extensions`, and their own files, are production entries; the evals (`evals/**/*.eval.ts`) are
  tests.
- **Flue** (`@flue/runtime`): `app.*`, `db.*`, `cloudflare.*` and the agents (`agent.*`,
  `agents/*`), at the root or in `src/`, or the files the `app`, `db`, `cloudflare` and `agents`
  of `flue.config.*` (tool code) name, are production entries.
- **OpenClaw** (the `openclaw` key of `package.json`): the files it names (`extensions`,
  `runtimeExtensions`, `setupEntry`, `runtimeSetupEntry`, `providerCatalogEntry`, the specifiers
  of `channel`), the `handler` or `index` of each folder of `hooks`, the `staticAssets`, and the
  `providerCatalogEntry` of `openclaw.plugin.json` are production entries; the `assetScripts`
  are read like scripts.
- **MCP servers:** with `.mcp.json`, `.cursor/mcp.json`, `.vscode/mcp.json` or
  `.codex/config.toml`, the command and arguments of each local server are read like a script
  (`node ${CLAUDE_PROJECT_DIR}/tools/server.js` runs `./tools/server.js`).

## Desktop and mobile: Tauri, Capacitor and Raycast

- **Tauri** (`@tauri-apps/cli`): the `beforeDevCommand`, `beforeBuildCommand` and
  `beforeBundleCommand` of `src-tauri/tauri.conf.json` (or `.json5`, or of a platform's
  `tauri.<platform>.conf.json`) are read like scripts, and the package counts as used.
- **Capacitor** (any `@capacitor/*` package): with a `capacitor.config.*`, each native platform
  the project has (`android/`, `ios/`) is a package used in production (`@capacitor/android`), and
  so are the plugins the native projects load: the `includePlugins` of the config (for all
  platforms or for one), else every installed package that declares itself a Capacitor plugin
  for the platform.
- **Raycast** (`@raycast/api`): each of the `commands` of `package.json` is `src/<name>.*`, and
  each of its `tools` is `src/tools/<name>.*`, production entries.

## Vite plugins and the Vue ecosystem

Some Vite plugins name files in their options in `vite.config.*`; prunr reads the options of each
call of the function the config imports from the plugin, without running it:

- **vite-plugin-pages:** each `.vue`, `.jsx`, `.tsx`, `.md` and `.mdx` file of the `dirs` (a
  folder, a list, or `{ dir }` objects; `src/pages` by default) is a production entry.
  `~pages`, `~react-pages` and `~solid-pages` are modules the plugin generates.
- **vite-plugin-vue-layouts-next** (and `vite-plugin-vue-layouts`,
  `vite-plugin-vue-meta-layouts`): each `.vue` file of the `layoutsDirs` (`src/layouts`) is a
  production entry.
- **vite-plugin-pwa** (and `@vite-pwa/nuxt`, in the `pwa` key of `nuxt.config.*`): with
  `strategies: "injectManifest"`, the service worker (`srcDir`/`filename`, `public/sw.js` by
  default) is a production entry.
- **laravel-vite-plugin:** the paths of `input` (or the ones the plugin is called with) and of
  `ssr` are production entries.
- **@solidjs/vite-plugin:** with `start` on, the SolidStart entries (`src/entry-server.*`,
  `src/entry-client.*`, `src/app.*`, `src/Document.*`, `env.*`, or the paths `start` gives) are
  production entries, as `ssr` decides, and so is `serverFunctions.configure`. Without a Vite
  config, every conventional entry is one.
- **unplugin-icons:** `~icons/<set>/<icon>` are modules it generates, and the icon sets it loads
  by name (`@iconify-json/*`, `@iconify/json`) count as used.
- **@vite-pwa/assets-generator:** `pwa-assets.config.*` is tool code and the package counts as
  used.
- **@intlify/unplugin-vue-i18n** needs nothing of its own: the config imports it like any other
  plugin.

`unplugin-vue-components` and `unplugin-auto-import` import what the code uses without an
`import`, and write it to a declaration file (`components.d.ts`, `auto-imports.d.ts`, at the root
or in `src/`). A component it lists is used when a template (`.vue` or `.md`) has its tag
(`<TheHeader>`, `<the-header>`, `<LazyTheHeader>`), and a function (`useCounter`) when another
file has its name: then its file is a production entry, or its package (`vue`) counts as used in
production. A listed component no template uses stays an unused file.

With **unplugin-vue-router** (or `vue-router`, when a declaration file says `Generated by
vue-router`), the `.vue` and `.md` files of `src/pages/` are routes. With
**unplugin-vue-markdown**, the `<script>` elements of the `.md` files go into the graph, as in
VitePress.

## Quasar, Qwik, Vike, Nitro, WXT and @nuxtjs/i18n

- **Quasar** (`@quasar/app-vite`, `@quasar/app-webpack`): the root component (`src/App.vue`), the
  router, the store, the PWA, Electron, SSR and BEX entries are production entries, or the files
  `sourceFiles` names instead. The `boot` files (`src/boot/<name>`) and the `css` (`src/css/<name>`)
  of `quasar.config.*` are too; with `~`, the name is a package (`~@quasar/extras/...`). The
  config is usually a function (`defineConfig((ctx) => ({ ... }))`): the object it returns is
  read. `#q-app/...` is the CLI's module, and `vue` counts as used.
- **Qwik** (`@builder.io/qwik`): `root.tsx` and the `entry.*.tsx` files of the source folder (the
  `srcDir` of `qwikVite()`, `src/`) are production entries, `entry.dev.tsx` the development one,
  and the routes of Qwik City (the `routesDir` of `qwikCity()`, `src/routes/`) too; with
  `@builder.io/qwik-city`, `.mdx` files go into the graph. `@qwik-city-plan` and
  `@qwik-client-manifest` are modules the build generates.
- **Vike:** the `+` files (`+Page.tsx`, `+config.ts`, `+data.ts`...) of `pages/` and `renderer/`
  are production entries.
- **Nitro** (`nitropack`, `nitro`): the server entry (`server.{js,mjs,ts}` or `serverEntry`), the
  `api/` and `routes/` handlers (or `apiDir` and `routesDir`), `middleware/` and `plugins/`,
  under the `srcDir` of `nitro.config.*`, are production entries. The config is tool code, which
  makes the package used in production; its `modules` count as used. `#nitro-internal-*` are
  modules Nitro generates.
- **WXT:** every file of `entrypoints/` (or the `entrypointsDir` under the `srcDir` of
  `wxt.config.*`) is a production entry, and the config `modules` count as used.
- **@nuxtjs/i18n:** the Vue I18n config (`i18n.config.*`, at the root or in `i18n/`) is a
  production entry.

## Lit, FAST, Catalyst and Stencil

A web component library registers a class as a custom element by a decorator: the browser creates
it from its tag, so the class export is used without an import. These decorators make it used:
`@customElement` of `lit` (also `lit-element` and `@lit/reactive-element`) and of
`@microsoft/fast-element`, `@controller` of `@github/catalyst` (also as `@catalyst.controller`
through a namespace import) and `@Component` of `@stencil/core`. A class FAST registers with
`X.define(...)` is used in its own file already. Another export of the same file is still
reported.

With **Stencil** (`@stencil/core`), every `.tsx` file of the source folder (`srcDir` of
`stencil.config.*`, `src/` by default) and the `globalScript` are production entries; the specs
and e2e tests (`*.spec.*`, `*.e2e.*`) and the `setupFiles` of `testing` are test code. The
packages the stylesheets of the components (`styleUrl`, `styleUrls`) and the `globalStyle` (or a
`global-style` output target) load count as used in production. With the config, the package
counts as used.

In a file with JSX, an import named like a classic JSX factory (`React`, `h`, `Fragment`) is used
by the JSX: Stencil and Preact compile `<p />` to `h("p")`.

## Ember, Marko and @sveltejs/package

- **Ember** (`ember-cli`, `ember-source`): the resolver finds the app's files by their folder, so
  `app/app`, `app/router`, the components, routes, services, models, helpers, modifiers... of
  `app/` and everything in `addon/` are production entries; `ember-cli-build.js`, `config/*.js`,
  the blueprints, the `server/` mocks and the tests (`tests/test-helper.*`, `*-test.*`, the dummy
  app) are development ones. The app's modules are named after the package (`my-app/utils/x` is
  `app/utils/x`, `my-app/tests/...` is `tests/...`; `dummy/...` in an addon), and the in-repo
  addons of `ember-addon.paths` after theirs; the `main` of `ember-addon` is an entry. A `.gjs` or
  `.gts` file goes into the graph by its `import` statements (the `<template>` tags are left out),
  and it is found by those names without its extension. The modules of `ember-source`
  (`@ember/*`, `@glimmer/tracking`...) and Embroider's virtual ones are not packages to declare;
  `ember-source` and the classic addons installed count as used.
- **Marko:** the `import` statements of each `.marko` file go into the graph. The tags of a
  `components/` or `tags/` folder (their templates, `component.*` scripts and styles) are
  production entries, and the files a `marko-tag.json` names (`template`, `renderer`,
  `transform`...) too. An installed package with a `marko.json` is a tag library: it counts as
  used when a template has one of its tags, or always when its `marko.json` names no tag folder.
  `marko` counts as used.
- **@sveltejs/package:** what a published package exposes from the build (`exports`, `svelte`,
  `main`, `module`, in `dist/` or the `-o` of the script that runs `svelte-package`) is in the
  sources (`src/lib/` or `-i`): `dist/index.js` makes `src/lib/index.ts` an entry.
