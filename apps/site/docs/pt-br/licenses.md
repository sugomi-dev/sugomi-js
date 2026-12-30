# Licenças

O `sugomi licenses` lê a licença de cada dependência do `package.json`, e do `package.json` de cada workspace, no `package.json` da própria dependência em `node_modules`: no do pacote ou no de uma pasta acima, como o Node a encontra. Uma dependência que vários pacotes encontram no mesmo lugar é checada uma vez. Ele reporta as licenças que a seção `licenses` proíbe ou não permite:

```json
"licenses": {
  "forbid": ["GPL-*", "AGPL-*"],
  "allow": ["MIT", "ISC", "Apache-2.0", "BSD-*"],
  "ignore": ["@acme/*"],
  "includeDev": false
}
```

- `forbid` e `allow` recebem ids SPDX ou globs deles, sem diferenciar maiúsculas.
- Quando há um `allow`, uma dependência que não declara licença o quebra.
- `ignore` deixa dependências de fora, por nome ou glob, e `includeDev` checa também as `devDependencies`.
- Uma licença é uma expressão SPDX:
  - `MIT OR GPL-3.0-only` passa quando uma das duas passa;
  - `MIT AND GPL-3.0-only` passa só quando as duas passam;
  - `GPL-2.0 WITH Classpath-exception-2.0` é julgada como `GPL-2.0`.
- Uma expressão que não dá para ler é tratada como uma licença só, como está escrita.
- Uma dependência que não está instalada é um aviso.

Os achados são `licenses-forbid`, `licenses-allow` e `licenses-not-installed`, na pasta do pacote (`node_modules/<name>`, ou `packages/a/node_modules/<name>` para a de um workspace). Eles aceitam as opções de todo relatório (`--json`, `--github`, `--summary`, `--level`) e o baseline. O `sugomi licenses --list [--json]` imprime cada dependência com a sua licença e não checa nada.

Como o `sugomi env`, ele é um comando próprio e não faz parte do `sugomi check`: o `check` julga arquivos-fonte, um de cada vez quando um agente escreve um, e uma licença é das dependências do projeto. Rode os dois no CI.
