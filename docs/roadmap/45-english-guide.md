# 45. Guia em inglês e migração do Knip

## Objetivo

O guia só existia em português, e quem chega do Knip não tinha onde ver o que muda. Para a
paridade com o Knip valer para quem migra, o guia precisa estar em inglês e ter uma página de
migração.

## Escopo

- O guia inteiro traduzido em `docs/guide/en/`, e o README em inglês apontando para ele.
- Uma página de migração: o que o `prunr init` traduz, as opções, a linha de comando e os achados
  lado a lado, e o que muda no comportamento.

## Feito

[`docs/guide/en/`](../../apps/site/docs/dead/) espelha o guia em português, e
[Migrating from Knip](../../apps/site/docs/dead/migrating-from-knip.md) traz o passo a passo, a tabela de
equivalências (com o que ainda não tem equivalente) e os números do benchmark.

## Critérios de aceite

- [x] Cada página do guia tem a versão em inglês, e o README em inglês aponta para elas.
