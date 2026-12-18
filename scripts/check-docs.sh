#!/usr/bin/env bash
# Checks the book (docs/src) and the README:
#   1. the book builds (Astro with Starlight, into docs/dist);
#   2. every relative link in the book and the README resolves, anchors included
#      (checked against the ids in the built HTML, so the builder's own rules
#      apply), and so does every site link in the built pages;
#   3. every book page cited in code, scripts or workflows exists, and a heading
#      cited with it ('docs/src/x.md, "Heading"') is a heading of that page;
#   4. nothing still points at the retired specification files;
#   5. every page is in SUMMARY.md and has a description.
# Needs Node.js (docs/.node-version), the book's packages (`npm ci` in docs/)
# and python3.
set -euo pipefail
cd "$(dirname "$0")/.."

[ -d docs/node_modules ] || { echo "The book's packages are missing: run 'npm ci' in docs/" >&2; exit 1; }

echo "== book build"
npm --prefix docs run --silent build

echo "== links, citations and retired files"
python3 -I - <<'EOF'
import html.parser, pathlib, re, subprocess, sys

root = pathlib.Path.cwd()
src = root / "docs/src"
book = root / "docs/dist"
failures = []

class Ids(html.parser.HTMLParser):
    def __init__(self):
        super().__init__()
        self.ids = set()
    def handle_starttag(self, tag, attrs):
        for k, v in attrs:
            if k == "id" and v:
                self.ids.add(v)

id_cache = {}
def ids_of(page: pathlib.Path):
    """The ids in the built HTML of a book page (docs/src/x.md)."""
    rel = page.relative_to(src).with_suffix(".html")
    built = book / ("index.html" if rel == pathlib.Path("index.html") else rel)
    if built not in id_cache:
        parser = Ids()
        parser.feed(built.read_text(encoding="utf-8") if built.exists() else "")
        id_cache[built] = parser.ids
    return id_cache[built]

def strip_code(text):
    text = re.sub(r"^```.*?^```", "", text, flags=re.S | re.M)
    return re.sub(r"`[^`\n]*`", "", text)

link = re.compile(r"\[[^\]]*\]\(([^)\s]+)\)")
pages = sorted(src.rglob("*.md")) + [root / "README.md", root / "protocol/README.md", root / "protocol/vectors/README.md"]
for page in pages:
    for target in link.findall(strip_code(page.read_text(encoding="utf-8"))):
        if re.match(r"[a-z]+:", target):
            continue  # http, https, mailto
        path, _, anchor = target.partition("#")
        dest = (page.parent / path).resolve() if path else page
        where = f"{page.relative_to(root)}: {target}"
        if not dest.exists():
            failures.append(f"{where}: no such file")
            continue
        if anchor:
            if dest.suffix != ".md" or src not in dest.parents:
                failures.append(f"{where}: anchor outside the book")
            elif anchor not in ids_of(dest):
                failures.append(f"{where}: no heading with id '{anchor}'")

# Links in the built pages that stay on the site (/guide/setup#anchor): the
# sidebar, links rewritten from .md links, and raw HTML in the pages.
class Hrefs(html.parser.HTMLParser):
    def __init__(self):
        super().__init__()
        self.hrefs = []
    def handle_starttag(self, tag, attrs):
        if tag == "a":
            self.hrefs += [v for k, v in attrs if k == "href" and v and v.startswith("/") and not v.startswith("//")]

def built_page(path):
    for candidate in (book / path.strip("/"), book / (path.strip("/") + ".html"), book / path.strip("/") / "index.html"):
        if candidate.is_file():
            return candidate
    return None

for built in sorted(book.rglob("*.html")):
    if built.parts[len(book.parts)] in ("_astro", "pagefind"):
        continue
    parser = Hrefs()
    parser.feed(built.read_text(encoding="utf-8"))
    for href in set(parser.hrefs):
        path, _, anchor = href.partition("#")
        target = built_page(path) if path else built
        where = f"{built.relative_to(root)}: {href}"
        if target is None:
            failures.append(f"{where}: no such page")
        elif anchor:
            if target not in id_cache:
                ids = Ids()
                ids.feed(target.read_text(encoding="utf-8"))
                id_cache[target] = ids.ids
            if anchor not in id_cache[target]:
                failures.append(f"{where}: no heading with id '{anchor}'")

files = subprocess.run(["git", "ls-files", "--cached", "--others", "--exclude-standard"],
                       capture_output=True, text=True, check=True).stdout.split()
cited = re.compile(r'(docs/src/[\w/.-]+\.md)(?:,\s*(?:(?://!|///|//|\*|#)\s*)?"([^"]+)")?')
def headings(page):
    """A page's headings, its title (the frontmatter's) included."""
    text = page.read_text(encoding="utf-8")
    found = re.findall(r"^#{1,6}\s+(.+)$", strip_code_fences(text), re.M)
    found += re.findall(r'^title:\s*"?(.*?)"?\s*$', text.partition("\n---")[0], re.M)
    return {re.sub(r"[`*]", "", h).strip().lower() for h in found}
def strip_code_fences(text):
    return re.sub(r"^```.*?^```", "", text, flags=re.S | re.M)

for name in files:
    path = root / name
    if not path.is_file() or name.startswith("docs/src/") or name == "scripts/check-docs.sh":
        continue
    try:
        text = path.read_text(encoding="utf-8")
    except UnicodeDecodeError:
        continue
    for m in cited.finditer(text):
        page = root / m.group(1)
        if not page.exists():
            failures.append(f"{name}: cites {m.group(1)}, which does not exist")
        elif m.group(2) and m.group(2).strip().lower() not in headings(page):
            failures.append(f'{name}: cites {m.group(1)}, "{m.group(2)}", which is not a heading there')
    for retired in ("QUITLOCK_SPEC", "protocol/SPEC.md", "docs/PROGRESS.md", "docs/VERIFIED.md",
                    "docs/MANUAL_CHECKS.md", "docs/THREAT_MODEL.md", "docs/UNINSTALL.md", "docs/RELEASING.md"):
        if retired in text:
            failures.append(f"{name}: mentions {retired}, which the book replaced")

# A page left out of SUMMARY.md is built, but missing from the sidebar, so
# only links reach it.
summary = (src / "SUMMARY.md").read_text(encoding="utf-8")
listed = {(src / t.partition("#")[0]).resolve() for t in link.findall(summary)}
for page in sorted(src.rglob("*.md")):
    if page.name != "SUMMARY.md" and page.resolve() not in listed:
        failures.append(f"{page.relative_to(root)}: not in docs/src/SUMMARY.md, so the sidebar leaves it out")
    # Without one, search results and link previews show the book's own
    # description, the same for every page.
    front = page.read_text(encoding="utf-8").partition("\n---")[0]
    if page.name != "SUMMARY.md" and not re.search(r"^description:\s*\S", front, re.M):
        failures.append(f"{page.relative_to(root)}: no description in its front matter")

if failures:
    print("\n".join(failures))
    sys.exit(f"{len(failures)} problem(s)")
print("ok")
EOF
