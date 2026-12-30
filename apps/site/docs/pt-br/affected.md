# Até onde uma mudança chega

**Lista os arquivos e testes que uma mudança afeta.** Ele segue os imports de trás para a frente, a partir dos arquivos que você mudou: os próprios, e cada arquivo que importa um deles, direto ou por meio de outros.

```console
$ npx sugomi affected --since main --tests
src/routes/users.test.js
test/integration/billing.test.js
```

- **CommonJS e ESM por igual:** um `require()` dentro de um objeto, de uma atribuição, de uma chamada (`require('./routes')(app)`) ou de uma função conta tanto quanto um `import` no topo.
- **Monorepos, instalados ou não:** um pacote do repositório importado pelo nome (`@acme/domain/src/invoice`) é seguido até os seus arquivos, mesmo num checkout sem `node_modules`: workspaces do npm, do yarn e do bun, pnpm, lerna e rush.
- **Sem cache para manter:** o grafo inteiro é lido a cada execução, em paralelo. Um monorepo de 17 mil arquivos leva cerca de um segundo.

## Uso

```console
$ sugomi affected [<file>...] [--since <ref>] [--tests] [--json]
```

| Opção | O que faz |
|---|---|
| `<file>...` | os arquivos mudados, a partir da pasta atual |
| `--since <ref>` | os arquivos que a branch mudou desde que saiu de `<ref>`: commitados, no stage, fora dele e não rastreados |
| `--tests` | só os testes: `test/`, `tests/`, `__tests__/`, `__mocks__/`, `*.test.*`, `*.spec.*` |
| `--json` | `{"changed": [...], "unknown": [...], "affected": [...]}`, para uma ferramenta ou um agente |

Um arquivo mudado que não é código-fonte (um `.md`, um `.json`, um arquivo apagado) é reportado como `unknown` (na saída de erro, sem o `--json`): o que depende dele não é seguido.

Rode na raiz do projeto. Código de saída: 0 quando lista o que a mudança afeta, 2 num erro.

## Rodar só os testes que a branch afeta

Com o Jest:

```console
$ npx jest $(npx sugomi affected --since main --tests)
```

Com o Vitest:

```console
$ npx vitest run $(npx sugomi affected --since main --tests)
```

Uma lista vazia quer dizer que nenhum teste importa o que a branch mudou. No CI, proteja a chamada (`[ -n "$tests" ] && npx jest $tests`), para não rodar a suíte inteira por engano.
