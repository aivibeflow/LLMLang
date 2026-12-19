"""Reconcile every pinned checklist entry, include scoped gaps, and verify ADR boundaries."""

from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
BASELINE = "f2aacb1349c6acb4c5b099ae87ce4bbe84791424"
EVIDENCE_REVISION = "1b131a3fe48c22c14acbe30be4007a3c86adeae5"
CHECKBOX = re.compile(r"^(\s*)- \[([ xX])\] (.+)$")
HEADING = re.compile(r"^#{1,4} (.+)$")
LINK = re.compile(r"\]\(([^)\s]+)\)")
RECOMMENDATIONS = "research/research-management/planning-and-synthesis/ARCHITECTURE-RECOMMENDATIONS.md"
FOCUS = (
    "draft/adr/014-git-semantic-merge.md", "draft/adr/015-toolchain-server-semantic-api.md",
    "draft/adr/018-formal-verification-backends.md", "draft/adr/020-immutable-objects-and-implhash-calls.md",
    "draft/adr/024-package-directory-and-protobuf-dumps.md", "draft/adr/030-per-table-package-dumps.md",
    "draft/adr/039-unified-compilation-and-contract-verification.md", "draft/adr/061-exact-package-dependency-versions.md",
    "draft/adr/076-target-profile-capability-bitset.md",
)


def git(*args):
    """Consult exact pinned history in the repository under audit."""
    return subprocess.check_output(("git", "-C", str(ROOT), *args), timeout=30).decode()


def collect(plan):
    """Extract stable heading context and link evidence for each plan checkbox."""
    area = section = None
    items = []
    lines = plan.splitlines()
    for i, line in enumerate(lines):
        if found := HEADING.match(line):
            section = found[1]
            if line.startswith("# "):
                area = section
        match = CHECKBOX.match(line)
        if not match:
            continue
        portions = [match[3]]
        for continuation in lines[i+1:]:
            if not continuation.startswith(match[1] + "  ") or CHECKBOX.match(continuation):
                break
            portions.append(continuation.strip())
        text = " ".join(portions)
        items.append({"line": i + 1, "area": area, "section": section, "text": text,
                      "plan_checked": match[2].lower() == "x", "links": LINK.findall(text)})
    return items


def main():
    """Validate open scope and cross-check all recommendations against exact accepted inputs."""
    text = git("show", f"{BASELINE}:PLAN.md")
    items = collect(text)
    open_rows = json.loads(git("show", f"{EVIDENCE_REVISION}:{HERE.relative_to(ROOT)}/open-items.json"))
    reviewed = set()
    questions = set(re.findall(r"^#### [\d.]+ (LL-\d+) ", text, flags=re.MULTILINE))
    recommendations = git("show", f"{EVIDENCE_REVISION}:{RECOMMENDATIONS}")
    covered = re.findall(r"^\| \*\*(LL-\d+)\*\*", recommendations, flags=re.MULTILINE)
    assert len(covered) == len(set(covered)) == len(questions) and set(covered) == questions
    published = set(git("ls-tree", "-rtz", "--name-only", EVIDENCE_REVISION).split("\0"))
    missing = []
    for item in items:
        for dest in item["links"]:
            if "://" not in dest and not dest.startswith("#") and dest.split("#")[0].rstrip("/") not in published:
                missing.append((item["line"], dest))
        if item["plan_checked"]:
            continue
        prefix, = [key for key in open_rows if item["text"].startswith(key)]
        assert prefix not in reviewed
        reviewed.add(prefix)
        row = open_rows[prefix]
        assert set(row["questions"]) <= questions
        item["scope"] = row | {"sources": {source: sha256(git("show", f"{EVIDENCE_REVISION}:{source}").encode()).hexdigest()
                                          for source in row["sources"]}}
    assert not missing, missing
    assert reviewed == set(open_rows)
    exact = {}
    for path in FOCUS:
        content = git("show", f"{BASELINE}:{path}")
        assert re.search(r"^[-*]?[ \t]*\*\*Status:?\*\*[ \t]*(?:[:—][ \t]*)?Accepted",
                         content, flags=re.MULTILINE), path
        assert path in recommendations or Path(path).name in recommendations
        assert content == git("show", f"{EVIDENCE_REVISION}:{path}")
        exact[path] = git("rev-parse", f"{BASELINE}:{path}").strip()
    rfc = "draft/RFC.md"
    assert git("show", f"{BASELINE}:{rfc}") == git("show", f"{EVIDENCE_REVISION}:{rfc}")
    print(json.dumps({
        "baseline": BASELINE, "plan_blob": git("rev-parse", f"{BASELINE}:PLAN.md").strip(),
        "checklist_entries": len(items), "plan_checked": sum(item["plan_checked"] for item in items),
        "open_classifications": dict(Counter(row["disposition"] for row in open_rows.values())),
        "recommendation_questions": sorted(questions), "accepted_adr_inputs": exact,
        "unchanged_rfc_blob": git("rev-parse", f"{BASELINE}:{rfc}").strip(), "items": items,
    }, indent=2, ensure_ascii=False))


if __name__ == "__main__":
    main()
