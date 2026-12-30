# Camadas

O `sugomi layers` acha os imports que vão contra as camadas de um projeto JavaScript ou TypeScript. Ele lê o mesmo grafo de módulos dos outros comandos do sugomi: `require()` e `import`, resolvidos como o Node.js e o TypeScript resolvem.

Declare as camadas na seção `layers` do `sugomi.json`:

```json
{
  "decisions": [
    { "id": "ADR-3", "title": "O domínio não faz I/O", "why": "ele é testado sem mocks" }
  ],
  "layers": {
    "order": [
      ["cronJobs", "scripts"],
      ["controller", "queue/consumers"],
      ["service", "queue"],
      ["repository", "external-services"],
      "domain",
      ["utils", "config"]
    ],
    "forbid": [
      {
        "id": "controller-via-service",
        "from": "controller",
        "to": "repository",
        "why": "um controller passa por um service"
      },
      {
        "id": "domain-no-io",
        "from": "domain",
        "to": "utils/logger.js",
        "packages": ["axios", "fs"],
        "exceptFrom": ["domain/invoice/statusTransition.js"],
        "decision": "ADR-3"
      }
    ],
    "allow": [{ "id": "utils-stand-alone", "from": "utils", "only": [], "packages": ["dayjs"] }],
    "reaching": [{ "id": "cron-not-db", "from": "cronJobs", "to": "repository", "level": "warn" }],
    "cycles": [{ "id": "no-loops", "roots": "service" }],
    "ignore": ["**/__mocks__/**"]
  }
}
```

## As regras

- **`order`** lista as camadas de cima para baixo. Um arquivo importa as camadas abaixo da sua, nunca uma acima. Uma lista põe camadas lado a lado, livres para importar uma à outra.
  - Uma camada é uma pasta, um arquivo ou um glob.
  - Um arquivo pertence à camada mais específica que o contém: `queue/consumers` vence `queue`.
  - Um arquivo em nenhuma camada não é checado contra a ordem.
  - Uma camada sem nenhum arquivo é um erro, o que pega uma pasta escrita errado.
- **`forbid`** lista imports que o projeto proíbe. Podem ser de arquivos (`to`) ou de pacotes (`packages`, em que `axios` inclui `axios/lib/x` e `fs` é `node:fs`).
  - `exceptFrom` deixa de fora quem importa, e `exceptTo`, arquivos importados.
  - Uma regra de `forbid` vence a ordem, então um import é reportado uma vez só.
  - `"dynamic": true` conta só os imports feitos com `import()`, e `"dynamic": false`, só os outros. Por exemplo, para páginas carregadas sob demanda: `{ "from": "src", "to": "src/pages", "dynamic": false }`. Um arquivo importado dos dois jeitos não é dinâmico.
  - `"unresolvable": true` reporta os imports de `from` que não chegam a nenhum arquivo, pacote ou módulo do Node: `{ "from": "src", "unresolvable": true }`.
  - `"packages": ["node:*"]` nomeia todos os módulos do Node, para manter uma camada livre do Node.js.
- **`allow`** lista só o que os arquivos de `from` podem importar: os arquivos de `only` e os do próprio `from`. Quando há `packages`, só esses pacotes também são permitidos.
- **`reaching`** lista arquivos que `from` não pode alcançar por meio de outros. O achado mostra a cadeia. Um import direto fica com o `forbid`.
- **`cycles`** lista pastas em que nenhum arquivo pode estar num ciclo de imports. Cada arquivo de um ciclo é reportado com o seu ciclo mais curto. `viaOnly` reporta só os ciclos em que todo arquivo está num dos seus caminhos (os ciclos que passam por um barrel: `["src/index.ts", "src/features"]`), e `viaNot`, só os ciclos sem nenhum arquivo dos seus caminhos (`["src/generated"]`).
- **`publicApi`** lista módulos que os arquivos de fora só podem importar pelos arquivos de entrada, como fazem o Sheriff e o eslint-plugin-boundaries. Os arquivos de um módulo importam uns aos outros livremente.

  ```json
  { "id": "features-have-a-public-api", "modules": "src/features/<f>", "entry": ["index.ts"] }
  ```

  - `modules` são pastas: `src/billing`, ou uma pasta de cada com uma captura (`src/features/<f>`) ou um `*`. Um `**` é um erro, porque não nomeia uma pasta só.
  - `entry` lista caminhos ou globs dentro do módulo: `index.ts`, `public/**`.
  - O achado nomeia o módulo e os arquivos de entrada: `imports src/features/cart/x.ts, past the public API of src/features/cart (index.ts)`.
