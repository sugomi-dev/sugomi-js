# Comandos

O `sugomi <comando> --help` mostra todas as opções de um comando.

## Código morto e dependências

| | |
|---|---|
| [`dead`](./dead/) | Arquivos, exports, tipos e dependências que nada usa |
| [`dead fix`](./dead/fix) | Apaga o que está morto |
| [`dead why`](./dead/checks#por-que-algo-esta-vivo-sugomi-dead-why) | Por que algo está vivo |
| [`dead init`](./dead/configuration) | Escreve um `sugomi.json` |
| [`dead baseline`](./dead/ci#adotando-num-codigo-legado) | Aceita os achados de hoje |
| [`dead lsp`](./dead/editors) | Um servidor de linguagem, para editores |
| [`env`](./env) | Variáveis que o código lê e o `.env.example` não documenta |
| [`licenses`](./licenses) | Dependências cuja licença o projeto não permite |

## Arquitetura

| | |
|---|---|
| [`check`](./check) | Todas as regras de `layers`, de `conventions` e os limites |
| [`layers`](./layers) | Imports que vão contra as camadas |
| [`conventions`](./conventions) | Estrutura, nomes, specs e chamadas |
| [`decisions`](./decisions) | Os motivos por trás das regras |
| [`baseline`](./baseline) | Aceita os achados de hoje |
| [`doctor`](./check#a-config-quer-dizer-o-que-voce-pensa-sugomi-doctor) | Se a config quer dizer o que você pensa |
| [`explain`](./check#para-que-serve-esta-regra-sugomi-explain) | Para que serve uma regra ou uma decisão |

## Mudanças

| | |
|---|---|
| [`affected`](./affected) | Arquivos e testes que uma mudança alcança |
| [`impact`](./impact) | O que muda ao mover um arquivo, e a própria mudança |
| [`orphans`](./impact#esta-pasta-tem-motivo-para-existir-sugomi-orphans) | Quem importa cada pasta |
| [`diff`](./diff) | O que uma branch mudou no grafo |
| [`map`](./map) | O grafo como diagrama |
| [`metrics`](./metrics) | O acoplamento de cada módulo |
| [`hotspots`](./metrics#onde-uma-mudanca-e-arriscada-sugomi-hotspots) | Os arquivos que mais mudam e são os mais complexos |

## Agentes e configuração

| | |
|---|---|
| [`hooks`](./agents#os-hooks) | Instala ou remove os hooks de um agente |
| `hook` | O que esses hooks rodam. Você não o chama. |
| [`mcp`](./agents#o-servidor-mcp) | O servidor MCP |
| [`agent-guide`](./agents#sem-hooks-nem-mcp) | Todas as regras, num resumo para um agente |
| [`describe`](./agents#sem-hooks-nem-mcp) | As regras que valem para um caminho |
| [`scaffold`](./agents#sem-hooks-nem-mcp) | A forma que um arquivo novo deve ter |
| [`init`](./migrating#archwarden) | O `sugomi.json` a partir de uma config do archwarden |
| [`schema`](./configuration) | O JSON Schema do `sugomi.json` |
