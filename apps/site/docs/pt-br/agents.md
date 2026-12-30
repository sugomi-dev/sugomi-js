# Agentes de IA

Um agente que procura o nome de um arquivo com grep acha texto. Com o sugomi, ele acha os imports de verdade, e é barrado antes de escrever o que as suas regras proíbem.

São duas partes, e um comando instala as duas:

```sh
npx sugomi hooks install --claude-code   # ou --gemini, --codex, --cursor
```

- **Os hooks** mantêm as regras enquanto o agente escreve, ele perguntando ou não.
- **O servidor MCP** responde o que o agente pergunta sobre o grafo.

As regras são as do `sugomi.json`. Sem `layers` ou `conventions` nele, os hooks não têm o que manter, e o servidor MCP continua útil.

## Os hooks

**Mantêm as regras enquanto o agente escreve, não só quando ele pergunta.** O comando escreve três hooks em `.claude/settings.json`, todos rodando `sugomi hook claude-code`, e o servidor MCP em `.mcp.json`:

| Evento | Matcher | O que faz |
|---|---|---|
| `PreToolUse` | `Write\|Edit\|MultiEdit` | recusa uma escrita que quebra uma regra, julgada no arquivo como a escrita o deixaria |
| `SessionStart` | nenhum | conta ao agente que regras governam o repositório, também depois de uma compactação |
| `Stop` | nenhum | relata o que as mudanças do turno quebraram, sem bloquear |

Uma escrita numa pasta em que ainda falta um arquivo exigido passa com um aviso, então uma pasta com vários arquivos exigidos pode ser criada em qualquer ordem. Uma escrita que faz um módulo passar do seu limite de `metrics`, o próprio ou um que ele importa, também é recusada; um módulo que já estava acima só é julgado quando a escrita o piora.

O hook nunca bloqueia por falhar: um evento ilegível ou um `sugomi.json` quebrado deixa a escrita passar e diz que o sugomi não a checou. O comando edita só as chaves `hooks` e `mcpServers`, mantém a ordem do resto, e o `sugomi hooks remove --claude-code` tira tudo de novo.

Os hooks chamam o sugomi como o projeto o roda (`"$CLAUDE_PROJECT_DIR"/node_modules/.bin/sugomi`, ou então `npx sugomi`), por isso funcionam de qualquer pasta do projeto em que a sessão esteja. O hook acha a raiz do projeto pelo `CLAUDE_PROJECT_DIR`, ou então pelo `sugomi.json` mais próximo acima. Instalar de novo atualiza os hooks de uma instalação antiga. Se as dependências existem só num container, aponte os hooks para um script que rode o sugomi lá.

### Gemini CLI, Codex e Cursor

`sugomi hooks install --gemini`, `--codex` ou `--cursor` escreve os mesmos hooks, até onde os de cada ferramenta permitem, e o servidor MCP dela. O `sugomi hook <harness>` responde a cada uma no formato dela.

| Ferramenta | Hooks | O que fazem | Servidor MCP |
|---|---|---|---|
| `--gemini` | `.gemini/settings.json`: `BeforeTool` (`write_file\|replace`) e `SessionStart` | recusam uma escrita ou substituição que quebra uma regra; contam as regras | `mcpServers` do mesmo arquivo |
| `--codex` | `.codex/hooks.json`: `PreToolUse` (`apply_patch`), `SessionStart` e `Stop` | julgam cada arquivo de um patch como o patch o deixaria; contam as regras; relatam o que o turno quebrou | `[mcp_servers.sugomi]` em `.codex/config.toml`, com o resto do arquivo mantido |
| `--cursor` | `.cursor/hooks.json`: `sessionStart` | contam as regras | `.cursor/mcp.json` |

- O Codex roda os hooks de um projeto depois que você confia neles: abra `/hooks` no Codex.
- O Cursor documenta o hook `preToolUse`, mas não o que a ferramenta `Write` dele recebe, então o sugomi não julga nenhuma escrita do Cursor antes de ela acontecer. Rode o `sugomi check` (ou a ferramenta MCP `check`) depois dela.
- Os hooks acham a raiz do projeto pelo `GEMINI_PROJECT_DIR` (Gemini CLI), pelo `git rev-parse --show-toplevel` (Codex), ou pela raiz em que o Cursor os roda.

## O servidor MCP

Para acrescentar só o servidor ao Claude Code, na pasta do projeto:

```console
$ claude mcp add sugomi -- npx sugomi mcp
```

O `--scope project` o escreve em `.mcp.json`, para compartilhar com o time. Qualquer agente que rode servidores MCP em stdio aceita o mesmo comando:

```json
{ "mcpServers": { "sugomi": { "command": "npx", "args": ["sugomi", "mcp"] } } }
```

O servidor ensina ao agente quando usá-lo. As instruções, que o agente lê ao se conectar, dizem quando o sugomi responde melhor do que ler arquivos. Cada ferramenta diz quando é útil, e uma chamada errada diz como fazer a certa.

| Ferramenta | Quando o agente a usa |
|---|---|
| `importers` | antes de mudar, renomear ou remover um arquivo ou um export: todos os arquivos a atualizar |
| `imports` | para entender um arquivo: os arquivos e pacotes que ele importa, e os imports quebrados |
| `affected` | depois de editar: o que a mudança alcança, ou com `tests`, os testes a rodar |
| `why` | antes de apagar código que parece sem uso: a cadeia de imports que o mantém |
| `dead` | para limpar: arquivos, exports, tipos e dependências sem uso (precisa do `sugomi.json`) |
| `layers` | antes de acrescentar um import ou criar um arquivo: se as camadas permitem, e por que não (precisa da seção `layers`) |
| `conventions` | depois de criar ou mover arquivos: o que quebra uma convenção, e por quê (precisa da seção `conventions`) |
| `describe` | antes de criar ou mover um arquivo: as regras do caminho dele, com o motivo |
| `scaffold` | antes de escrever um arquivo novo: os exports, o spec e as chamadas que ele precisa |
| `check` | antes ou depois de uma escrita: o que ela quebra, com o texto novo do arquivo |
| `decisions` | quando uma regra o intriga: a decisão por trás dela, e o que foi rejeitado |
| `env` | quando lê uma variável de ambiente nova: o que falta no `.env.example` |
| `licenses` | antes de acrescentar uma dependência: as licenças que o projeto proíbe ou não permite, ou com `list`, a de cada dependência |
| `map` | para uma visão geral de uma pasta: o grafo de módulos dela em Mermaid |
| `metrics` | antes de um refactor entre pastas: de quais módulos muitos arquivos dependem |
| `hotspots` | antes de mudar código que não conhece: onde uma mudança pede mais cuidado |
| `diff` | antes de terminar uma mudança: o que ela fez no grafo de módulos desde uma ref |

As ferramentas só leem. Cada chamada lê os arquivos do disco, então as respostas acompanham as edições do próprio agente; um projeto de 17 mil arquivos leva cerca de meio segundo por chamada.

Se o sugomi roda num container e o agente fora dele, o `sugomi mcp --host <dir>` diz onde o agente vê o projeto.

## Sem hooks nem MCP

- O `sugomi agent-guide` imprime todas as regras num resumo curto em Markdown, para o `AGENTS.md` ou o `CLAUDE.md`. O `--scope <dir>` mantém só as regras que podem valer numa pasta.
- O `sugomi describe <path>` diz que regras valem para um caminho, que ainda não precisa existir.
- O `sugomi scaffold <path>` diz a forma que um arquivo novo ali deve ter: os exports, o spec, as chamadas, e os imports que ele não pode ter. Ele não escreve nada.
