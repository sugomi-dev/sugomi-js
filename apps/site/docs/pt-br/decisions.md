# Decisões

Uma regra diz o que é proibido. Uma decisão diz por quê, e o que foi considerado antes dela. Quem quebra a regra, pessoa ou agente, lê o motivo junto do achado.

```json
{
  "decisions": [
    {
      "id": "ADR-14",
      "title": "O domínio não conhece o transporte",
      "why": "ele é publicado, e quem o usa não deve herdar o nosso cliente HTTP",
      "alternatives": [
        { "option": "axios no domínio", "whyNot": "quem usa o herda", "refusedBy": "domain-is-pure" }
      ]
    }
  ],
  "layers": {
    "forbid": [
      { "id": "domain-is-pure", "from": "src/domain", "packages": ["axios"], "decision": "ADR-14" }
    ]
  }
}
```

Uma regra de [`layers`](./layers) ou de [`conventions`](./conventions) mantém uma decisão quando a cita em `decision`.

Os outros campos são `link`, `status`, `supersedes`, `scope`, `notYet`, e `enforcement` com `whyNotEnforceable`, para uma decisão que nenhuma regra consegue manter.

## Ler as decisões

```sh
sugomi decisions          # todas, com as regras que mantêm cada uma
sugomi decisions ADR-14   # uma delas, inteira
sugomi explain ADR-14     # também o que as regras dela acham agora
```

## Uma página para cada uma

```sh
sugomi decisions --write           # em docs/decisions
sugomi decisions --write docs/adr  # em outra pasta
sugomi decisions --write --check   # no CI: falha quando uma página está desatualizada
```

O que você escreve numa página entre `<!-- sugomi:yours -->` e `<!-- sugomi:end -->` permanece quando ela é escrita de novo.
