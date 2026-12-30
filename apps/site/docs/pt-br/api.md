# API JavaScript

Todo comando pode ser chamado de um script seu.

```js
const sugomi = require("sugomi");

const { findings } = await sugomi.check({ cwd: "path/to/project" });
const before = await sugomi.check({ file: "src/ui/a.ts", text: next });
const moved = await sugomi.impact("src/legacy/total.ts", "src/billing/total.ts");
const { folders } = await sugomi.orphans({ glob: "src/**/shared/**" });
```

Cada função roda o binário com `--json` e devolve o que ele imprimiu, então a API responde exatamente o que a linha de comando responde. As funções são `check`, `impact`, `orphans`, `describe`, `scaffold`, `decisions` e `dead`. Para qualquer outro comando, `json(args)` devolve o JSON dele, e `run(args)`, o código de saída e a saída. Achados não são uma falha: a promise só é rejeitada num erro de uso ou num projeto inválido, e o `Error` traz o código de saída em `code`. Os tipos vêm com o pacote.
