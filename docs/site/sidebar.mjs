// The sidebar, read from docs/src/SUMMARY.md: "# Heading" starts a group and
// "- [Label](page.md)" adds a page to it. A link before the first heading is
// a top-level entry. A heading ending in "<!-- collapsed -->" starts closed,
// as the technical groups do. scripts/check-docs.sh checks every page is listed.
import { readFileSync } from "node:fs";
import { pagePath } from "./markdown.mjs";

export function sidebarFromSummary(file) {
  return sidebarFromText(readFileSync(file, "utf8"));
}

/** The same, from SUMMARY.md's text: site/llms.mjs reads it at build time. */
export function sidebarFromText(summary) {
  const sidebar = [];
  let group = null;
  for (const line of summary.split("\n")) {
    const heading = /^#\s+(.+)$/.exec(line);
    if (heading) {
      const collapsed = /<!--\s*collapsed\s*-->\s*$/.test(heading[1]);
      const label = heading[1].replace(/<!--.*?-->/g, "").trim();
      if (label === "Summary") continue;
      group = { label, items: [], ...(collapsed && { collapsed: true }) };
      sidebar.push(group);
      continue;
    }
    const link = /\[([^\]]+)\]\(([^)#]+\.md)\)/.exec(line);
    if (!link) continue;
    const item = { label: link[1], link: pagePath(link[2]) };
    (group ? group.items : sidebar).push(item);
  }
  return sidebar;
}
