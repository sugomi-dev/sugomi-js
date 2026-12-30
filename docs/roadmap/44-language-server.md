# 44. Language server

## Objetivo

Os achados só apareciam no terminal e no CI. O Knip tem extensão para editor; o prunr precisa
mostrar os achados no editor também, sem uma extensão para cada um.

## Escopo

- `prunr lsp`: um language server por stdio, que roda o check ao abrir e salvar arquivos e
  publica cada achado como diagnóstico.
- A mesma configuração do `prunr check`: `rules`, `ignore` e baseline.

## Feito

O `prunr lsp` publica cada achado na linha dele (ou na primeira linha do arquivo), os de
dependência no `package.json`, com a severidade das `rules`, o tipo do achado como código e
`prunr` como origem. Um arquivo que deixou de ter achados é limpo, e um check que não roda vira
uma mensagem na janela. A raiz é o `rootUri`, senão a primeira pasta do workspace, senão a pasta
atual. Não há extensão de VS Code: o [guia](../../apps/site/docs/pt-br/dead/editors.md) mostra a configuração no Neovim
e no Helix.

## Critérios de aceite

- [x] Testes conversam com o servidor: inicializam, recebem os diagnósticos, salvam um arquivo
  corrigido e veem o diagnóstico sumir; um check que não roda vira mensagem.
- [x] Um teste de ponta a ponta roda o `prunr lsp` por stdio até o editor sair.
