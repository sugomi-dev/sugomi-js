# CLAUDE.md

Instruções para agentes (e humanos) que trabalham no prunr.

## O projeto

prunr é um detector de código morto para Node.js, com CommonJS como cidadão de primeira classe,
escrito em Rust. O escopo do MVP e os critérios de aceite estão em [`docs/mvp/`](docs/mvp/), e o
que vem depois em [`docs/roadmap/`](docs/roadmap/); leia o ponto relevante antes de implementar
qualquer coisa.

## O repositório: sugomi-js

Este repositório é o `sugomi-js`, o monorepo das ferramentas da sugomi para projetos Node.js. É um
workspace Cargo sem pacote na raiz: cada ferramenta é um crate em `crates/` (o prunr em
`crates/prunr`), e o `crates/sugomi` é o binário único que as roda como comandos (`sugomi dead`,
`map`, `env`, `affected`). Só o sugomi é lançado e publicado: um `feat` ou `fix` em qualquer
crate entra na próxima versão dele.

- `crates/sugomi-core` é o que as ferramentas compartilham: quais arquivos são fontes, o parse
  com oxc, a resolução de `require()` e `import`, e a edição de fontes. **Nada nele conhece uma
  ferramenta**: um conceito do prunr (exports sem uso, ignores, plugins) fica no prunr.
- Algo vai para o núcleo quando uma segunda ferramenta precisa dele, movido junto com os seus
  testes, e não antes.
- As regras deste arquivo (TDD, 100% de cobertura, commits) valem para todos os crates.

## TDD é obrigatório

Nenhum comportamento entra no prunr sem um teste que falhou antes. Um detector de código morto
com falso positivo leva alguém a apagar código vivo, então isso não é negociável.

1. **Vermelho → verde → refatorar.**
   - Escreva primeiro o teste e rode para vê-lo **falhar pelo motivo certo** (não por erro de
     compilação nem de digitação).
   - Escreva o **mínimo** de código para o teste passar.
   - Refatore só com todos os testes verdes.
2. **Todo bug vira teste antes da correção.** Primeiro um teste que reproduz o bug e falha, depois
   a correção. Vale também para divergências encontradas no teste de aceite com o projeto de referência.
3. **No histórico, o teste vem antes.** O teste entra num commit `test:` antes do `feat:`/`fix:`
   que o faz passar, ou no mesmo commit quando a mudança é pequena. Nunca depois.
4. **Não escreva código "para depois".** Código sem teste que o exija não deve existir.

## Cobertura de testes: 100%

**A cobertura exigida é de 100% de linhas e de funções, sem exceções.**

- Medida com `cargo llvm-cov`, em todos os crates do workspace. O CI roda
  `cargo llvm-cov --workspace --fail-under-lines 100 --fail-under-functions 100` e falha abaixo
  disso. Sem `--workspace`, só o prunr é medido e o `sugomi-core` fica de fora.
- Rode o mesmo comando localmente antes de abrir um PR.
- É proibido excluir código da medição para bater a meta (atributos de exclusão, filtros de
  arquivo no `llvm-cov`, `#[cfg(not(coverage))]` etc.).
- Se um trecho não dá para cobrir com teste, o problema é o design: extraia a parte com efeito
  colateral (I/O, processo, ambiente) para trás de uma interface pequena e teste a lógica
  separadamente. Se mesmo assim não houver como testar, o trecho provavelmente não deveria existir.
- Cobertura de 100% é o piso, não a prova de qualidade: um teste precisa afirmar o comportamento,
  não só executar a linha.

## Estrutura de testes

- **Unitários** junto de cada módulo (parser, resolver, grafo, baseline, config).
- **Fixtures** em `crates/prunr/tests/fixtures/<caso>/`: um mini projeto CommonJS por comportamento, com
  `package.json`, `sugomi.json` e a saída esperada escrita no próprio teste. Um
  comportamento novo do grafo começa por uma fixture nova.
- **Teste de aceite** contra um projeto CommonJS real de referência, rodado localmente (privado,
  fora do CI).

## Plugins

Cada tecnologia JS/TS (Jest, Vitest, Vite, React, Next.js, NestJS, Vue...) é um plugin em
`crates/prunr/src/plugins/`, nunca um caso especial no núcleo (`facts`, `project`, `checks`). Para adicionar
uma:

1. Uma fixture em `crates/prunr/tests/fixtures/<tecnologia>/` com a saída esperada, falhando.
2. Um arquivo `crates/prunr/src/plugins/<tecnologia>.rs` com um tipo que implementa `Plugin`: `name` é o pacote
   que o ativa; `contribute` lê a configuração com `static_config` (nunca a executa) e acrescenta
   à `Contribution`. Os testes unitários ficam no próprio arquivo.
3. O plugin entra em `PLUGINS`, e o teste que fixa essa lista é atualizado.
4. A `Contribution` tem arquivos e pacotes de teste e entradas e pacotes de produção. Se o
   plugin precisa de outra coisa, o campo nasce junto com ele, e o núcleo passa a usá-lo nesse
   mesmo PR.

Uma ferramenta cuja configuração só nomeia pacotes (ESLint, Babel...) não precisa de código: é
um `Tool` em `crates/prunr/src/plugins/tools.rs`, com os arquivos de configuração e as chaves que nomeiam
pacotes.

## Commits e PRs

- **Tudo em inglês:** mensagens de commit, títulos de PR e corpos de PR.
- **Todo commit segue Conventional Commits**, com as regras do `config-conventional` do
  commitlint, verificadas pelo [`committed`](https://github.com/crate-ci/committed) (sem Node.js),
  configurado em [`committed.toml`](committed.toml): `tipo(escopo opcional): assunto`, com tipos
  `feat`, `fix`, `test`, `refactor`, `docs`, `chore`, `ci`, `build`, `perf`, `style`, `revert`;
  assunto sem ponto final; linhas de até 100 caracteres. Comece o assunto em minúscula: é regra
  do commitlint, mas o `committed` não consegue bloquear maiúscula. O release-please depende
  disso para gerar a versão e o CHANGELOG ([ponto 6](docs/mvp/06-ci-and-auto-release.md)).
- **O título do PR segue a mesma regra**, porque num squash merge ele vira o commit da `main`.
- O CI (`.github/workflows/commits.yml`) verifica só o título do PR: com squash merge, é o único
  texto que chega na `main`, e o "Update branch" do GitHub adiciona commits de merge à branch. Os
  commits do PR seguem a regra mesmo assim (o histórico de TDD depende deles); valide-os antes de
  abrir o PR com `committed main..HEAD` (instalado pelo `mise install`).
- Antes de cada commit: `cargo fmt --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` e a cobertura
  de 100%.
