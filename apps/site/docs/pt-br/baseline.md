# Exceções e baseline

Há dois jeitos de aceitar um achado: um comentário, para uma exceção de propósito, e o baseline, para a dívida de hoje.

## Uma exceção de propósito: `sugomi-allow`

Um comentário acima de uma linha faz dela uma exceção de propósito, com o motivo onde o próximo leitor o encontra:

```ts
// sugomi-allow domain-is-pure: o SDK do fornecedor não traz tipos, acompanhado em ARCH-412
import { Widget } from '@vendor/sdk';
```

Sem o id de uma regra, ele permite qualquer regra naquela linha; sem nada depois dos dois-pontos, não permite nada. Só um achado com linha pode ser permitido. Um achado permitido não falha a checagem, mas nunca é escondido: todo relatório o lista à parte, com o motivo (`"allowed"` no `--json`, um `::notice` no `--github`).

## A dívida de hoje: `sugomi baseline`

O `sugomi baseline` é o outro tipo de exceção: *este repositório tem esta dívida hoje*. Ele escreve o `sugomi.baseline.json`, com cada achado de agora por regra e arquivo. As checagens e os hooks passam a deixá-los de fora, dizendo quantos aceitaram e quantos não acontecem mais. Cada item guarda em `finding` o que o achado dizia; o `note` é seu, para dizer por que ele é aceito, e o sugomi diz quantos itens ainda não têm um:

```json
{ "rule": "pure", "file": "domain/a.ts", "finding": "imports service/b.ts", "note": "até a reescrita" }
```

## Só deixe diminuir

Um baseline é dívida, e dívida só deveria diminuir. O `sugomi baseline --ratchet <ref>` compara o `sugomi.baseline.json` com a versão dele numa ref do git. Ele falha (código 1) quando o baseline aceita uma regra e um arquivo que não aceitava lá, e lista quais. Senão, diz quantos itens foram pagos e quantos restam. Um baseline que a ref ainda não tinha passa. Num pull request, rode contra a branch em que ele entra:

```yaml
- uses: actions/checkout@v4
  with:
    fetch-depth: 0
- run: npx sugomi baseline --ratchet origin/${{ github.base_ref }}
```

::: info O `sugomi dead` tem o seu próprio
Os achados do `sugomi dead` vão para o arquivo que o `dead.baseline` nomeia, escrito pelo `sugomi dead baseline`. Veja [CI e código legado](./dead/ci#adotando-num-codigo-legado).
:::
