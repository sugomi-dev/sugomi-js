# Editores

`sugomi dead lsp` é um language server: fala o protocolo LSP por stdin e stdout, e qualquer editor com
cliente LSP mostra os achados como diagnósticos. No VS Code, uma extensão pequena só o inicia.

- **Quando roda:** ao iniciar, e cada vez que o editor abre ou salva um arquivo, o servidor roda
  o check no projeto inteiro (alterações ainda não salvas não contam).
- **Com a mesma configuração:** o `sugomi.json` do projeto vale como no `sugomi dead`, com as
  `rules`, o `ignore` e o baseline: o que o baseline já tem não aparece.
- **Onde aparece:** cada achado fica na linha dele, ou na primeira linha do arquivo quando não tem
  linha (um `unused-file`). Os achados de dependência ficam no `package.json`, e os de catálogo
  no `pnpm-workspace.yaml`.
- **Como aparece:** a severidade é erro ou aviso, como as `rules` mandam; o código do diagnóstico
  é o tipo do achado (`unused-export`) e a origem é `prunr`. Um arquivo que deixou de ter achados
  é limpo.
- **Quando não roda:** um `sugomi.json` ausente ou inválido vira uma mensagem na janela do editor
  (`prunr: ...`), em vez de diagnósticos.
- **Correções rápidas:** na linha de um achado, o editor oferece "Fix with prunr", que faz o que o
  `sugomi dead fix` faria só com aquele achado (tira o export ou o import, apaga o arquivo, edita o
  `package.json`), e, para um export, tipo ou arquivo sem uso, ignorá-lo com um comentário
  `sugomi-ignore-next-line` ou `sugomi-ignore-file`. O que só os testes usam não tem correção, como
  no `sugomi dead fix`.
- **Ao passar o mouse:** sobre um arquivo, export ou dependência reportado, aparece o que o
  `sugomi dead why` diz dele: quem o usa, ou que ninguém usa.

A raiz do projeto é a pasta que o editor abriu (o `rootUri`, ou a primeira pasta do workspace);
sem nenhuma, a pasta onde o servidor foi iniciado. Ela precisa ter o `sugomi.json`.

O comando é `npx sugomi dead lsp` (ou o caminho do binário). Os exemplos abaixo são um ponto de
partida: ajuste os tipos de arquivo e o comando ao seu projeto.

## VS Code

Instale a extensão [prunr](https://marketplace.visualstudio.com/items?itemName=sugomi-dev.prunr)
do Marketplace (`ext install sugomi-dev.prunr`). Ela só inicia o `sugomi dead lsp` num workspace com
`sugomi.json`. Cada release também anexa o `prunr.vsix` à
[página da release](https://github.com/sugomi-dev/sugomi-js/releases), para instalar com "Extensions:
Install from VSIX...". A configuração `prunr.path` aponta para um binário; vazia, roda o prunr do
projeto com `npx`.

## Neovim

No Neovim 0.11 ou mais novo, com a API nativa:

```lua
vim.lsp.config("prunr", {
  cmd = { "npx", "sugomi", "dead", "lsp" },
  filetypes = { "javascript", "javascriptreact", "typescript", "typescriptreact", "json", "yaml" },
  root_markers = { "sugomi.json" },
})
vim.lsp.enable("prunr")
```

## Helix

No `languages.toml`, declare o servidor e acrescente-o às linguagens que você usa. A lista
`language-servers` de uma linguagem substitui a padrão, então repita os servidores que já usa:

```toml
[language-server.prunr]
command = "npx"
args = ["sugomi", "dead", "lsp"]

[[language]]
name = "typescript"
language-servers = ["typescript-language-server", "prunr"]

[[language]]
name = "javascript"
language-servers = ["typescript-language-server", "prunr"]
```

## Outros editores

Qualquer cliente LSP genérico serve: configure o comando `npx sugomi dead lsp`, com a raiz na pasta do
`sugomi.json`.
