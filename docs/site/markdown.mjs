// Markdown transforms for the site, as Sätteri (Astro's Markdown processor)
// plugins. The pages in docs/src stay plain Markdown that also reads well on
// GitHub; these turn the GitHub forms into what the site needs. A plugin is
// an object with a name and a visitor per node type, as with remark.
import path from "node:path";
import { fileURLToPath } from "node:url";

const SRC = fileURLToPath(new URL("../src/", import.meta.url));

/** The site path of a page in docs/src: guide/install.md is /guide/install. */
export function pagePath(relative) {
  const slug = relative.replace(/\\/g, "/").replace(/\.md$/, "");
  return slug === "index" ? "/" : `/${slug.replace(/\/index$/, "")}`;
}

/**
 * Relative links between pages (`../guide/setup.md#anchor`) become site paths
 * (`/guide/setup#anchor`). scripts/check-docs.sh checks that each one resolves.
 */
export const pageLinks = {
  name: "quitlock-page-links",
  link(node, ctx) {
    const url = node.url;
    if (!ctx.fileURL || /^[a-z][a-z+.-]*:/i.test(url) || url.startsWith("#") || url.startsWith("/")) return;
    const [file, anchor] = url.split("#", 2);
    if (!file.endsWith(".md")) return;
    const target = path.resolve(path.dirname(fileURLToPath(ctx.fileURL)), file);
    const relative = path.relative(SRC, target);
    if (relative.startsWith("..")) return;
    ctx.setProperty(node, "url", pagePath(relative) + (anchor ? `#${anchor}` : ""));
  },
};

// GitHub's alert names, and the Starlight aside each becomes.
const ALERTS = {
  NOTE: ["note", "Note"],
  TIP: ["tip", "Tip"],
  IMPORTANT: ["note", "Important"],
  WARNING: ["caution", "Warning"],
  CAUTION: ["danger", "Caution"],
};

function element(hName, hProperties, children) {
  return { type: "paragraph", data: { hName, hProperties }, children };
}

/**
 * `> [!NOTE]` quotes (GitHub alerts) become Starlight asides. One that starts
 * with bold words, such as "In short:", has its title already; the name of
 * its kind is then only read out.
 */
export const githubAlerts = {
  name: "quitlock-github-alerts",
  blockquote(node, ctx) {
    const [first, ...rest] = node.children;
    const lead = first?.type === "paragraph" ? first.children[0] : undefined;
    const match = lead?.type === "text" && /^\[!(NOTE|TIP|IMPORTANT|WARNING|CAUTION)\]\s*/.exec(lead.value);
    if (!match) return;
    const [variant, title] = ALERTS[match[1]];
    const remaining = lead.value.slice(match[0].length);
    const firstChildren = remaining
      ? [{ ...lead, value: remaining }, ...first.children.slice(1)]
      : first.children.slice(1);
    const titled = !remaining.trim() && first.children[1]?.type === "strong";
    const content = firstChildren.length ? [{ ...first, children: firstChildren }, ...rest] : rest;
    ctx.replaceNode(
      node,
      element("aside", { "aria-label": title, class: `starlight-aside starlight-aside--${variant}` }, [
        ...(titled
          ? []
          : [element("p", { class: "starlight-aside__title", "aria-hidden": "true" }, [{ type: "text", value: title }])]),
        element("div", { class: "starlight-aside__content" }, content),
      ]),
    );
  },
};
