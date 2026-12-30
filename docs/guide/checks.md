# Achados

O prunr lê cada arquivo uma única vez, monta um grafo de módulos a partir das entradas e roda
todas as verificações sobre esse mesmo grafo.

| Achado | Quando |
|---|---|
| `unused-file` | Nenhuma entrada de produção alcança o arquivo. Se só os testes o alcançam, a linha diz `(only tests use it)`: apague-o junto com os testes. |
| `unused-export` | Nenhum arquivo de produção usa o export, nem o próprio arquivo onde ele está. Métodos estáticos de uma classe exportada contam como exports (`Invoice.total`). Também marca `(only tests use it)`. |
| `unused-type` | Um tipo (`type`) ou interface exportado que nenhum arquivo de produção usa, nem o próprio arquivo. Um valor com o mesmo nome (`interface C` junto de `class C`) continua `unused-export`. Também marca `(only tests use it)`. |
| `unused-enum-member` | Nenhum arquivo de produção lê o membro de um enum exportado (`Color.Blue`), nem o próprio arquivo. Ler o enum inteiro (`Object.values(Color)`, `Color[chave]`, passá-lo adiante) usa todos os membros. Também marca `(only tests use it)`. |
| `unused-class-member` | Um método público de uma classe exportada (`Cart.legacyTotal`) que nenhum arquivo de produção chama. Sem tipos, a análise é conservadora: qualquer leitura de uma propriedade com o mesmo nome, em qualquer objeto (`cache.clear()`), conta como uso. Ficam de fora os métodos de uma classe que estende ou implementa outra (podem ser chamados pelo que sobrescrevem), os com decorator, os privados e protegidos, o `constructor`, os de nome convencional (`toString`, `toJSON`, `then`...), os de uma classe sem uso (já reportada inteira) ou de uma entrada, e todos os de um pacote publicado: lá, uma classe que o código alcança pode chegar a quem instala o pacote. Também marca `(only tests use it)`. |
| `namespace-export` | Desligado por padrão: ligue com `rules` ou `--include namespace-export`. Um export que nenhum arquivo cita pelo nome e que só está vivo porque o módulo é usado inteiro por um namespace (`import * as ns` passado adiante, `Object.keys(ns)`, `ns[chave]`), como o `nsExports` e o `nsTypes` do Knip. Pode estar vivo de verdade (uma tabela lida por chave), por isso não sai sem pedir, e o `sugomi dead fix` não mexe nele. |
| `duplicate-export` | Dois ou mais exports ESM de um arquivo são o mesmo binding (`export { format, format as formatDate }`): quem importa escolhe um nome, e os outros são interface à toa. `default` junto de um nome (`export default a; export { a }`) não conta, nem os exports de uma entrada (os `GET` e `POST` de uma rota, um apelido de compatibilidade de uma lib) ou de um objeto CommonJS, que costuma ser uma tabela. Um `sugomi-ignore-next-line` antes de um dos nomes mantém o apelido. |
| `unused-import` | Um `require` ou `import` declara um binding que o arquivo nunca usa (`const x = require("./x")`, uma propriedade desestruturada, `import { a } from "./x"`). Um `require("./x");` ou `import "./x";` sozinho, por efeito colateral, não conta. |
| `unused-ignore` | Um comentário `sugomi-ignore-next-line` ou `sugomi-ignore-file` não impede nenhum achado. Veja [Ignorar no código](ignore.md). |
| `unused-dependency` | O pacote está em `dependencies` ou `devDependencies`, mas nenhum arquivo o importa, nenhum script do `package.json` o roda e nenhum pacote usado o exige como `peerDependencies`. |
| `misplaced-dependency` | O pacote está em `dependencies`, mas só os testes o importam: ele pertence a `devDependencies`. |
| `missing-dependency` | O arquivo importa um pacote que nenhum `package.json` acima dele declara: o do pacote, o da raiz, ou um aninhado com dependências próprias (um harness de testes em `tests/smoke/package.json`), como o Node procura em cada pasta acima do arquivo. Os módulos nativos do Node (`fs`, `node:fs`) e do Bun (`bun`, `bun:test`), os especificadores com esquema (`data:...`, `virtual:...`) e os pacotes que o repositório versiona em `node_modules` (um helper em `test/node_modules/`) não contam. |
| `missing-binary` | Um script do `package.json` roda um binário (`eslint`, `c8`) que só um pacote não declarado fornece: ele está em `node_modules` como dependência de outro pacote, e pode sumir com ele. O comando que nenhum pacote instalado fornece é do sistema (`git`, `docker`) e não conta, nem o que um runner baixa (`npx x`, `pnpm dlx x`). Precisa das dependências instaladas. |
| `unused-catalog-entry` | Uma entrada do `catalog:` (ou de um catálogo nomeado em `catalogs:`) do `pnpm-workspace.yaml` que nenhum `package.json` do repositório pega com `"catalog:"`, `"catalog:default"` ou `"catalog:<nome>"`, em nenhum campo de dependências. Sai como `lodash`, ou `react (catalog legacy)` num catálogo nomeado, na linha da entrada no `pnpm-workspace.yaml`. O `--production` deixa de fora. |
| `optional-peer-import` | Aviso: código de produção importa um pacote que o `package.json` declara só como peer opcional (`peerDependenciesMeta`), e não em `dependencies`: quem instala o pacote pode não tê-lo. Sai como `src/index.js: pg, an optional peer dependency`, na linha do import. Só conta o import que carrega o pacote junto com o arquivo: um `require` dentro de um `try` ou de uma função, um `import()` e um import só de tipos são o jeito normal de usar um peer opcional, e não são reportados. |
| `circular-import` | Há um ciclo de `require` ou `import`. Cada grupo de arquivos em ciclo é reportado uma vez, pelo caminho mais curto. Imports só de tipo (`import type`) não contam: somem na compilação. |
| `unparsed-file` | **Aviso:** um arquivo que o grafo alcança não faz parse (um erro de sintaxe, ou uma sintaxe que o prunr não lê, como Flow). O que ele importa e exporta fica desconhecido, então o resto do grafo pode estar incompleto. Não falha o check. Um arquivo quebrado que nada alcança (uma fixture de teste com erro de propósito) é só `unused-file`. |
| `unresolved-require` | **Aviso:** um `require` com caminho dinâmico (`require(nome)`), com um padrão que não alcança nenhum arquivo ou que aponta para um arquivo que não existe. Não falha o check. |

