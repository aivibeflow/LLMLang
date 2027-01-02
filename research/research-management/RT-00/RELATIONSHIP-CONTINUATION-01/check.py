"""Bind the research relationship-screen delta and exact reviewed controls."""

from hashlib import sha256
import json
from pathlib import Path
import posixpath
import re
import runpy
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
WRAPPER = HERE.parent / "RELATIONSHIP-DELTA-01/run.py"
BASE = "41e87eb8f8ab366b09fea096d0b6c0c76d731d23"
PIN = "c1714d7f67d4ed910fe7c538db3ca0a54d557ccf"
FORMAL = "research/formal-verification/"
LAYER = "research/research-management/RT-00/"
T33 = "research/language-design/RT-01/"
SCALAR = FORMAL + "RT-33/"
REVIEWED = {
    (FORMAL + "RT-32/RT-32-PROOF-FIELD-REPLAY.md", SCALAR + "RT-33-SCALAR-BACKEND-CORRESPONDENCE.md"):
        "candidate Lean renderer and independent production Boogie checks",
    (FORMAL + "RT-32/RT-32-PROOF-FIELD-REPLAY.md", FORMAL + "RT-36/RT-36-TOOLCHAIN-VERDICT-REPLAY.md"):
        "candidate proof applicability and actual Toolchain verdict classification",
    (SCALAR + "RT-33-F64-BACKEND-CORRESPONDENCE.md", SCALAR + "RT-33-I64-CALL-ERROR.md"):
        "separate numeric backends and distinct bounded claims",
    (FORMAL + "VERIFICATION-COVERAGE.md", FORMAL + "VERIFICATION-COVERAGE.ru.md"):
        "language companions at the same historical evidence cutoff",
    (T33 + "RT-01-T33-COOPERATIVE-CLEANUP.md", T33 + "RT-01-T33-COOPERATIVE-HANDOFF.md"):
        "physical worker handoff extends the one-worker fixture",
    (LAYER + "RT-00-BRANCH-RECEIPT-PROVENANCE.md", LAYER + "RT-00-RECEIPT-SOURCE-RESOLUTION.md"):
        "producer scope and historical fields extend an earlier receipt audit",
    (LAYER + "RT-00-RELATIONSHIP-DELTA-REVIEW.md",
     "research/toolchain-and-collaboration/RT-15/GIT-REPRESENTATION-AND-SEMANTIC-MERGE.md"):
        "live and archival authority wording correction with its original boundary",
}
MISSED = {
    SCALAR + "RT-33-I64-CALL-PREMISE-REUSE.md": (SCALAR + "RT-33-I64-CALL-ERROR.md", "exact caller premise and reuse"),
    SCALAR + "RT-33-I64-ERROR-REFINEMENT.md": (SCALAR + "RT-33-I64-PUBLIC-REFINEMENT.md", "error outcomes extend success outcomes"),
    LAYER + "RT-00-REAPI-IMPORT-CLOSURE.md": (LAYER + "RT-00-D-EXTERNAL-SNAPSHOT-PROVENANCE-AUDIT-2026-11-20.md",
                                           "descriptor compilation extends snapshot inventory"),
    LAYER + "RT-00-MCP-SCHEMA-PORTABILITY.md": (LAYER + "RT-00-D-EXTERNAL-SNAPSHOT-PROVENANCE-AUDIT-2026-11-20.md",
                                              "meta-schema validation extends reference checks"),
}
LINK = re.compile(r"\]\(([^)]+)\)")


def exact_line(source, target):
    """Find the exact published line linking the predecessor in the later report."""
    content = subprocess.check_output(["git", "-C", ROOT, "show", f"{PIN}:{source}"], text=True)
    for number, line in enumerate(content.splitlines(), 1):
        resolved = [posixpath.normpath(posixpath.join(posixpath.dirname(source), match.split("#", 1)[0]))
                    for match in LINK.findall(line)]
        if target in resolved:
            return {"line": number, "line_sha256": sha256(line.encode()).hexdigest()}
    raise ValueError(f"No pinned predecessor reference from {source} to {target}")


def main():
    """Validate the frozen screen and preserve controls that its heuristics fail to nominate."""
    module = runpy.run_path(str(WRAPPER))
    old, current = (module["screen"](revision) for revision in (BASE, PIN))
    result = module["delta"](old, current)
    added = {module["key"](row): row for row in result["added"]}
    candidates = {module["key"](row) for row in current["candidates"]}
    blobs = current["source_blobs"]
    reviewed = []
    for paths, finding in REVIEWED.items():
        cue = added[tuple(sorted(paths))]
        reviewed.append({"paths": paths, "blobs": [blobs[path] for path in paths], "cue": cue["sources"],
                         "finding": finding})
    missed = []
    for source, (target, scope) in MISSED.items():
        assert tuple(sorted((source, target))) not in candidates
        missed.append({"source": source, "source_blob": blobs[source], "target": target, "target_blob": blobs[target],
                       "scope": scope, **exact_line(source, target)})
    assert (len(old["candidates"]), len(candidates), len(added), len(result["removed"])) == (683, 780, 97, 0)
    print(json.dumps({"base": BASE, "pin": PIN, "latest_candidate_count": len(candidates), "delta": result,
                      "reviewed": reviewed, "missed_controls": missed,
                      "unreached_without_directory_navigation": current["unreached_research"]},
                     indent=2, ensure_ascii=False, sort_keys=True))


if __name__ == "__main__":
    main()
