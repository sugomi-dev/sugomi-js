# Acoplamento e hotspots

## Quão acoplado é cada módulo? `sugomi metrics`

```sh
sugomi metrics                         # uma linha por arquivo
sugomi metrics src --depth 1           # uma linha por pasta em src
sugomi metrics --sort ca --json
```

Ele dá os mesmos números do `--metrics` do dependency-cruiser, para cada módulo:

- **Ca**, acoplamento aferente: os arquivos de fora do módulo que importam um dele;
- **Ce**, acoplamento eferente: os arquivos de fora do módulo que ele importa;
- **I**, instabilidade: Ce / (Ca + Ce), e 0 quando os dois são 0.

De um módulo com I perto de 0 muita coisa depende, e ele depende de pouco: é difícil de mudar. Um com I perto de 1 é o contrário: depende dos outros, e nada depende dele.

Um módulo é um arquivo. Com `--depth <n>`, é uma pasta `<n>` níveis abaixo de `<folder>`, como no `sugomi map --depth`. Todo import entre arquivos do projeto conta, inclusive os só de tipos; pacotes não são módulos. As linhas vêm ordenadas por I (ou por `--sort ca|ce|i`), do maior para o menor, e depois pelo nome. O `--json` dá `{"modules": [{"module", "ca", "ce", "instability"}]}`.

### Limites: o acoplamento que não pode crescer

A seção `metrics` define o máximo de acoplamento que um módulo pode ter. Um módulo acima do limite é um achado do `sugomi check`: o CI o barra, o baseline pode aceitá-lo, e o `sugomi doctor --verify` planta imports que o fazem passar do limite.

```json
"metrics": {
  "budgets": [
    { "id": "the-domain-is-stable", "modules": "src/domain", "maxInstability": 0.3,
      "why": "tudo depende do domínio" },
    { "id": "features-stay-small", "modules": "src/features", "depth": 1, "maxCe": 8, "level": "warn" }
  ]
}
```

- `modules` é uma pasta. Sem `depth`, a pasta inteira é um módulo. Com `depth`, cada pasta tantos níveis abaixo dela é um módulo.
- `maxCa`, `maxCe` e `maxInstability` são os máximos. Um limite dá pelo menos um deles, e cada um que um módulo ultrapassa é um achado: `src/domain has instability 0.42, over its budget of 0.3`.
- `id`, `level`, `why` e `decision` funcionam como nas regras de [`layers`](./layers).

O hook de escrita de um agente também julga os limites, a partir do arquivo que ele escreve e do grafo do projeto: uma escrita que faz o módulo passar do limite (Ce, instabilidade), ou um módulo que ele importa (Ca), é recusada, ou só avisada quando o `level` é `warn`. Um módulo que já estava acima só é julgado quando a escrita o piora, então um módulo aceito como está não trava toda edição dentro dele. O `sugomi check --file` sem `--stdin` julga o acoplamento que os imports do arquivo somam ao projeto.

## Onde uma mudança é arriscada? `sugomi hotspots`

```sh
sugomi hotspots                        # os dez arquivos dos últimos seis meses
sugomi hotspots src --since 2026-01-01 --top 20
sugomi hotspots --json
```

Ele ordena os arquivos-fonte como o CodeScene:

- **commits**: os commits desde `--since` (uma data que o git lê, por padrão `6 months ago`) que tocam o arquivo;
- **complexity**: 1, mais uma ramificação para cada `if`, laço, `case`, `catch`, ternário e `&&`, `||` ou `??`;
- **score**: o produto dos dois.

Um arquivo que muda muito é onde vai estar a próxima mudança, e um complexo é onde ela é difícil de fazer: leia os primeiros com cuidado, e divida-os antes que cresçam. Arquivos que não existem mais, que não são lidos por erro de sintaxe ou que não são código-fonte ficam de fora. O `--json` dá `{"hotspots": [{"file", "commits", "complexity", "score"}]}`. Ele precisa do git, e o `SessionStart` dos hooks conta os cinco primeiros ao agente quando o git sabe dizer.
