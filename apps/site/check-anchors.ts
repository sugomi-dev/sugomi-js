// VitePress fails on a link to a page that does not exist, but not on one to a title that does not.
import { globSync, readFileSync } from "node:fs";
import { join } from "node:path";

const DIST = join(import.meta.dirname, "docs/.vitepress/dist");
const pages = new Map<string, string>(globSync("**/*.html", { cwd: DIST }).map((file) => {
  const html = readFileSync(join(DIST, file), "utf8");
  return [`/docs/${file.replaceAll("\\", "/").replace(/(index)?\.html$/, "")}`, html] as const;
}));
if (pages.size === 0) throw new Error("Build the site first.");

const broken: string[] = [];
for (const [page, html] of pages) {
  for (const [, href] of html.matchAll(/<a [^>]*?href="([^"]*#[^"]+)"/g)) {
    const { host, pathname, hash } = new URL(href, `http://site${page}`);
    if (host !== "site") continue;
    const id = decodeURIComponent(hash.slice(1));
    if (!pages.get(pathname)?.includes(`id="${id}"`)) broken.push(`${page} links to ${pathname}#${id}`);
  }
}
if (broken.length > 0) throw new Error(`Links to titles that do not exist:\n${[...new Set(broken)].join("\n")}`);
