# 49. O que a comparação com o Knip ainda listava

## Objetivo

Depois do [item 48](48-strict-and-knip-plugins.md), a [comparação com o
Knip](../../apps/site/docs/pt-br/dead/prunr-vs-knip.md) ainda listava o relatório de exports em namespaces, e o guia de
migração tinha linhas "No equivalent" para as opções de plugin, o `entry` negado e o `--watch`.
Este item fecha essas lacunas, diminui o modo conservador onde dá para provar o uso e corrige uma
limitação que a documentação mantinha depois de os plugins a resolverem.

## Feito

### Menos modo conservador

O que dá para provar deixou de usar o módulo inteiro:

- uma chave computada literal (`ns["a"]`, ``ns[`a`]``) usa só o `a`;
- testar o módulo (`typeof ns`, `!ns`, `void ns`, `ns == null`, `if (ns)`, `ns ? a : b`) não lê
  export nenhum.

No corpus, a saída não mudou: os 3.817 exports que a triagem do item 33 classificou como "o
módulo inteiro é usado" são, na maior parte, as tabelas do mysql e do mysql2 lidas por uma chave
que só existe em tempo de execução (`ErrorCodeToName[code]`), e continuam vivos.

### `namespace-export`

O equivalente ao `nsExports` e ao `nsTypes` do Knip: um export que nenhum arquivo cita pelo nome,
vivo só porque o módulo é usado inteiro por um namespace (passado adiante, `Object.keys(ns)`,
`ns[chave]`, um `Object.create(ns)`). Vem desligado, porque pode estar vivo de verdade; as `rules`
ou o `--include namespace-export` o ligam, e o `prunr init` traduz os dois tipos do Knip para ele.
O `prunr fix` não mexe nele. Um default export usado inteiro é o próprio módulo, e um membro de
enum ou de classe sai com o export dele.

Ligado no corpus, aparece em 2.340 exports do mysql2 e 1.479 do mysql (as tabelas), 596 do
ESLint, 356 do webpack; no koa, os 57 são os métodos de `request.js` e `response.js`, que o
`application.js` usa como protótipo (`Object.create(request)`).

### Opções de plugin e `entry` negado

- `"plugins": { "jest": { "config": [...], "entry": [...] } }` liga o plugin, lê os arquivos de
  configuração nomeados no lugar dos que ele procura pelo nome e soma as entradas: código de
  teste, ou produção com um `!` no fim.
- Um padrão com `!` na frente tira arquivos de `entries` e de `ignore`
  (`["src/**/*.ts", "!src/gen/**"]`).
- O `prunr init` traduz os dois do Knip: o `entry` negado continua negado, e o `config` e o
  `entry` de um plugin com o nome de um do prunr viram `plugins`. As outras opções (o `project`)
  e os plugins com outro nome saem em "not translated".

### `prunr check --watch`

Olha os arquivos do projeto a cada 300 ms e imprime um relatório novo a cada mudança. Um
`prunr.json` inválido no meio da edição sai como erro e a vigia continua; ela termina quando o
`prunr.json` some. O `--cache` do Knip não ganhou equivalente: um check do prunr leva
milissegundos.

### Documentação

A seção "Limitações" dos [Achados](../../apps/site/docs/pt-br/dead/checks.md) ainda dizia que as dependências citadas
só nas configurações do ESLint ou do Babel saíam como `unused-dependency`, o que os plugins
resolveram nos itens 29 e 48. Agora diz que isso vale para uma ferramenta que o prunr não
conhece, e aponta as opções de plugin para a configuração fora do lugar de sempre.

## Critérios de aceite

- [x] `ns["a"]` usa só o `a`, e testar o módulo não usa export nenhum.
- [x] `namespace-export` reporta, quando pedido, o que só um namespace mantém vivo; sem pedir, a
  saída do corpus não muda.
- [x] As opções `config` e `entry` de um plugin e o `!` na frente de um padrão funcionam, e o
  `prunr init` os traduz do Knip.
- [x] `prunr check --watch` checa de novo a cada mudança.
- [x] A comparação e o guia de migração não listam mais o que o prunr já faz.
