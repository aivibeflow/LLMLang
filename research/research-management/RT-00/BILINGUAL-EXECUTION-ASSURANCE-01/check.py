"""Bind bilingual execution and assurance sections and structural controls."""

import csv
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
CONCEPT = "research/language-design/RT-01/LLMLang-CONCEPT"
SOURCES = {
    "english": f"{CONCEPT}.md",
    "russian": f"{CONCEPT}.ru.md",
}
ADRS = {
    "082": "draft/adr/082-native-verification-ir-and-vcg.md",
    "083": "draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md",
}
HEADING = re.compile(rb"^(#{2,3}) ([0-9]+[A-Z]?(?:\.[0-9]+)*)\. [^\r\n]+")
SECTIONS = PROTOCOL["sections"]


def git(*args):
    """Read an exact tracked source or metadata without consulting the worktree."""
    return subprocess.check_output(["git", *args])


def digest(raw):
    """Make a SHA-256 content identity."""
    return sha256(raw).hexdigest()


def bind(revision, path):
    """Check the Git blob identity independently from the content digest."""
    raw = git("show", f"{revision}:{path}")
    object_id = git("rev-parse", f"{revision}:{path}").decode().strip()
    got = subprocess.run(["git", "hash-object", "--stdin"], input=raw, capture_output=True, check=True)
    assert object_id == got.stdout.decode().strip()
    return raw, {"blob": object_id, "sha256": digest(raw), "bytes": len(raw)}


def sections(raw):
    """Find the declared headings and retain exact original byte ranges."""
    lines = raw.splitlines(keepends=True)
    matches = [(index, match) for index, line in enumerate(lines)
               if (match := HEADING.match(line))]
    chosen = {}
    for pos, (start, match) in enumerate(matches[:-1]):
        number = match[2].decode()
        if number in SECTIONS:
            assert number not in chosen
            end = matches[pos + 1][0]
            section = b"".join(lines[start:end])
            chosen[number] = {"lines": [start + 1, end], "level": len(match[1]),
                              "title": lines[start].decode().rstrip(), "sha256": digest(section),
                              "raw": section}
    assert list(chosen) == SECTIONS
    return chosen


def status_at_revision():
    """Check accepted rule anchors separately from historical concept claims."""
    evidence = {}
    required = {"082": (1, 2, 5, 6, 7, 8, 12), "083": (2, 3, 11, 13, 14, 15)}
    for number, path in ADRS.items():
        raw, identity = bind(PROTOCOL["baseline"], path)
        lines = raw.decode().splitlines()
        status = next(line for line in lines if "Status" in line)
        assert "Accepted" in status
        prefix = "VER-ARCH" if number == "082" else "SMT-ARCH"
        anchors = {}
        for rule in required[number]:
            key = f"{prefix}-{rule:03}"
            location = [i for i, line in enumerate(lines, 1) if line.startswith(f"| {key} |")]
            assert len(location) == 1
            anchors[key] = location[0]
        evidence[number] = {"path": path, "status": status, "rule_lines": anchors, **identity}
    return evidence


def structural_current(current):
    """Check shared pipeline bytes, development roster and technology rows."""
    evidence = {}
    graphs = []
    for language, items in current.items():
        pipeline = re.search(rb"```text\n(.*?)```", items["15.2"]["raw"], re.S)
        assert pipeline and b"Lowering + validation/proof" in pipeline[1]
        graphs.append(pipeline[1])
        cycle = re.findall(rb"^([0-9]+)\. .+", items["16"]["raw"], re.M)
        assert list(map(int, cycle)) == list(range(1, 11))
        rows = [line for line in items["17"]["raw"].splitlines() if line.startswith(b"| ")][1:]
        assert len(rows) == 9
        evidence[language] = {"concept_development_steps": len(cycle), "provisional_technology_rows": len(rows)}
    assert graphs[0] == graphs[1]
    return {"pipeline_sha256": digest(graphs[0]), "profiles": evidence}


def main():
    """Emit immutable source and review evidence without inferring semantic equivalence."""
    files, current, original = {}, {}, {}
    for language, path in SOURCES.items():
        raw, identity = bind(PROTOCOL["baseline"], path)
        old, history = bind(PROTOCOL["historicalCompanionBaseline"], path)
        current[language], original[language] = sections(raw), sections(old)
        files[language] = {"path": path, "current": identity, "historical": history}
    checks = structural_current(current)
    with (HERE / "review.tsv").open(encoding="utf-8", newline="") as stream:
        reviewed = list(csv.DictReader(stream, delimiter="\t"))
    assert [row["section"] for row in reviewed] == SECTIONS
    for row in reviewed:
        section = row["section"]
        row["files"] = {}
        for language in SOURCES:
            entry, previous = current[language][section], original[language][section]
            assert entry["level"] == previous["level"]
            assert entry["raw"] == previous["raw"], (language, section)
            row["files"][language] = {
                **{key: value for key, value in entry.items() if key != "raw"},
                "historical_lines": previous["lines"], "same_bytes": True,
            }
    print(json.dumps({"protocol_sha256": digest((HERE / "protocol.json").read_bytes()),
                      "review_sha256": digest((HERE / "review.tsv").read_bytes()),
                      "sources": files, "checked_architecture": status_at_revision(),
                      "structure": checks, "review": reviewed}, indent=2, ensure_ascii=False, sort_keys=True))


if __name__ == "__main__":
    main()
