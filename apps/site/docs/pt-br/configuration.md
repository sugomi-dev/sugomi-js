# sugomi.json

Um arquivo na raiz do projeto, com uma seção para cada comando. Declare só as que você usa.

```json
{
  "$schema": "https://unpkg.com/sugomi/schema.json",
  "dead": {
    "entries": { "production": ["src/index.js"], "test": ["test/**"] }
  },
  "decisions": [
    { "id": "ADR-1", "title": "O domínio não faz I/O", "why": "ele é testado sem mocks" }
  ],
  "layers": {
    "order": ["src/controller", "src/service", "src/repository", "src/domain"],
    "forbid": [
      { "id": "domain-is-pure", "from": "src/domain", "packages": ["axios", "fs"], "decision": "ADR-1" }
    ]
  }
}
```

Com o `$schema`, o seu editor completa as chaves e marca as erradas. O `sugomi schema` imprime o mesmo schema.

## Seções

| Seção | O que ela configura |
|---|---|
| `dead` | [O `sugomi dead`](./dead/configuration) |
| `layers` | [Quais imports são permitidos](./layers) |
| `conventions` | [O que cada pasta e arquivo deve ter](./conventions) |
| `decisions` | [Os motivos por trás das regras](./decisions) |
| `metrics` | [Limites de acoplamento](./metrics#limites-o-acoplamento-que-nao-pode-crescer) |
| `licenses` | [Licenças das dependências](./licenses) |
| `env` | [Variáveis que o `sugomi env` deixa de fora](./env#o-que-ele-reporta) |
| `governance` | [Se todo arquivo precisa de uma regra](./check#todo-arquivo-esta-coberto-governanca) |
| `extends` | [Presets](#presets-extends) |

`affected`, `impact`, `orphans`, `map`, `metrics`, `hotspots` e `diff` rodam sem configuração. Os que conhecem regras as usam quando elas existem.

## Presets: `extends`

Um `sugomi.json` pode partir de presets, compartilhados pelos projetos de um time:

```json
{
  "extends": ["@acme/sugomi-preset", "./sugomi.base.json"],
  "layers": { "forbid": [{ "id": "domain-is-pure", "level": "warn" }] }
}
```

Cada item é um caminho a partir da pasta do arquivo (`./base.json`), ou um pacote de um `node_modules` acima dela: o `sugomi.json` do pacote, ou um arquivo JSON dele (`@acme/presets/strict.json`). Um preset pode estender outros. O último preset vale sobre o primeiro, e o arquivo vale sobre todos:

- objetos são combinados chave a chave;
- listas de regras ou de decisões são combinadas pelo `id`, então um projeto pode mudar um campo da regra de um preset, como o `level`, e acrescentar regras próprias;
- qualquer outra lista (`order`, `ignore`) substitui a do preset.
