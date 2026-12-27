"""Check repository-relative Markdown links and the developer index, offline."""

from pathlib import Path
import re
import sys
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[1]
INDEX = Path("docs/INDEX.md")
ENTRY_POINTS = (
    "README.md", "AGENTS.md", "ARCHITECTURE.md", "CONTRIBUTING.md",
    "CLAUDE.md", "GEMINI.md", "CHANGELOG.md",
)
FENCE = re.compile(r"^ {0,3}(`{3,}|~{3,})")
HEADING = re.compile(r"^ {0,3}#{1,6}\s+(.+?)\s*$")
LINK = re.compile(r'''(?<!\\)\[[^\]\n]*\]\(\s*(<[^>]+>|(?:[^\s()]|\([^()]*\))+)(?:\s+"[^"]*")?\s*\)''')
DEFINITION = re.compile(r"^ {0,3}\[[^]]+\]:\s*(<[^>]+>|\S+)")


def parse(text):
    """Collect headings and single-line destinations outside example code."""
    anchors = set()
    links = []
    fence = None
    for number, line in enumerate(text.splitlines(), 1):
        marker = FENCE.match(line)
        if fence:
            if marker and marker[1].startswith(fence) and not line[marker.end():].strip():
                fence = None
            continue
        if marker:
            fence = marker[1]
            continue
        heading = HEADING.match(line)
        if heading:
            title = re.sub(r"\s+#+$", "", heading[1])
            slug = re.sub(r"[^\w -]", "", title.lower()).replace(" ", "-")
            candidate = slug
            suffix = 0
            while candidate in anchors:
                suffix += 1
                candidate = f"{slug}-{suffix}"
            anchors.add(candidate)
        line = re.sub(r"(`+).*?\1", "code", line)
        for match in LINK.finditer(line):
            links.append((number, match[1].strip("<>")))
        definition = DEFINITION.match(line)
        if definition:
            links.append((number, definition[1].strip("<>")))
    return anchors, links


def check(root):
    root = root.resolve()
    pages = {Path(name) for name in ENTRY_POINTS if (root / name).is_file()}
    for folder in ("docs", ".github"):
        pages.update(p.relative_to(root) for p in (root / folder).rglob("*.md"))
    parsed = {p: parse((root / p).read_text(encoding="utf-8")) for p in pages}
    edges = {p: set() for p in pages}
    errors = []
    count = 0
    for page in sorted(pages):
        for line, href in parsed[page][1]:
            url = urlsplit(href)
            if url.scheme or url.netloc:
                continue
            count += 1
            location = f"{page}:{line}: {href}"
            path = unquote(url.path)
            target = (root / page.parent / path if path else root / page).resolve()
            if not target.is_relative_to(root):
                errors.append(f"{location} leaves the repository")
                continue
            dest = target.relative_to(root)
            if not target.exists():
                errors.append(f"{location} has no target")
                continue
            if dest in pages:
                edges[page].add(dest)
            if url.fragment and dest.suffix == ".md":
                if dest not in parsed:
                    parsed[dest] = parse(target.read_text(encoding="utf-8"))
                if unquote(url.fragment) not in parsed[dest][0]:
                    errors.append(f"{location} has no matching heading")

    if INDEX not in pages:
        errors.append(f"Missing {INDEX}")
    else:
        reachable = {INDEX}
        pending = [INDEX]
        while pending:
            for target in edges[pending.pop()] - reachable:
                reachable.add(target)
                pending.append(target)
        for page in sorted(pages):
            if page.parts[0] != "docs":
                continue
            if page.parent == Path("docs/features") and page not in edges[INDEX]:
                errors.append(f"{page} needs a direct link from {INDEX}")
            elif page not in reachable:
                errors.append(f"{page} is unreachable from {INDEX}")
    return len(pages), count, errors


if __name__ == "__main__":
    pages, links, errors = check(ROOT)
    for error in errors:
        print(error, file=sys.stderr)
    print(f"Checked {pages} Markdown files and {links} local links. {len(errors)} errors.")
    sys.exit(bool(errors))
