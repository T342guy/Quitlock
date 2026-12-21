// The book for language models (https://llmstxt.org): /llms.txt lists every
// page in the sidebar's order with its one-sentence description, and
// /llms-full.txt holds every page's Markdown in one file. Both are built with
// the site from docs/src and SUMMARY.md, so they never drift from the book.
// The endpoints that serve them are in site/pages/.
import path from "node:path";
import { getCollection } from "astro:content";
import summary from "../src/SUMMARY.md?raw";
import { pagePath } from "./markdown.mjs";
import { sidebarFromText } from "./sidebar.mjs";

const SITE = "https://quitlock.org";

const SUMMARY_LINE =
  "> A free, open-source Android app that filters the whole phone, locks the filter in place, and makes itself slow to remove.";

const ABOUT = `QuitLock is set up as the phone's device owner. It sends the whole phone through a DNS filter, suspends browsers it cannot configure and apps that get around the filter, and makes changes that loosen it wait out a delay the user chose, so that a change made on impulse can be cancelled before it applies. Partners can be asked to approve changes too. A desktop app and a command-line tool for Windows and Linux set it up and send it signed changes. QuitLock has no accounts and no server, and never records what the user browses or which apps they use.

This is the index of its documentation at ${SITE}. Every page is also in one file: ${SITE}/llms-full.txt. The source code is at https://github.com/T342guy/Quitlock (GPLv3).`;

/** The sidebar's groups, each page with its collection entry and its file in docs/src. */
async function book() {
  const entries = new Map();
  for (const entry of await getCollection("docs")) {
    const file = entry.filePath.replace(/\\/g, "/").replace(/^(\.\/)?src\//, "");
    entries.set(pagePath(file), { entry, file });
  }
  const page = (item) => {
    const found = entries.get(item.link);
    if (!found) throw new Error(`llms.txt: SUMMARY.md lists ${item.link}, which is not a page`);
    return { label: item.label, address: SITE + item.link, ...found };
  };
  return sidebarFromText(summary).map((item) =>
    item.items ? { label: item.label, pages: item.items.map(page) } : { label: null, pages: [page(item)] },
  );
}

/** A relative link to another page (`../design/x.md#a`) as its address on the site. */
function siteLinks(markdown, file) {
  return markdown.replace(/\]\((?![a-z][a-z+.-]*:|#|\/)([^)\s]+?\.md)(#[^)\s]*)?\)/gi, (_, target, anchor = "") => {
    const resolved = path.posix.normalize(path.posix.join(path.posix.dirname(file), target));
    return `](${SITE}${pagePath(resolved)}${anchor})`;
  });
}

/** /llms.txt: the title, what QuitLock is, then each sidebar group as a list of pages. */
export async function llmsIndex() {
  const lines = ["# QuitLock", "", SUMMARY_LINE, "", ABOUT];
  for (const group of await book()) {
    lines.push("");
    if (group.label) lines.push(`## ${group.label}`, "");
    for (const p of group.pages) lines.push(`- [${p.label}](${p.address}): ${p.entry.data.description}`);
  }
  return lines.join("\n") + "\n";
}

/** /llms-full.txt: every page in the sidebar's order, its links pointing at the site. */
export async function llmsFull() {
  const parts = [
    "# QuitLock: the whole book",
    "",
    SUMMARY_LINE,
    "",
    `Every page of ${SITE}, in the order of its sidebar, as the Markdown it is written in. Links between pages point at the site. The index is ${SITE}/llms.txt.`,
  ];
  for (const group of await book()) {
    for (const p of group.pages) {
      parts.push(
        "",
        "---",
        "",
        `# ${p.entry.data.title}`,
        "",
        `${p.address}${group.label ? ` (${group.label})` : ""}`,
        "",
        siteLinks(p.entry.body.trim(), p.file),
      );
    }
  }
  return parts.join("\n") + "\n";
}

/** A plain text reply, as both endpoints send. */
export function text(body) {
  return new Response(body, { headers: { "Content-Type": "text/plain; charset=utf-8" } });
}