- **`tags`** e **`tagRules`** traçam fronteiras por tag, como os `depConstraints` do Nx. `tags` dá tags aos arquivos de cada caminho, e um arquivo tem as tags de todos os caminhos que o contêm. Uma regra de `tagRules` diz o que os arquivos de uma tag podem importar, pelas tags do arquivo importado:

  ```json
  "tags": { "src/billing": ["scope:billing"], "src/ui": ["type:ui"], "src/util": ["type:util"] },
  "tagRules": [
    { "id": "ui-is-low", "tag": "type:ui", "onlyTags": ["type:ui", "type:util"] },
    { "id": "billing-not-admin", "tag": "scope:billing", "notTags": ["scope:admin"] }
  ]
  ```

  - Com `onlyTags`, o arquivo importado precisa de uma dessas tags. Um arquivo sem tag não tem nenhuma, como no Nx.
  - Com `notTags`, o arquivo importado não pode ter nenhuma dessas tags.
  - Arquivos que o mesmo caminho de `tags` contém importam uns aos outros livremente, como os de um projeto do Nx.
  - Uma tag que nenhum caminho de `tags` dá é um erro de configuração, o que pega um erro de digitação.
- **`owners`** traça as fronteiras entre times a partir do CODEOWNERS (em `.github`, na raiz ou em `docs`). Um arquivo não pode importar um que é de outros donos, exceto os arquivos de `shared`:

  ```json
  "owners": { "level": "warn", "shared": ["src/shared"], "why": "um time pergunta antes de depender de outro" }
  ```

  - Os donos de um arquivo são os da última linha do CODEOWNERS que casa com ele, como o GitHub lê. Um arquivo sem dono é livre, e um import dele também.
  - O achado nomeia os dois times: `imports src/admin/b.ts, owned by @org/admin, from a file owned by @org/billing`.
  - O id é `owners`, a não ser que você dê outro, e sem um CODEOWNERS a configuração é um erro.
- `forbid`, `allow` e `reaching` aceitam `whenDeclaring` e `whenNotDeclaring`: as diretivas com que um arquivo de `from` deve começar (qualquer uma delas) e com que não pode. Dois arquivos da mesma pasta podem ficar em lados opostos de uma fronteira traçada por uma diretiva, como o `"use client"` do React:

  ```json
  { "id": "a-client-component-never-reaches-the-database", "from": "app",
    "to": "src/db", "whenDeclaring": ["use client"] }
  ```
- **`ignore`** lista arquivos que não são checados nem contam como importados.
- **Capturas.** Uma pasta de `from` escrita `<name>` casa com qualquer pasta e dá um nome a ela. Em `to`, `exceptTo` e `only`, o mesmo `<name>` representa a pasta do arquivo que importa. Uma regra só mantém pastas irmãs separadas, inclusive uma nova:

  ```json
  { "id": "features-are-islands", "from": "src/features/<f>", "to": "src/features",
    "exceptTo": ["src/features/<f>", "src/features/shared"] }
  ```

  Uma captura é uma pasta ou um arquivo inteiro, antes de qualquer `**`. Todo caminho de `from` captura os nomes que `to`, `exceptTo` e `only` usam.

## O que toda regra aceita

Toda regra aceita os mesmos quatro campos:

| Campo | Significado | Padrão |
|---|---|---|
| `id` | o nome da regra no relatório | `forbid[0]` e assim por diante |
| `level` | `error`, `warn` ou `off` | `error` |
| `why` | o motivo que o relatório mostra | nenhum |
| `decision` | a [decisão](./decisions) que a regra mantém | nenhuma |

Todo import conta, inclusive os só de tipos: `import type` e o `import("./x")` de um tipo do JSDoc. Uma regra com `"includeTypeOnly": false` deixa os imports só de tipos de fora.

## Uso

```sh
sugomi layers                    # arquivo:linha imports alvo (regra, decisão), e o motivo de cada regra
sugomi layers --json             # { "findings": [{ "rule", "level", "file", "line", "message", "why", "decision" }] }
sugomi layers --github           # anotações do GitHub Actions
sugomi layers --summary          # a contagem de achados por regra
sugomi layers --level error      # só os erros (ou warn)
sugomi layers --paths 'src/**'   # só os achados nestes arquivos
sugomi layers --since main       # só os achados nos arquivos mudados desde uma ref do git
```

Os filtros mudam o que aparece, nunca o código de saída. O código de saída é:
- 0 sem erros (só avisos também passa);
- 1 com erros;
- 2 quando o próprio comando falha.
