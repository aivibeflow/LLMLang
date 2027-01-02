"""Inventory rendered Markdown HTTP citations and their pinned source locations."""

from collections import Counter, defaultdict
from io import BytesIO
import json
from pathlib import Path
import subprocess
from urllib.parse import urlsplit, urlunsplit

from markdown_it import MarkdownIt

BASELINE = "9176a0144c43833b77511af6c1c71bdcea6d6797"


def git(*args, data=None):
    """Return exact Git command bytes for the pinned corpus."""
    return subprocess.run(["git", *args], input=data, check=True, stdout=subprocess.PIPE).stdout


def read_docs():
    """Read every pinned research Markdown/MDX blob in one Git batch."""
    paths = {}
    for record in git("ls-tree", "-rz", BASELINE, "--", "research").split(b"\x00"):
        if not record:
            continue
        label, raw_path = record.split(b"\t", 1)
        _, kind, identity = label.decode().split()
        path = raw_path.decode()
        if kind == "blob" and Path(path).suffix.lower() in {".md", ".mdx"}:
            paths[path] = identity
    identities = sorted(set(paths.values()))
    contents = BytesIO(git("cat-file", "--batch", data=("\n".join(identities) + "\n").encode()))
    blobs = {}
    for identity in identities:
        actual, kind, length = contents.readline().decode().split()
        assert (actual, kind) == (identity, "blob")
        blobs[identity] = contents.read(int(length)).decode()
        assert contents.read(1) == b"\n"
    assert not contents.read()
    return {path: (identity, blobs[identity]) for path, identity in sorted(paths.items())}


def links(children):
    """Enumerate hyperlink and image destinations in rendered inline tokens."""
    for index, token in enumerate(children):
        if token.type == "link_open":
            if token.markup == "linkify" and not children[index + 1].content.startswith(("http://", "https://")):
                continue
            yield token.attrGet("href"), "link"
        elif token.type == "image":
            yield token.attrGet("src"), "image"
        if token.children:
            yield from links(token.children)


def main():
    """Emit a deterministic occurrence index with request fragments removed."""
    parser = MarkdownIt("gfm-like", {"html": True})
    docs = read_docs()
    catalog = defaultdict(list)
    for path, (blob, content) in docs.items():
        block_line = 1
        for block in parser.parse(content):
            if block.map:
                block_line = block.map[0] + 1
            for target, kind in links(block.children or []):
                parts = urlsplit(target)
                if parts.scheme not in {"http", "https"} or not parts.hostname:
                    continue
                request = urlunsplit((parts.scheme, parts.netloc, parts.path or "/", parts.query, ""))
                catalog[request].append({"path": path, "blob": blob, "block_start_line": block_line,
                                         "kind": kind, "fragment": parts.fragment})
    hosts = Counter(urlsplit(url).hostname for url in catalog)
    print(json.dumps({"baseline": BASELINE, "documents": len(docs), "unique_request_urls": len(catalog),
                      "occurrences": sum(map(len, catalog.values())), "hosts": dict(hosts.most_common()),
                      "urls": dict(sorted(catalog.items()))}, separators=(",", ":")))


if __name__ == "__main__":
    main()
