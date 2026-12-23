# Contribuindo

O prunr é construído com **TDD e 100% de cobertura de testes**. As regras completas (TDD,
cobertura, plugins, commits) estão em [`CLAUDE.md`](CLAUDE.md), e o que vem depois no
[roadmap](docs/roadmap/).

## Ambiente

```sh
mise install                    # Rust, cargo-llvm-cov e committed nas versões do projeto
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo llvm-cov --workspace --fail-under-lines 100 --fail-under-functions 100
```

## Estrutura

- `crates/prunr/src/`: `config` (sugomi.json), `facts` (o que um arquivo exige, importa e exporta),
  `scripts` (o que os `scripts` do `package.json` rodam), `workspaces` (os pacotes de um monorepo), `plugins` (o que cada
  ferramenta, como Jest e Next.js, carrega por convenção ou configuração), `project` (o grafo),
  `checks`, `fix`, `report` e `cli`.
- `crates/prunr/tests/fixtures/<caso>/`: um mini projeto por comportamento, rodado por
  `crates/prunr/tests/check.rs`.
- `crates/sugomi-core/`: o núcleo que as ferramentas do sugomi-js compartilham: `source` (quais
  arquivos são fontes), `walk` (os arquivos do projeto), `parse` (o parse com oxc), `resolve` (para
  onde aponta um `require` ou `import`), `imports` (os módulos que um fonte importa), `graph` (o
  grafo de módulos de um projeto), `cycles` (os ciclos de um grafo), `workspaces` (os pacotes de
  um monorepo) e `edit` (edições no texto de um fonte).
- `crates/envdrift/`: o envdrift, com as fixtures dele em `tests/fixtures/`; a Action fica em
  `envdrift/action.yml` (`uses: sugomi-dev/sugomi-js/envdrift@v0`).
- `crates/modmap/`: o modmap, com as fixtures dele em `tests/fixtures/`; a Action fica em
  `modmap/action.yml` (`uses: sugomi-dev/sugomi-js/modmap@v0`). Depois de mudar o desenho, rode
  `cargo run -p sugomi -- map README.md` em `crates/modmap` para redesenhar o exemplo do README.
- `diff/action.yml`: a Action do `sugomi diff` (`uses: sugomi-dev/sugomi-js/diff@v0`), que comenta
  o relatório no pull request; o teste dela em `.github/workflows/action.yml` troca o `gh` por um
  substituto que só registra o que lhe pedem.
- `crates/sugomi/`: o binário único, o único publicado: `sugomi dead` (o prunr), `sugomi map`
  (o modmap), `sugomi env` (o envdrift) e `sugomi affected` (`src/affected/`, os arquivos e testes
  que uma mudança alcança pelos imports). As outras ferramentas são bibliotecas que ele chama
  (`<ferramenta>::cli::run`). Uma ferramenta nova é um comando dele, sem pacote npm próprio.
- `npm/`: o pacote `sugomi`, o launcher que executa o binário da plataforma e o script que
  publica tudo.
- `assets/brand/`: o logo, gerado por `generate.py`.

## Pull requests

Commits e títulos de PR em inglês, seguindo Conventional Commits. Todo PR passa pela esteira
inteira: testes nos três sistemas, cobertura de 100%, os 5 builds, a checagem de binário estático
e o `npm pack` de cada pacote. A `main` só aceita PRs com tudo verde, por squash merge.

## Releases

O [release-please](https://github.com/googleapis/release-please) mantém um PR de release aberto
para o sugomi, o único pacote dele, na raiz do repositório: um `feat` ou `fix` em qualquer crate
entra na próxima versão e no `crates/sugomi/CHANGELOG.md`. As tags são `sugomi-v0.x.y` (a versão
continua a do prunr, para a extensão do VS Code seguir subindo). Ao fazer merge dele, o workflow
`release`:

1. compila os 5 binários do sugomi e confere que os de Linux rodam em Alpine e Debian 11;
2. anexa os binários e os `.sha256` ao release no GitHub;
3. publica no npm, com *trusted publishing* (OIDC, sem token), `@sugomi-js/sugomi-<plataforma>` e
   `sugomi`, este com o `schema.json` do `sugomi.json`;
4. instala do npm o pacote lançado em Linux, macOS e Windows e roda `npx sugomi --version`;
5. publica a extensão do VS Code com a mesma versão;
6. move a tag `v0` para o release, que é a versão das Actions (`sugomi dead`, `env` e `map`).

Os pacotes antigos (`@prunr/prunr`, `@sugomi-js/prunr`, `@sugomi-js/envdrift`,
`@sugomi-js/modmap` e os de plataforma deles) não são mais publicados: ficam como `deprecated`,
apontando para o `sugomi`.

### Um pacote npm novo

O npm só aceita configurar *trusted publishing* num pacote que já existe. Por isso, um pacote
novo (por exemplo, o de uma plataforma nova) é criado uma vez, à mão, por um dono da org
(`@sugomi-js`, ou o dono do `sugomi`), antes do release que o publica:

1. Publicar um placeholder `0.0.0`: numa pasta vazia, um `package.json` com `name`,
   `"version": "0.0.0"`, `license` e `repository`, e `npm publish --access public`.
2. Esperar o npm processar o pacote novo (`npm view <pacote>@0.0.0` responde), o que leva alguns
   minutos.
3. Opcional: `npm deprecate <pacote>@0.0.0 "placeholder, install a real release"`.
4. Ligar o pacote ao workflow de release:
   `npm trust github <pacote> --file release.yml --repo sugomi-dev/sugomi-js --allow-publish --yes`.
