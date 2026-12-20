#!/usr/bin/env python3
"""Locate and reconcile exact identity claims and the shipped scalar control."""

from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import platform
import re
import subprocess

REVISION = "67f99e99f0d8c98dd8c9096b2667608f36157886"
SERVER = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
IDENTITY = r"semantic (?:identity|hash(?:es)?)|ImplHash|Content Hash|BodyHash"
TRIVIA = r"\b(?:comment\w*|formatting|whitespace|trivia)\b"
CUE = re.compile(rf"(?:{TRIVIA}).{{0,120}}(?:{IDENTITY})|(?:{IDENTITY}).{{0,120}}(?:{TRIVIA})", re.I)
HERE = Path(__file__).resolve().parent
EVIDENCE = ("research/language-design/RT-31/PRODUCTION-SCALAR-PROFILES-01/"
            "evidence.json")
CITATIONS = {
    (REVISION, "draft/adr/022-syntax-dialects-and-shared-semantics.md"): (
        "**Status** — Accepted", "including the same `ImplHash` where applicable"),
    (REVISION, "draft/adr/074-bodyhash-and-duplicate-discovery.md"): (
        "**Status** — Accepted", "Canonicalization removes trivia",
        "Retain historical profile encodings and identities."),
    (REVISION, "draft/RFC.md"): (
        "Canonicalization removes trivia and normalizes bound names",
        "The canonical AST codec, index and diagnostic wire format require implementation specification."),
    (SERVER, "draft/src/server/changes.rs"): (
        'fn function_identity(', '"body": body, "provided_contract_hash": provided',
        'hash("llmlang-server-implementation-v1", &material)',
        "let mut body = canonical_body.clone();",
        "body = json!(scalar_source::render(&body)?);",
        "function_identity(&parsed.typed, &body, &provided, (arch, os))?"),
    (SERVER, "draft/src/library/language_version.rs"): (
        'CALLABLE_EFFECTS_LANGUAGE_VERSION: &str = "2.5.8.1.1"',),
}


def git(*args):
    return subprocess.check_output(["git", *args])


def blob(revision, path):
    raw = git("show", f"{revision}:{path}")
    return raw, sha256(raw).hexdigest()


def candidates():
    paths = git("ls-tree", "-rz", "--name-only", REVISION, "research").decode().split("\0")
    files = [path for path in paths if path.endswith((".md", ".mdx"))
             and not path.startswith("research/references/")]
    # Read all selected blobs in one Git request while preserving raw bytes.
    query = "".join(f"{REVISION}:{path}\n" for path in files)
    result = subprocess.check_output(
        ["git", "cat-file", "--batch"], input=query.encode())
    cursor = 0
    rows = []
    for path in files:
        header_end = result.index(b"\n", cursor)
        oid, kind, size = result[cursor:header_end].split()
        assert kind == b"blob"
        start = header_end + 1
        end = start + int(size)
        raw = result[start:end]
        assert result[end:end + 1] == b"\n"
        cursor = end + 1
        for number, line in enumerate(raw.decode().splitlines(), 1):
            if CUE.search(line):
                rows.append({"path": path, "line": number, "text": line,
                             "git_blob": oid.decode()})
    assert cursor == len(result)
    return len(files), rows


def adjudicate(rows):
    review = json.loads((HERE / "review.json").read_bytes())
    decisions = {(row["path"], row["line"]): row for row in review}
    assert len(decisions) == len(review) == len(rows)
    for row in rows:
        decision = decisions[(row["path"], row["line"])]
        assert decision["excerpt"] in row["text"]
        row.update(disposition=decision["disposition"], reason=decision["reason"])
    return dict(Counter(row["disposition"] for row in rows))


def production_control():
    raw, digest = blob(REVISION, EVIDENCE)
    data = json.loads(raw)
    assert data["language_version"] == "2.5.8.1.1"
    cases = {}
    for name, variants in data["programs"].items():
        compact, comment = variants["compact"], variants["comment"]
        structured, roundtrip = variants["structured"], variants["roundtrip"]
        assert compact["canonical_body"] == comment["canonical_body"].replace(
            "/* spelling control */", "", 1)
        assert compact["implementation"] != comment["implementation"]
        assert compact["native"] == comment["native"]
        assert structured["canonical_body"] == roundtrip["canonical_body"]
        assert structured["implementation"] == roundtrip["implementation"]
        cases[name] = {"compact_impl": compact["implementation"],
                       "comment_impl": comment["implementation"],
                       "native_pairs_equal": sum(map(len, compact["native"].values())),
                       "structured_roundtrip_impl": structured["implementation"]}
    return {"path": EVIDENCE, "sha256": digest, "cases": cases}


def sources():
    evidence = []
    for (revision, path), anchors in CITATIONS.items():
        raw, digest = blob(revision, path)
        lines = raw.decode().splitlines()
        locations = {anchor: next(i for i, line in enumerate(lines, 1) if anchor in line)
                     for anchor in anchors}
        evidence.append({"revision": revision, "path": path, "sha256": digest,
                         "anchors": locations})
    return evidence


def main():
    file_count, rows = candidates()
    counts = adjudicate(rows)
    print(json.dumps({"baseline_revision": REVISION, "python": platform.python_version(),
                      "git": git("--version").decode().strip(),
                      "documents_screened": file_count, "disposition_counts": counts,
                      "candidates": rows, "exact_sources": sources(),
                      "production_control": production_control()}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
