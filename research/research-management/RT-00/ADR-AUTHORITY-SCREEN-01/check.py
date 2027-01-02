"""Screen exact research Markdown for explicit ADR status wording and audit conflicts."""

from collections import Counter
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import platform
import re
import subprocess
import tarfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
TREE = "b92dcd9574a04a0946ff13f3f668a0d7bce74aeb"
REPAIR_PUBLICATION = "690236ed71b6fb7d6fabe24f4ce4a7f82da3a971"
ADR_FILE = re.compile(r"draft/adr/(\d{3})-[^/]+\.md$")
HEADER = re.compile(r"^[-*]?\s*\*\*Status(?::\*\*|\*\*\s*[—–-])\s*(\w+)", re.M)
STATES = r"(?P<state>accepted|proposed|superseded|rejected|withdrawn|deprecated)"
ADR = r"(?<![\w-])ADR[- ]?(?P<id>0\d{2})\b"
PATTERNS = {
    "status-before-id": re.compile(r"\b" + STATES + r"\s+(?:status\s+of\s+)?" + ADR, re.I),
    "status-after-id": re.compile(
        ADR + r"\s*(?:\(\s*|[:—]\s*|(?:is|was|remains?|became|stayed)\s+(?:still\s+|separately\s+)?|"
        r"(?:has|had)\s+(?:an?\s+)?|(?:status\s*[:—]?\s*))" + STATES + r"\b", re.I),
}
LINK = re.compile(r"\[([^\[\]\n]+)\]\(([^)\s]+)\)")
FENCE = re.compile(r"^\s*([\x60~]{3,})")
ID = re.compile(ADR, re.I)
PIN_LINK = re.compile(r"^https://github\.com/aivibeflow/LLMLang/blob/([a-f0-9]{40})/((?:docs|draft)/adr/[^#]+)(?:#.*)?$", re.I)


def git(*args):
    """Read exact immutable source bytes from local Git history."""
    return subprocess.check_output(("git", "-C", str(ROOT), *args), timeout=90)


def sha(raw):
    """Identify exact archived byte content."""
    return sha256(raw).hexdigest()


def files():
    """Stream research and decision source files from the single pinned Git tree."""
    archive = git("archive", TREE, "research", "draft/adr")
    with tarfile.open(fileobj=BytesIO(archive), mode="r:") as tar:
        for item in tar:
            if item.isfile() and Path(item.name).suffix in (".md", ".mdx"):
                yield item.name, tar.extractfile(item).read()


def status(raw, path):
    """Read the authoritative status field from the decision source."""
    found = HEADER.search(raw.decode())
    assert found, path
    return found[1].lower()


def explicit_pins(line, number):
    """Resolve absolute same-repository pins that use the matching ADR's link label."""
    pins = set()
    for label, target in LINK.findall(line):
        identifier = ID.search(label)
        match = PIN_LINK.match(target)
        if identifier and identifier["id"] == number and match:
            pins.add(match.groups())
    return sorted(pins)


def scan(path, raw):
    """Collect screen hits from prose while ignoring fenced code and URL destinations."""
    fence = None
    for line_no, line in enumerate(raw.decode().splitlines(), 1):
        if edge := FENCE.match(line):
            marker = edge[1]
            if fence is None:
                fence = marker
            elif fence[0] == marker[0] and len(marker) >= len(fence):
                fence = None
            continue
        if fence or "adr" not in line.lower():
            continue
        prose = LINK.sub(r"\1", line).replace("*", "").replace(chr(96), "")
        found = {}
        for name, pattern in PATTERNS.items():
            for match in pattern.finditer(prose):
                key = (match["id"], match["state"].lower())
                found.setdefault(key, []).append(name)
        for (number, claim), cues in sorted(found.items()):
            yield {"path": path, "line": line_no, "source_sha256": sha(raw),
                   "adr": number, "status_cue": claim, "patterns": cues, "text": line,
                   "explicit_pins": explicit_pins(line, number)}


def resolve(history):
    """Check any explicitly linked historical decision status and its exact bytes."""
    resolved = []
    for revision, path in history:
        raw = git("show", f"{revision}:{path}")
        resolved.append({"revision": revision, "path": path, "status": status(raw, path), "sha256": sha(raw)})
    return resolved



COLLAB = "research/toolchain-and-collaboration"
ACCEPT = "7bfb1d878fafc70600222c45443b1b8ebe990eb0"
PROPOSED = "f796e3c5e13783924367f4662848ca0a69a36182"
RT19 = f"{COLLAB}/RT-19/RT-19-WORKSPACE-PERSISTENCE-TRANSACTION-BOUNDARY-RECHECK-2026-11-23.md"
RT20 = f"{COLLAB}/RT-20/RT-20-LLM-PATCH-PLANNING-AND-HASH-PROPAGATION.md"
RT22 = f"{COLLAB}/RT-22/RT-22-LLMLANG-GIT-REPOSITORY-AND-WORKTREE-MCP.md"
RT27 = f"{COLLAB}/RT-27/GIT-BINARY-SPG-STORAGE-EFFICIENCY.md"
DRAFT_PATHS = {"014": "014-git-semantic-merge.md", "015": "015-toolchain-server-semantic-api.md"}
PUBLICATION_PINS = {RT19: "8c114817028f98d74c65bfeb723d5d386d1b17d0",
                    RT27: "824c2960aa65dbecdba8aade85175f0c221f1f3f"}
