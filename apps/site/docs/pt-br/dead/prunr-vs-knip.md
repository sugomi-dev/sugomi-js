# prunr e Knip em números

Os dois rodaram nos mesmos 100 projetos open source do [corpus de validação](https://github.com/sugomi-dev/sugomi-js/blob/main/corpus/README.md)
(Express, webpack, Mocha, Nest, TanStack Query, ESLint...), cada um fixado num commit, com as
dependências instaladas, um projeto por vez, numa máquina Linux de 32 núcleos. Para reproduzir:

```sh
cargo build --release && node corpus/run.mjs --install --knip --jobs 1
```

## Tempo

| | prunr | Knip |
|---|---|---|
| Os 85 projetos em que os dois rodaram, somados | 2,6 s | 158 s |
| Mediana por projeto | 0,014 s | 1,61 s |
| webpack (27 mil arquivos fonte) | 0,64 s | 6,96 s |
| date-fns | 0,10 s | 4,74 s |
| Express | 0,01 s | 1,57 s |

O tempo do Knip inclui a partida do Node. A tabela de todos os projetos está no
[benchmark](https://github.com/sugomi-dev/sugomi-js/blob/main/docs/benchmark.md).

## Onde roda

O prunr rodou nos 100 projetos. O Knip executa as configurações das ferramentas para lê-las, e em
7 parou num erro ao carregar uma delas (ESLint, Vite, tRPC, TanStack Query, Excalidraw,
browserify, markdown-it); em outros 8 não rodou porque a instalação das dependências falhou. O
prunr lê as configurações sem executá-las e não precisa de `node_modules` para rodar.

## Ler sem executar

Para achar as entradas e os pacotes que as ferramentas carregam, o Knip carrega cada
configuração no Node e recebe o objeto pronto; o prunr faz o parse do arquivo e lê o que está
escrito nele (valores literais, `path.join`, `__dirname`, concatenações, template literals). É
uma escolha, com os dois lados:

- **O que o prunr ganha:** roda sem instalar nada, nunca para por causa de uma configuração (o
  Knip parou em 7 dos 100 projetos), não executa código do projeto (variáveis de ambiente,
  leitura de arquivos, rede) e leva milissegundos.
- **O que ele não vê:** o valor de uma configuração montada por código, como um plugin escolhido
  num `if` ou uma lista de entradas lida de uma pasta. Mesmo nelas, os caminhos citados como
  texto são lidos ([item 21 do roadmap](https://github.com/sugomi-dev/sugomi-js/blob/main/docs/roadmap/21-paths-in-runtime-configs.md)); o resto
  você declara em `entries`, em `dependencies.ignore` ou nas opções do plugin (`config` e
  `entry`, como as do Knip).

## Achados

Somando os 85 projetos em que os dois rodaram:

| | Os dois | Só o prunr | Só o Knip |
|---|---|---|---|
| Arquivos sem uso | 20.951 | 838 | 26.039 |
| Exports sem uso | 175 | 92 | 6.001 |
| Dependências sem uso | 492 | 112 | 474 |

As diferenças foram conferidas uma a uma ([benchmark](https://github.com/sugomi-dev/sugomi-js/blob/main/docs/benchmark.md#o-que-só-o-knip-aponta)):

- **O que só o Knip aponta** é, na maior parte, decisão de desenho ou uso que ele não vê:
  arquivos em pastas de fixtures de teste (cerca de 20 mil), arquivos que um test runner que ele
  não conhece roda (mais de 5 mil), exports usados no próprio arquivo, a interface de uma entrada
  publicada, e módulos usados inteiros (passados adiante, lidos por chave computada).
- **O que só o prunr aponta** inclui o que o Knip não segue: o CommonJS `const X = require(...)`
  seguido de `X.nome`, o `module.exports = { a, b }` com chaves sem uso, e os pacotes de um
  monorepo cujos workspaces ele não lê.

Cada falso positivo que essa conferência achou no prunr virou uma fixture e uma correção.

## O que o prunr tem a mais

- `sugomi dead why`: a cadeia de imports até uma entrada, quem usa um export, por que um pacote é
  usado.
- `--since <ref>`, baseline e `--workspace <pasta>` para adotar num código existente.
- `sugomi dead fix --test-only`, que apaga o que só os testes usam e lista os imports de teste que
  quebram.
- `misplaced-dependency` (em `dependencies`, mas só os testes usam) e `circular-import`.
- `namespace-export`, o equivalente ao `nsExports`, separa o que só o modo conservador mantém
  vivo: o Knip reporta esses exports por padrão, o prunr só quando pedido.
- Roda sem `node_modules` e sem executar as configurações ([Ler sem executar](#ler-sem-executar)).

## Plugins

O prunr cobre as ferramentas dos 223 plugins do Knip (a lista está em
[Frameworks](frameworks.md)), lendo as configurações sem executá-las. Alguns leem menos que no
Knip, porque o que falta só aparece executando a configuração ou exige um compilador: os blocos
`class` e `<script>` dos templates do Marko, o `importSync` do Ember, os `includes` do Taskfile, as
opções em objeto de uma configuração YAML, e as opções que só a linha de comando passa (o `--dir`
do `mastra dev`, o `--app` do `cdk`).

## O que o Knip tem a mais

- O `--cache`, que no prunr não faz falta: um check leva milissegundos.
- As opções de plugin além de `config` e `entry` (o `project` de cada um).

Veja também [Migrando do Knip](migrating-from-knip.md).
