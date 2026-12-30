# Convenções

O `sugomi conventions` checa as convenções de um projeto JavaScript ou TypeScript que não são sobre imports. Imports ficam com o [`sugomi layers`](./layers). As convenções cobrem:
- que pastas e arquivos um diretório pode ter, e quais ele deve ter;
- o spec que cada unidade precisa;
- o nome que cada arquivo exporta;
- a chamada que cada arquivo faz;
- os arquivos que só repassam outro;
- as capacidades que só algumas pastas podem usar.

Declare as regras na seção `conventions` do `sugomi.json`:

```json
{
  "conventions": {
    "skipDirs": { "prefixes": ["_"] },
    "ignore": ["**/build/**"],
    "rules": [
      {
        "type": "structure",
        "id": "entity-shape",
        "roots": "src/domain/*",
        "allowedSubfolders": ["calcs", "types"],
        "warnSubfolders": ["services"]
      },
      { "type": "presence", "id": "package-declares-itself", "roots": "packages/*", "require": ["package.json"] },
      {
        "type": "spec-pair",
        "id": "calcs-need-specs",
        "roots": "src/domain/*",
        "subfolders": ["calcs"],
        "specMarkers": ["unit.spec"],
        "skipTypeOnly": true,
        "requireNonEmptySpec": true
      },
      {
        "type": "naming",
        "id": "repository-names",
        "roots": "src/repositories/*",
        "dirPattern": "^(?<entity>\\w+)$",
        "filePattern": "^(?<action>[a-z-]+)\\.ts$",
        "mustExport": {
          "kind": ["function", "arrow"],
          "name": "{{pascal(entity)}}{{pascal(action)}}Repository"
        }
      },
      {
        "type": "call-obligation",
        "id": "routes-expose-a-use-case",
        "roots": "src/http/**",
        "filePattern": "^(get|post)\\.ts$",
        "mustCall": { "symbol": "useCaseRoute", "importedFrom": "./use-case-route" }
      },
      { "type": "no-passthrough", "id": "no-facades", "roots": "src/**" },
      {
        "type": "chokepoint",
        "id": "env-read-once",
        "roots": "src/**",
        "callee": ["process.env"],
        "onlyIn": "src/config"
      }
    ]
  }
}
```

## Onde uma regra vale

Os `roots` de uma regra selecionam **diretórios**:
- `src/*` é cada pasta de `src`;
- `src/**` é `src` e todas as pastas abaixo dela.

A regra então olha o que há dentro de cada um desses diretórios.

## Os tipos

