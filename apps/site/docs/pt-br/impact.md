# Mover arquivos

## Antes de mover: `sugomi impact`

```sh
sugomi impact src/domain/order/total.ts --to src/app/billing/total.ts
sugomi impact 'src/*/shared' --to ../calcs --apply
```

Um editor move um arquivo e reescreve os imports dele. Ele não diz se a arquitetura deixa o arquivo ficar ali, e não reescreve um import escrito pelo nome do pacote ou por um alias. O `sugomi impact` reporta:

- as regras que passariam a valer e as que deixariam de valer para o que se move;
- os arquivos que o importam, e quais imports passariam a atravessar uma fronteira;
- os imports a reescrever;
- os arquivos que importam um módulo cujo nome só se conhece em execução (`import(name)`), que pode ser um destes: confira à mão.

Um spec ao lado de um arquivo vai junto, renomeado como ele. Uma pasta, ou um glob de pastas, se move com tudo o que tem dentro. Para uma pasta, um `--to` que começa com `.` é um passo a partir de cada pasta que ele encontra.

O `--apply` faz a mudança: `git mv`, depois reescreve cada import do que se moveu, incluindo os escritos pelo nome do pacote ou por alias, e remove as pastas que ficaram vazias. Ele não muda nada quando recusa:

- a árvore de trabalho tem mudanças;
- um arquivo cairia em cima de outro;
- um import não pode ser reescrito;
- alguns arquivos importam um módulo cujo nome só se conhece em execução (`--force` para mover mesmo assim).

## Esta pasta tem motivo para existir? `sugomi orphans`

```sh
sugomi orphans                         # todas as pastas
sugomi orphans 'src/**/shared/**'
sugomi orphans src/order --by-file
```

Para cada arquivo, ele diz quem o importa: arquivos do próprio módulo, arquivos de fora, os dois, ou ninguém. Os resultados são agrupados por pasta. Uma pasta em que tudo é de um tipo só recebe um veredito:

- **usada só de fora** do seu módulo: ela pertence a quem a chama, então a fronteira dela está em outro lugar;
- **usada só de dentro**: poderia ser privada;
- **ninguém**: morta, ou alcançada só por um import dinâmico.

Um módulo é a pasta mais funda que os `roots` de uma regra de `conventions` contêm, ou então a camada de `layers.order` que contém o arquivo. Specs nunca ganham uma linha. O spec do próprio arquivo nunca conta como quem importa. O spec de outro arquivo é contado à parte (`specs-only`), e impede o veredito de "fronteira em outro lugar" quando está no mesmo módulo.
