import { mkdirSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { type DefaultTheme, defineConfig } from "vitepress";

const DOCS = join(import.meta.dirname, "..");
const pagesOf = (folder: string) => readdirSync(join(DOCS, folder)).filter((f) => f.endsWith(".md")).sort().join();
for (const folder of [".", "dead"]) {
  if (pagesOf(folder) !== pagesOf(join("pt-br", folder))) throw new Error("Every page has to exist in English and in Portuguese.");
}

/** The pages, in the order they are read. */
const sidebar = (at: string, groups: Record<string, Record<string, string>>): DefaultTheme.SidebarItem[] =>
  Object.entries(groups).map(([text, pages]) => ({ text, items: Object.entries(pages).map(([page, title]) => ({ text: title, link: `${at}${page}` })) }));

const REPO = "https://github.com/sugomi-dev/sugomi-js";
const SITE = "https://sugomi-js.sugomi.dev/docs/";

export default defineConfig({
  base: "/docs/",
  title: "sugomi-js",
  titleTemplate: ":title · sugomi-js",
  cleanUrls: true,
  // The look of Sugomi is dark, as the product page is.
  appearance: "force-dark",
  metaChunk: true,
  // The pages use no HTML and no Vue, so a `<folder>` in the text and a `{{name}}` in a code are only text.
  markdown: {
    html: false,
    config(md) {
      const code = md.renderer.rules.code_inline!;
      md.renderer.rules.code_inline = (tokens, i, ...rest) => {
        tokens[i].attrSet("v-pre", "");
        return code(tokens, i, ...rest);
      };
    },
  },
  sitemap: { hostname: SITE },
  head: [["link", { rel: "icon", href: "/docs/mark.svg" }], ["meta", { name: "theme-color", content: "#0f110e" }], ["meta", { property: "og:image", content: "https://sugomi-js.sugomi.dev/brand/og.png" }]],

  // The site only runs scripts that are files, so the small ones VitePress writes in the page become files too.
  transformHtml(html, _id, { siteConfig }) {
    return html.replace(/<script id="([\w-]+)">([^]*?)<\/script>/g, (_all, id: string, code: string) => {
      mkdirSync(join(siteConfig.outDir, "assets"), { recursive: true });
      writeFileSync(join(siteConfig.outDir, "assets", `${id}.js`), code);
      return `<script src="/docs/assets/${id}.js"></script>`;
    });
  },

  themeConfig: {
    logo: { src: "/mark.svg", alt: "" },
    siteTitle: "sugomi-js",
    logoLink: { link: "https://sugomi-js.sugomi.dev/", target: "_self" },
    socialLinks: [{ icon: "github", link: REPO }, { icon: "npm", link: "https://www.npmjs.com/package/sugomi" }],
    search: {
      provider: "local",
      options: {
        locales: {
          "pt-br": {
            translations: {
              button: { buttonText: "Buscar", buttonAriaLabel: "Buscar" },
              modal: {
                displayDetails: "Mostrar detalhes", resetButtonTitle: "Limpar a busca", backButtonTitle: "Fechar a busca", noResultsText: "Nada encontrado para",
                footer: { selectText: "abrir", navigateText: "navegar", closeText: "fechar" },
              },
            },
          },
        },
      },
    },
  },

  locales: {
    root: {
      label: "English", lang: "en",
      description: "How to use sugomi, which reads the module graph of a JavaScript or TypeScript project: dead code, architecture rules, and what a change reaches.",
      themeConfig: {
        sidebar: sidebar("/", {
          Start: { "": "Getting started", configuration: "sugomi.json", ci: "In CI", agents: "AI agents" },
          "Dead code": {
            "dead/": "sugomi dead", "dead/checks": "Findings", "dead/configuration": "Configuration", "dead/frameworks": "Frameworks and tools", "dead/monorepos": "Monorepos",
            "dead/fix": "Removing it", "dead/ignore": "Ignoring in code", "dead/ci": "CI and legacy code", "dead/editors": "Editors",
          },
          Architecture: { layers: "Layers", conventions: "Conventions", check: "Checking the rules", decisions: "Decisions", baseline: "Exceptions and baseline" },
          Changes: { affected: "What a change reaches", impact: "Moving files", diff: "What a branch changed", map: "Module map", metrics: "Coupling and hotspots" },
          Dependencies: { env: "Environment variables", licenses: "Licenses" },
          "Coming from another tool": { "dead/migrating-from-knip": "Knip", "dead/prunr-vs-knip": "Knip in numbers", migrating: "Other tools" },
          Reference: { reference: "Commands", api: "JavaScript API" },
        }),
        editLink: { pattern: `${REPO}/edit/main/apps/site/docs/:path`, text: "Correct this page on GitHub" },
        outline: { level: [2, 3], label: "On this page" },
      },
    },
    "pt-br": {
      label: "Português", lang: "pt-BR",
      description: "Como usar o sugomi, que lê o grafo de módulos de um projeto JavaScript ou TypeScript: código morto, regras de arquitetura e até onde uma mudança chega.",
      themeConfig: {
        sidebar: sidebar("/pt-br/", {
          Começo: { "": "Primeiros passos", configuration: "sugomi.json", ci: "No CI", agents: "Agentes de IA" },
          "Código morto": {
            "dead/": "sugomi dead", "dead/checks": "Achados", "dead/configuration": "Configuração", "dead/frameworks": "Frameworks e ferramentas", "dead/monorepos": "Monorepos",
            "dead/fix": "Remover", "dead/ignore": "Ignorar no código", "dead/ci": "CI e código legado", "dead/editors": "Editores",
          },
          Arquitetura: { layers: "Camadas", conventions: "Convenções", check: "Checar as regras", decisions: "Decisões", baseline: "Exceções e baseline" },
          Mudanças: { affected: "Até onde uma mudança chega", impact: "Mover arquivos", diff: "O que uma branch mudou", map: "Mapa de módulos", metrics: "Acoplamento e hotspots" },
          Dependências: { env: "Variáveis de ambiente", licenses: "Licenças" },
          "Vindo de outra ferramenta": { "dead/migrating-from-knip": "Knip", "dead/prunr-vs-knip": "Knip em números", migrating: "Outras ferramentas" },
          Referência: { reference: "Comandos", api: "API JavaScript" },
        }),
        editLink: { pattern: `${REPO}/edit/main/apps/site/docs/:path`, text: "Corrigir esta página no GitHub" },
        outline: { level: [2, 3], label: "Nesta página" },
        logoLink: { link: "https://sugomi-js.sugomi.dev/pt-br/", target: "_self" },
        docFooter: { prev: "Anterior", next: "Próxima" },
        returnToTopLabel: "Voltar ao topo", sidebarMenuLabel: "Páginas", langMenuLabel: "Mudar o idioma", skipToContentLabel: "Pular para o conteúdo",
        notFound: { title: "Página não encontrada", quote: "O endereço pode ter mudado.", linkText: "Ir para o começo", linkLabel: "Ir para o começo" },
      },
    },
  },
});