| Tipo | O que ele pede |
|---|---|
| `structure` | As pastas que um diretório pode ter: `allowedSubfolders` (em que `[]` quer dizer nenhuma) ou `subfolderPatterns`. `warnSubfolders` são uma dívida tolerada. Os arquivos devem casar com um dos `filenamePatterns`. As pastas que `skipDirs` nomeia ficam de fora. |
| `presence` | Os arquivos que um diretório deve ter (`require`, e `requireAny` como regex) e os que não pode ter (`forbid`). |
| `spec-pair` | Cada arquivo-fonte de `subfolders` tem um spec `<name>.<marker>.<ext>`, ao lado dele ou em `specDirs`. `skipTypeOnly` pula arquivos que só exportam tipos; `requireNonEmptySpec` pede que o spec chame `it` ou `test`. |
| `naming` | Cada arquivo que casa com `filePattern` exporta o nome `mustExport.name`, montado com os grupos de `filePattern` e `dirPattern`. O export deve ser de um `kind`, com uma `annotation` opcional. Formatos disponíveis: `pascal`, `camel`, `kebab`, `snake`, `constant`, `upper`, `lower`, `raw`. |
| `call-obligation` | Cada arquivo chama `mustCall.symbol`, importado de `mustCall.importedFrom`. `whenImporting` limita a regra aos arquivos que importam certos arquivos; `except` deixa arquivos de fora. |
| `no-passthrough` | Nenhum arquivo só repassa outro módulo (`forms`: `reexport`, `alias`, `wrapper`). Com `allowPartial: false`, cada repasse é reportado. |
| `chokepoint` | Só os diretórios de `onlyIn` chamam ou leem `callee` (`process.env` cobre `process.env.HOME`) ou renderizam os elementos JSX de `renders`. |
| `pair` | Cada arquivo que casa com `filePattern` tem o par `mustExist`, um caminho a partir da pasta dele (`notes.md`, `../lesson.md`). Os arquivos de `ignoreFiles` (globs) não precisam. |
| `mirror` | Cada arquivo que casa com `filePattern` tem um correspondente em `mustExist`, um caminho a partir da raiz do projeto montado com os grupos de `filePattern`, `{{raw(dirname)}}` (a pasta do arquivo) e `{{raw(subpath)}}` (as pastas da raiz da regra até o arquivo): `test/{{raw(subpath)}}/{{raw(name)}}.test.ts`. Os arquivos de `ignoreFiles` (globs: `**/types.ts`) não precisam. |
| `frontmatter` | Cada documento que casa com `filePattern` tem um frontmatter YAML entre `---` com as chaves de `require`, cada chave de `oneOf` com um valor da sua lista, e cada chave de `equals` com o valor do seu modelo (`{{raw(dirname)}}`). Os valores são comparados como texto. |
| `metadata` | O cabeçalho de cada arquivo-fonte (os comentários acima da primeira instrução) declara valores `// sugomi-<key>: value`: `require`, `oneOf` e `equals` como em `frontmatter`. As chaves de `deadline` têm um dia, `YYYY-MM-DD`, que não pode ter passado (hoje em UTC, ou `--as-of`). Uma declaração abaixo da primeira instrução é reportada, e também uma chave declarada duas vezes. |
| `export-shape` | O que cada arquivo expõe: nenhum default (`forbidDefault`), no máximo `maxExports` exports de execução (tipos e interfaces não contam), e toda função exportada declarando um tipo de retorno que casa com um dos `mustReturn`. |
| `frozen` | Nenhum arquivo pode ser acrescentado: cada arquivo é um achado, então rode `sugomi baseline` para aceitar os de hoje. |
| `call-matches-export` | Cada chamada `callee("name")` nos roots (argumento `argument`, a partir de 0) nomeia um export de um arquivo de `declaredIn`; com `reportUncalled`, cada export que nenhuma chamada nomeia também é reportado. Um argumento que não é literal é pulado. |

## O que toda regra aceita

Toda regra aceita um `id`, um `level` (`error`, `warn` ou `off`), um `why` e a [`decision`](./decisions) que ela mantém.

Toda regra também aceita `whenImporting` (globs de arquivos) e `whenImportingPackages` (nomes de pacotes). Com eles, a regra vê só os arquivos que importam um deles, e uma regra sobre diretórios (`structure`, `presence`) vê só os diretórios que contêm um arquivo assim. Um import que não é resolvido não importa nada, então um arquivo cujo import da pasta não é resolvido fica fora da regra.

## Uso

```sh
sugomi conventions                    # arquivo:linha mensagem (regra, decisão), e o motivo de cada regra
sugomi conventions --json             # { "findings": [...] }
sugomi conventions --github           # anotações do GitHub Actions
sugomi conventions --summary          # a contagem de achados por regra
sugomi conventions --level error      # só os erros (ou warn)
sugomi conventions --paths 'src/**'   # só os achados nestes arquivos
sugomi conventions --since main       # só os achados nos arquivos mudados desde uma ref do git
sugomi conventions --as-of 2027-01-15 # conta os prazos de metadata a partir deste dia
```

Os filtros mudam o que aparece, nunca o código de saída. O código de saída é:
- 0 sem erros;
- 1 com erros;
- 2 num erro do comando.