Os arquivos de uma pasta de fixtures de uma pasta de teste (`test/fixtures/`, `__tests__/__fixtures__/`,
`test/samples/`) são dados que os testes leem: o que eles importam conta como uso, mas nada
neles é reportado.

Cada tipo de achado tem uma severidade que as `dead.rules` do `sugomi.json` mudam (`error`, `warn` ou
`off`), e o `ignore` deixa de fora os achados de arquivos gerados
([Configuração](configuration.md)).
Para conferir enquanto edita, `sugomi dead --watch` olha os arquivos do projeto a cada 300 ms e
imprime um relatório novo a cada mudança (um `sugomi.json` inválido no meio da edição sai como erro
e a vigia continua; ela termina quando o `sugomi.json` some). No editor, o
[language server](editors.md) faz o mesmo a cada vez que você salva.

Para uma rodada só, `sugomi dead --include unused-file,unused-export` reporta só esses tipos e
`--exclude circular-import` tira um; as duas opções aceitam uma lista separada por vírgulas e
podem se repetir. Um tipo desconhecido é erro (código `2`).

Teste não mantém código vivo: o que só os testes usam está morto em produção. Um arquivo que
nem produção nem testes alcançam não gera outros achados nem mantém nada vivo. No JSON, os
achados que só os testes usam têm `"testOnly": true`.

Um pacote que outro pacote usado exige em `peerDependencies` (o `@tiptap/pm` do
`@tiptap/react`, o `vite` do `@vitejs/plugin-react`) é usado do mesmo jeito que ele: em produção,
se o outro é usado em produção, e só nos testes, se o outro só é usado nos testes. Os peers são
lidos do `package.json` instalado em `node_modules`, inclusive os opcionais.

Na dúvida, o prunr é conservador: quando o resultado de um `require` é passado adiante ou
acessado por chave computada, o módulo inteiro conta como usado. É melhor deixar passar um
export morto do que reportar um vivo. O que dá para provar não conta: uma chave literal
(`ns["a"]`, ``ns[`a`]``) usa só o `a`, e testar o módulo (`typeof ns`, `!ns`, `ns == null`,
`if (ns)`) não lê export nenhum. O `namespace-export` mostra o que só o modo conservador mantém
vivo.

## Por que algo está vivo: `sugomi dead why`

`sugomi dead why` responde com o mesmo grafo do check, antes de você apagar (ou manter) algo:

```console
$ sugomi dead why src/money.js
src/money.js is used in production:
  src/index.js (entry)
  -> src/money.js (src/index.js:4)

$ sugomi dead why src/money.js:Money.format
src/money.js: Money.format is used by:
  src/invoices.js:1 (production)

$ sugomi dead why express
express is used by:
  src/index.js:1 (production)
```

- Um arquivo: a cadeia mais curta de imports desde uma entrada de produção, ou desde um teste
  quando só os testes o alcançam; se nada o alcança, quem o importa.
