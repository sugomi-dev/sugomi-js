# The site of sugomi-js

Served at [sugomi-js.sugomi.dev](https://sugomi-js.sugomi.dev). A push to `main` that changes this folder deploys to Coolify.

- `public/`: the product page, in plain HTML, in English and in `pt-br/`.
- `docs/`: the documentation, in VitePress, at `/docs`. Every page exists in English and in `pt-br/`.

The webpack times come from `docs/benchmark.md`: update both together.

## Screenshots

Taken with sugomi 0.14.1, in the dark theme. Take them again when the look of `sugomi map` changes.

- `map.webp`: `sugomi map --print lib/web --format html` in nodejs/undici, with `fetch/` selected.
- `layers.webp`: the same command in a small sample project whose domain imports a service.
- `editor.webp`: cropped from `editors/vscode/images/diagnostics.png`.
