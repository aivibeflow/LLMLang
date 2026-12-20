"""Check the structural correspondence of the English and Russian coverage matrices."""

from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "dd18b3dadac0822ffd75243567bcbf175dd5c9d8"
COMPANION_PIN = "c1714d7f67d4ed910fe7c538db3ca0a54d557ccf"
DIRECTORY = ROOT / "research/formal-verification"
ORIGINAL = DIRECTORY / "VERIFICATION-COVERAGE.ru.md"
COMPANION = DIRECTORY / "VERIFICATION-COVERAGE.md"
COMPANION_ONLY = {"VERIFICATION-COVERAGE.ru.md",
                  "../research-management/RT-00/RT-00-VERIFICATION-COVERAGE-COMPANION.md"}
LINK = re.compile(r"\]\(([^)]+)\)")
HEADING = re.compile(r"^(#{1,4}) (.+)$", re.MULTILINE)
ROW = re.compile(r"^\| (?![-|])(.+) \|$", re.MULTILINE)
EDGE = re.compile(r"^[ \t]*(\w+)(?:\[[^\n]*?\])?[ \t]*-->[ \t]*(\w+)(?:\[[^\n]*?\])?[ \t]*$", re.MULTILINE)


def headings(source):
    """Keep heading depth and title for each paired section."""
    return HEADING.findall(source)


def rows(source):
    """Pair coverage and backend table rows by column count and evidence destinations."""
    cells = [[cell.strip() for cell in match.split("|")] for match in ROW.findall(source)]
    return [{"heading": columns[0], "columns": len(columns), "links": LINK.findall(" ".join(columns))}
            for columns in cells]


def text_digest(text):
    """Identify the exact Markdown bytes reviewed for both versions."""
    return sha256(text.encode()).hexdigest()


def main():
    """Verify the intact Russian source and stable structural, rendering-source and link evidence."""
    path = ORIGINAL.relative_to(ROOT)
    pinned = subprocess.check_output(["git", "-C", ROOT, "show", f"{PIN}:{path}"]).decode()
    companion_ref = f"{COMPANION_PIN}:{COMPANION.relative_to(ROOT)}"
    new = subprocess.check_output(["git", "-C", ROOT, "show", companion_ref]).decode()
    original_headings, companion_headings = headings(pinned), headings(new)
    assert [depth for depth, _ in original_headings] == [depth for depth, _ in companion_headings]
    pairs = list(zip(rows(pinned), rows(new), strict=True))
    assert len(pairs) == 24 and sum(before["columns"] == 3 for before, _ in pairs) == 16
    assert all(before["links"] == after["links"] and before["columns"] == after["columns"] for before, after in pairs)
    urls = LINK.findall(pinned)
    assert urls == [link for link in LINK.findall(new) if link not in COMPANION_ONLY]
    for link in set(urls) | COMPANION_ONLY:
        assert (DIRECTORY / link.split("#", 1)[0]).exists(), link
    edges = EDGE.findall(pinned)
    assert len(edges) == 7 and edges == EDGE.findall(new)
    assert re.findall(r"`([^`\n]+)`", pinned) == re.findall(r"`([^`\n]+)`", new)
    print(json.dumps({
        "original_pin": PIN, "source_sha256": text_digest(pinned), "companion_sha256": text_digest(new),
        "section_pairs": list(zip(original_headings, companion_headings, strict=True)),
        "preserved_reference_occurrences": len(urls), "reference_destinations": sorted(set(urls)),
        "paired_table_rows": [{"original": old["heading"], "companion": current["heading"],
                               "columns": old["columns"], "links": old["links"]} for old, current in pairs],
        "mermaid_edges": edges,
    }, indent=2, ensure_ascii=False, sort_keys=True))


if __name__ == "__main__":
    main()