- `arquivo:export` (com `.` para um método estático, `Money.format`): os arquivos que o usam,
  cada um marcado `production`, `test` ou `unreached`, e `through <arquivo>` quando o uso chega
  por um arquivo que reexporta. Também diz quando o export é de uma entrada (a interface dela)
  ou usado no próprio arquivo, os dois casos que não são reportados (o segundo, a menos que
  `exports.reportUsedInFile` esteja ligado).
- Um pacote: os arquivos que o importam, os scripts que o rodam, as ferramentas e frameworks
  que o carregam e os pacotes que o exigem como peer. Um `@types/x` fica enquanto `x` é usado.

## Folhas de estilo

Um arquivo que importa uma folha de estilo (`import "./globals.css"`, também `.scss`, `.sass`,
`.less` e `.pcss`) usa os pacotes que ela carrega:

```css
@import "tailwindcss";
@import url("normalize.css");
@plugin "daisyui";
@import "./fonts.css"; /* lida também, e os pacotes dela contam */
```

- Contam `@import`, `@use`, `@forward`, `@plugin`, `@reference` e `@config`, com aspas ou
  `url(...)`, fora de comentários.
- Um nome sem `./` que aponta para um arquivo ao lado da folha (`@import "variables"`, o parcial
  `_mixins.scss` do Sass) é local, como no Sass e no `postcss-import`; senão é um pacote. O `~`
  do webpack é ignorado, e endereços (`https://...`) e módulos do Sass (`sass:math`) ficam de
  fora.
- O uso é do mesmo tipo do arquivo que importa: produção ou teste.

## `require` dinâmico

Um `require` montado em tempo de execução a partir de um caminho relativo vira um padrão:
`` require(`./handlers/${nome}`) `` e `require("./handlers/" + nome)` usam, inteiros, todos os
arquivos de `handlers/` (cada `${...}` vale um trecho sem `/`, e uma pasta vale pelo seu
`index`).

## ESM e TypeScript

Arquivos `.js`, `.cjs`, `.mjs`, `.jsx`, `.ts`, `.cts`, `.mts` e `.tsx` entram no mesmo grafo.
Arquivos `.d.ts` ficam de fora, menos os que um pacote publica escritos à mão: o `src/index.d.ts`
de um `"types": "./lib/index.d.ts"` (no campo `types` ou na condição `types` do `exports`) é
entrada, e o que ele exporta ou reexporta é a interface do pacote. Os imports dele são só de
tipos, e um que não resolve (uma pasta de build) não é reportado. Um `.ts` que só declara tipos,
entre eles os de um módulo ou do escopo global (`declare module "koa" { ... }`,
`declare global { ... }`), é usado sem nenhum import: o TypeScript o lê sozinho. Um arquivo ESM
pode importar um CommonJS e vice-versa:

- O `default` importado de um arquivo CommonJS é o `module.exports`, como no Node.
- `import`, `import type`, `import()` com caminho estático, `import x = require()`, `export`,
  `export default`, `export =` e os métodos estáticos de classes exportadas são lidos como no
  CommonJS. Tipos e interfaces exportados sem uso são `unused-type`, e enums, `unused-export`.
- `export { a } from`, `export * from` e `export * as ns from` repassam o uso para o arquivo de
  origem, e o export morto é reportado onde é definido, não no barrel. Os reexports de uma
  entrada de produção contam como usados: são a interface dela.
- Um tipo JSDoc `import("./x").Nome` (em `@param`, `@type`, `@typedef`...) usa `Nome` de `./x`,
  e `import("./x")` sem membro usa o módulo inteiro: um arquivo só de tipos JSDoc não é
  `unused-file`. Como imports só de tipo, eles não formam `circular-import`.
- A resolução segue o TypeScript: `./a.js` acha o `a.ts`, e valem os `paths` do `tsconfig.json`
  e os `imports` (`#interno`) do `package.json`.
- `@types/x` conta como usado quando `x` é usado; `@types/node`, quando o projeto tem TypeScript
  ou usa um módulo do Node. Importar `x` com só o `@types/x` declarado não é
  `missing-dependency`.

## Limitações

- **Um reexport que ninguém usa não é reportado** quando o export de origem tem outro uso: o
  achado fica onde o export é definido.
- **Dependências citadas só na configuração de uma ferramenta que o prunr não conhece**
  aparecem como `unused-dependency`. As das ferramentas da lista em [Frameworks](frameworks.md)
  (os plugins do ESLint, os presets do Babel...) são lidas; para as outras, use
  `dependencies.ignore`, ou aponte a configuração com as opções do plugin
  ([Configuração](configuration.md#opções)) quando ela está fora do lugar de sempre.
