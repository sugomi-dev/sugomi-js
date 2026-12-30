# Primeiros passos

O sugomi lê cada `require()` e `import` de um projeto JavaScript ou TypeScript, resolve cada um como o Node.js e o TypeScript resolvem, e responde perguntas sobre o grafo que sai daí: o que nada usa, quais imports atravessam uma fronteira, até onde uma mudança chega.

Ele nunca executa o seu código, nem as configs das suas ferramentas.

## Instalar

```sh
npm i -D sugomi   # ou pnpm add -D / yarn add -D / bun add -d
```

O projeto se chama sugomi-js, e o pacote e o comando são `sugomi`. Ele roda no Linux e no macOS (x64 e arm64) e no Windows (x64). Não há script de instalação: o npm baixa só o binário da sua plataforma.

## Achar o que nada usa

```sh
npx sugomi dead init   # escreve o sugomi.json, a partir do package.json
npx sugomi dead
```

O `init` deduz onde o programa começa. Confira as `entries` que ele escreveu antes de confiar no resultado: tudo o que elas alcançam está vivo, e o resto é reportado.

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

Não tem certeza de que dá para apagar? Pergunte por que está vivo:

```console
$ npx sugomi dead why src/money.js
src/money.js is used in production:
  src/index.js (entry)
  -> src/money.js (src/index.js:4)
```

A página do [`sugomi dead`](./dead/) tem o resto: o que cada achado significa, como apagar, e como adotar num projeto com muitos achados.

## Ver até onde uma mudança chega

Este não precisa de configuração:

```console
$ npx sugomi affected src/money.js
src/index.js
src/invoices.js
src/money.js
```

Com `--since main --tests`, ele lista [só os testes que a sua branch afeta](./affected).

## Para onde ir agora

| Você quer | |
|---|---|
| Proibir imports entre partes do projeto | [Camadas](./layers) |
| Exigir um spec, um nome ou um arquivo em cada pasta | [Convenções](./conventions) |
| Mover uma pasta sem quebrar imports | [Mover arquivos](./impact) |
| Desenhar os módulos no seu README | [Mapa de módulos](./map) |
| Manter o `.env.example` em dia | [Variáveis de ambiente](./env) |
| Barrar no pull request só os problemas novos | [No CI](./ci) |
| Manter um agente de IA dentro das regras | [Agentes de IA](./agents) |
