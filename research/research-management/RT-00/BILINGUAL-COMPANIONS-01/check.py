#!/usr/bin/env python3
"""Compare stable headings, citation routes and exact text across the research pairs."""

from collections import Counter
import hashlib
import json
from pathlib import PurePosixPath
import re
import subprocess
from urllib.parse import unquote, urlsplit

BASELINE = "9176a0144c43833b77511af6c1c71bdcea6d6797"
PAIRS = {
    "concept": "research/language-design/RT-01/LLMLang-CONCEPT.md",
    "verification": "research/formal-verification/RT-07/LLMLang-FORMAL-VERIFICATION.md",
    "feasibility": "research/research-management/LLMLANG-FEASIBILITY-SUMMARY.md",
}


def git(*args):
    return subprocess.check_output(["git", *args])


def split_sections(text):
    sections = {}
    heading = None
    fenced = False
    for number, line in enumerate(text.splitlines(), 1):
        if line.startswith("```") or line.startswith("~~~"):
            fenced = not fenced
        elif not fenced and (match := re.match(r"^(#{2,3})\s+(.+)$", line)):
            title = match[2]
            stable = re.match(r"(\d+[A-Z]?(?:\.\d+)*)\.\s|((?:RT-\d+))\s", title)
            stage = re.match(r"(?:Stage|Этап)\s+(\d+[A-Z]?)\.", title)
            if stable:
                heading = stable[1] or stable[2]
            elif stage:
                heading = f"stage-{stage[1]}"
            else:
                heading = f"unnumbered-{number}"
            assert heading not in sections
            sections[heading] = {"line": number, "title": title, "body": []}
            continue
        if heading:
            sections[heading]["body"].append(line)
    return sections


def link_inventory(text, sibling):
    links = Counter()
    for target in re.findall(r"\]\(([^\s)]+)\)", text):
        parsed = urlsplit(target)
        if parsed.scheme or not parsed.path:
            continue
        destination = unquote(parsed.path)
        if destination == PurePosixPath(sibling).name:
            continue
        links[destination] += 1
    return links


def check_document(path):
    raw = git("show", f"{BASELINE}:{path}")
    blob = git("rev-parse", f"{BASELINE}:{path}").decode().strip()
    assert hashlib.sha1(f"blob {len(raw)}\0".encode() + raw).hexdigest() == blob
    return blob, raw.decode()


def pair(path):
    other = str(PurePosixPath(path).with_suffix(".ru.md"))
    en_blob, en = check_document(path)
    ru_blob, ru = check_document(other)
    en_sections, ru_sections = split_sections(en), split_sections(ru)
    en_ids = {key for key in en_sections if not key.startswith("unnumbered-")}
    ru_ids = {key for key in ru_sections if not key.startswith("unnumbered-")}
    en_links, ru_links = link_inventory(en, other), link_inventory(ru, path)
    equal_sections = [key for key in en_sections if key in en_ids & ru_ids and
                      en_sections[key]["body"] == ru_sections[key]["body"]]
    return {
        "english": {"path": path, "blob": en_blob},
        "russian": {"path": other, "blob": ru_blob},
        "numbered_headings": {"shared": len(en_ids & ru_ids),
                              "english_only": sorted(en_ids - ru_ids),
                              "russian_only": sorted(ru_ids - en_ids)},
        "unnumbered_headings": [
            [entry["title"] for key, entry in sections.items() if key.startswith("unnumbered-")]
            for sections in (en_sections, ru_sections)
        ],
        "equal_numbered_section_bodies": equal_sections,
        "local_relative_link_occurrences": {"english": sum(en_links.values()), "russian": sum(ru_links.values()),
                                            "english_excess": dict(en_links - ru_links),
                                            "russian_excess": dict(ru_links - en_links)},
    }


def main():
    tree = git("ls-tree", "-r", "--name-only", BASELINE, "--", "research").decode().splitlines()
    candidates = [path for path in tree if path.endswith(".ru.md")]
    unpaired = [path for path in candidates if path.removesuffix(".ru.md") + ".md" not in tree]
    result = {
        "baseline": BASELINE,
        "russian_files": candidates,
        "no_same_stem_english": [dict(path=p, blob=check_document(p)[0]) for p in unpaired],
        "pairs": {name: pair(path) for name, path in PAIRS.items()},
    }
    assert len(candidates) == len(PAIRS) + len(unpaired)
    print(json.dumps(result, indent=2, ensure_ascii=False))


if __name__ == "__main__":
    main()