REPAIRS = {
    (RT19, 28): ("pin-original-baseline", "At the experiment baseline, [ADR-014]"),
    (RT20, 9): ("correct-live-reference", "defines the Toolchain and workspace architecture."),
    (RT20, 454): ("correct-live-reference", "accepted Git reconstruction and semantic merge direction"),
    (RT22, 212): ("correct-live-reference", "accepted Git reconstruction and semantic merge direction"),
    (RT27, 310): ("pin-original-baseline", "ADR-014 at report publication"),
}
BEFORE_ACCEPTANCE = {
    "RESEARCH-CORPUS-AUDIT-2026-11-20.md": {80},
    "RESEARCH-CORPUS-CROSS-CUTTING-ALIGNMENT-REVIEW-2026-11-20.md": {58, 103},
    "RESEARCH-CORPUS-SEMANTIC-RELATIONSHIP-REVIEW-2026-11-20.md": {60, 62},
    "RESEARCH-CORPUS-SEMANTIC-TRACEABILITY-2026-11-20.md": {267, 634},
    "RT-00-B-03-CURRENT-MAIN-DELTA-REVIEW-2026-11-23.md": {92},
    "RT-00-G-CURRENT-STATUS-AND-EXIT-REPORT-2026-11-21.md": {104},
    "RESEARCH-SCENARIO-95-EXECUTION-2026-11-20.md": {30, 78},
}


def review(cue):
    """Record the contextual disposition and verify any live repair or historical link."""
    path, line = cue["path"], cue["line"]
    filename = Path(path).name
    if cue["compares_as"] == "same":
        if filename == "RT-00-QUALITY-RULES-CLAIM-COHORT2-RERUN-2026-11-23.md" and line == 57:
            assert "do not establish" in cue["text"]
            return "non-asserting-cue"
        return "status-consistent"
    assert cue["compares_as"] == "different" and cue["status_cue"] == "proposed"
    if (path, line) in REPAIRS:
        disposition, expected = REPAIRS[(path, line)]
        current = git("show", f"{REPAIR_PUBLICATION}:{path}").decode()
        assert expected in current and cue["text"] not in current.splitlines()
        if disposition == "pin-original-baseline":
            revision = PUBLICATION_PINS[path]
            historic = f"docs/adr/{DRAFT_PATHS[cue['adr']]}"
            assert f"{revision}/{historic}" in current
            assert status(git("show", f"{revision}:{historic}"), historic) == "proposed"
        return disposition
    if filename == "RT-19-MCP-STDIO-SCHEMA-INTEROPERABILITY-2026-11-24.md" and line == 6:
        assert any(item["status"] == "proposed" for item in cue["explicit_pins"])
        return "explicit-historical-context"
    assert line in BEFORE_ACCEPTANCE.get(filename, set()), cue
    assert cue["text"] in git("show", f"{REPAIR_PUBLICATION}:{path}").decode().splitlines()
    return "preserved-dated-context"


def authority_history():
    """Check status at the acceptance change, earlier proposal snapshot and repair baselines."""
    pins = {}
    for number, filename in DRAFT_PATHS.items():
        pins[number] = resolve([(PROPOSED, f"draft/adr/{filename}"), (ACCEPT, f"draft/adr/{filename}")])
        assert [item["status"] for item in pins[number]] == ["proposed", "accepted"]
    pins["workspace-experiment"] = resolve([
        (PUBLICATION_PINS[RT19], f"docs/adr/{filename}") for filename in DRAFT_PATHS.values()
    ])
    pins["storage-report-publication"] = resolve([(PUBLICATION_PINS[RT27], f"docs/adr/{DRAFT_PATHS['014']}")])
    assert all(item["status"] == "proposed" for key in ("workspace-experiment", "storage-report-publication")
               for item in pins[key])
    return pins


def evidence():
    """Read the complete pinned corpus and compare every cue with exact status metadata."""
    decisions, candidates = {}, []
    documents = 0
    for path, raw in files():
        if match := ADR_FILE.match(path):
            decisions[match[1]] = {"path": path, "sha256": sha(raw), "status": status(raw, path)}
        elif path.startswith("research/"):
            documents += 1
            candidates.extend(scan(path, raw))
    for cue in candidates:
        cue["explicit_pins"] = resolve(cue["explicit_pins"])
        decision = decisions.get(cue["adr"])
        cue["authority_status"] = decision["status"] if decision else None
        cue["compares_as"] = ("same" if cue["status_cue"] == cue["authority_status"]
                              else "different" if decision else "missing-id")
        cue["context"] = review(cue)
    return {"tree": TREE, "python": platform.python_version(), "research_documents": documents,
            "authority_history": authority_history(),
            "context_counts": Counter(cue["context"] for cue in candidates),
            "decisions": decisions, "status_cues": sorted(candidates, key=lambda cue: (cue["path"], cue["line"], cue["adr"])),
            "screen_counts": Counter(cue["compares_as"] for cue in candidates)}


if __name__ == "__main__":
    print(json.dumps(evidence(), indent=2, ensure_ascii=False, sort_keys=True))
