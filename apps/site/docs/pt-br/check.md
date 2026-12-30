# Checar as regras

O `sugomi check` roda de uma vez todas as regras do `sugomi.json`: as [camadas](./layers), as [convenções](./conventions) e os [limites de acoplamento](./metrics#limites-o-acoplamento-que-nao-pode-crescer).

```sh
sugomi check                          # o projeto inteiro
sugomi check --file src/domain/a.ts   # um arquivo
sugomi check --github                 # anotações no pull request
```

Com `--file` e `--stdin`, ele julga o texto que recebe como se o arquivo o tivesse, antes de algo ser escrito. `--json`, `--summary`, `--level`, `--paths` e `--since` funcionam como no `sugomi layers`, e nunca mudam o código de saída.

## A config quer dizer o que você pensa? `sugomi doctor`

Uma regra com o nome da pasta errado não acha nada, e parece igual a uma regra que ninguém quebra. O `sugomi doctor` separa as duas:

- regras cujo escopo não encontra nada;
- exceções que não excetuam nada;
- decisões que nenhuma regra mantém;
- regras sem `why`, quando outras já têm.

O `--verify` vai além: ele planta uma violação de cada regra, em memória, e diz se a regra a barra. Rode depois de escrever ou traduzir uma regra. O `--strict` falha também nos avisos.

## Para que serve esta regra? `sugomi explain`

O `sugomi explain <id>` diz para que serve uma regra, o que ela governa e o que ela acha agora. Com o id de uma decisão, diz o que foi escolhido, o que foi rejeitado, e o que acha cada regra que a mantém.

## Enquanto você escreve: `--watch`

```sh
sugomi check --watch               # cada achado uma vez, depois o que cada mudança acha ou corrige
sugomi check --watch --level error # só os erros
```

Ele imprime o relatório uma vez, e depois olha os arquivos do projeto a cada 300 ms: os que o sugomi lê, sem `node_modules` nem o que os arquivos de ignore deixam de fora, com o `sugomi.json` incluído. Depois de cada mudança, checa de novo e imprime só o que mudou:

```text
new: src/domain/order.ts:3 imports src/service/mail.ts (domain-is-pure)
  why: the domain does no I/O
fixed: warning: src/util/date.ts:1 imports moment (no-moment)
errors: 1, warnings: 0
```

`no change` diz que a checagem achou o mesmo. Um achado que muda de linha aparece corrigido na antiga e novo na outra. Um `sugomi.json` que deixou de ser válido é avisado, e o watch continua; quando o `sugomi.json` é apagado, ele para. `--level`, `--paths` e `--since` reduzem o que ele mostra, como num relatório. O `--watch` vale para o projeto inteiro, não com `--file`, `--html`, `--as-of` ou outro formato. Pare com Ctrl-C.

## Uma página para uma pessoa: `--html`

```sh
sugomi check --html report.html
```

Além da saída normal, o `check` escreve uma página única, sem script. Ela lista cada regra (tipo, nível, escopo, motivo e decisão, e quantos achados tem), depois os achados agrupados por regra, os permitidos de propósito e o que o baseline aceita. Ela mostra o que o `check` decidiu e não pode mudá-lo. Não é um contrato: ferramentas leem o `--json`.

## Todo arquivo está coberto? Governança

```json
{ "governance": "closed" }
{ "governance": { "mode": "closed", "level": "warn" } }
```

Com a governança fechada, o `sugomi check` reporta cada arquivo-fonte que nenhuma regra governa, com a regra `governance`. Uma regra governa um arquivo quando ele está no `from` de uma regra de `layers`, numa camada de `order` ou nos `roots` de `cycles`, ou numa pasta que os `roots` de uma regra de `conventions` contêm. Um `ignore` passa a significar *fora da arquitetura de propósito*. A forma longa dá um nível aos achados, para um projeto ver o número cair no CI antes de barrar por ele; o `sugomi baseline` é o outro jeito de começar. Um preset não pode ligá-la, e nenhuma regra pode usar o id `governance`.
