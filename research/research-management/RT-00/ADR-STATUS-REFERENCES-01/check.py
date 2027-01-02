"""Verify status references against accepted ADR sources and replay one recovered research pin."""

from collections import Counter
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import sys
import tarfile
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
TREE = "9a50eb5afed59317d10cd53b2171aff0f9b0e69b"
REVIEW_PUBLICATION = "fdc0c642d4c8f37252906ffa4d41b28b02063ecd"
ACCEPT = "7bfb1d878fafc70600222c45443b1b8ebe990eb0"
REPORT_COMMIT = "4da3fea5f21b851e385286ecbedd7d8ce378166f"
BAD_REFERENCE = "4b253db6f1a098d0f249ec6481a7f68a5b0b4dd6"
RECOVERED = "4b253db7152d58d3859e159fbc3f868fbfd28a77"
COLLAB = "research/toolchain-and-collaboration"
ADR = {
    "014": "014-git-semantic-merge.md",
    "015": "015-toolchain-server-semantic-api.md",
    "017": "017-mcp-agent-object-format.md",
}
REWRITE = {
    f"{COLLAB}/RT-19/RT-19-TOOLCHAIN-SERVER-AND-SEMANTIC-DEVELOPMENT-API.md": (55, "live-invariant"),
    f"{COLLAB}/RT-22/RT-22-LLMLANG-GIT-REPOSITORY-AND-WORKTREE-MCP.md": (20, "live-integration-boundary"),
    f"{COLLAB}/RT-23/RT-23-SINGLE-INSTANCE-TOOLCHAIN-AND-INCREMENTAL-MULTI-WORKTREE.md": (456, "live-related-decision"),
    f"{COLLAB}/RT-24/RT-24-MULTI-COMMIT-REPLAY-PREFIXES-2026-11-24.md": (5, "moving-link-in-baseline-label"),
    f"{COLLAB}/RT-19/RT-19-MCP-STDIO-SCHEMA-INTEROPERABILITY-2026-11-24.md": (6, "moving-link-in-baseline-label"),
    f"{COLLAB}/RT-19/RT-19-TRANSACTION-RECOVERY-PROTOCOL-COMPARISON-2026-11-24.md": (16, "recover-edition-and-clarify"),
}
RT19 = f"{COLLAB}/RT-19/RT-19-TRANSACTION-RECOVERY-PROTOCOL-COMPARISON-2026-11-24.md"
TOOLCHAIN = f"{COLLAB}/PROTOTYPES/TOOLCHAIN-SERVER-01"
PRIMITIVES = "research/packages-and-ecosystem/PROTOTYPES"
IDENTITY, INDEX = f"{PRIMITIVES}/PACKAGE-IDENTITY-01", f"{PRIMITIVES}/PACKAGE-INDEX-01"
CUE = re.compile(
    r"(?:proposed|candidate|draft|superseded|rejected) (?:\[)?ADR[- ]?0[0-9]{2}\b|"
    r"ADR[- ]?0[0-9]{2}.*\b(?:is proposed|remains proposed|is superseded|was rejected)\b", re.I
)
STATUS = re.compile(r"^[-*]?\s*\*\*Status(?::\*\*|\*\*\s*[—–-])\s*(.+)$", re.M)


def git(*args):
    """Read immutable Git history under the exact local repository."""
    return subprocess.check_output(("git", "-C", str(ROOT), *args), timeout=90)


def digest(raw):
    """Hash source bytes independently of Git's object framing."""
    return sha256(raw).hexdigest()


def status(revision, path, expected):
    """Extract the exact heading text that supplies the ADR status."""
    raw = git("show", f"{revision}:{path}")
    actual = STATUS.search(raw.decode())[1]
    assert actual.startswith(expected), (revision, path, actual)
    return {"revision": revision, "source": path, "sha256": digest(raw), "status": actual}


def references():
    """Screen the pinned Markdown corpus and distinguish historical context by explicit review."""
    result, documents = [], 0
    with tarfile.open(fileobj=BytesIO(git("archive", TREE, "research")), mode="r:") as tar:
        for item in tar:
            path = item.name
            if not item.isfile() or Path(path).suffix not in (".md", ".mdx"):
                continue
            documents += 1
            raw = tar.extractfile(item).read()
            for index, line in enumerate(raw.decode().splitlines(), 1):
                if not CUE.search(line) or not re.search(r"ADR-0(?:14|15)\b", line):
                    continue
                patch = REWRITE.get(path)
                if patch:
                    assert patch[0] == index and CUE.search(line)
                    updated = git("show", f"{REVIEW_PUBLICATION}:{path}").decode()
                    assert line not in updated and "ADR-0" in updated, path
                    disposition = patch[1]
                elif path.endswith("RT-00-HANDOFF-TECHNICAL-AUDIT-2026-12-18.md"):
                    assert "later accepted" in line
                    disposition = "explicit-historical-and-current-context"
                else:
                    assert path.startswith("research/research-management/") or "/RT-17/" in path or "/RT-19/" in path
                    assert line in git("show", f"{REVIEW_PUBLICATION}:{path}").decode(), path
                    disposition = "preserved-dated-source"
                result.append({"source": path, "line": index, "sha256": digest(raw), "text": line,
                               "disposition": disposition})
    assert len(result) == 19 and len({row["source"] for row in result if row["source"] in REWRITE}) == len(REWRITE)
    return {"markdown_documents": documents, "findings": result,
            "dispositions": Counter(row["disposition"] for row in result)}


def recovered_baseline():
    """Bind the originally printed reference, exact publication parent and two independent test suites."""
    assert BAD_REFERENCE in git("show", f"{REPORT_COMMIT}:{RT19}").decode()
    assert git("rev-parse", f"{REPORT_COMMIT}^").decode().strip() == RECOVERED
    candidates = git("rev-parse", "--disambiguate=4b253db").decode().splitlines()
    assert RECOVERED in candidates and BAD_REFERENCE not in candidates
    assert RECOVERED in git("show", f"{REVIEW_PUBLICATION}:{RT19}").decode()
    archived = git("archive", RECOVERED, TOOLCHAIN, IDENTITY, INDEX)
    with TemporaryDirectory(prefix="llmlang-adr-research-pin-") as work:
        with tarfile.open(fileobj=BytesIO(archived), mode="r:") as tar:
            tar.extractall(work, filter="data")
        suites = {}
        for directory, name in ((TOOLCHAIN, "test_toolchain.py"), (INDEX, "test_content_store.py")):
            run = subprocess.run((sys.executable, "-B", "-m", "unittest", "discover", "-s", directory, "-p", name, "-v"),
                                 cwd=work, env={**os.environ, "PYTHONPATH": os.pathsep.join((IDENTITY, INDEX))},
                                 capture_output=True, text=True, check=True, timeout=60)
            tests = re.findall(r"^(test_.+?) \.\.\. ok$", run.stderr, flags=re.M)
            assert len(tests) == 9 and run.stderr.endswith("\nOK\n"), run.stderr
            suites[name] = {"passed": len(tests), "tests": tests, "source": f"{directory}/{name}",
                            "sha256": digest((Path(work) / directory / name).read_bytes())}
    return {"printed_reference": BAD_REFERENCE, "publication": REPORT_COMMIT, "publication_parent": RECOVERED,
            "suites": suites}


def main():
    """Produce the exact cue, decision and recovered executable receipts."""
    old = git("rev-parse", f"{ACCEPT}^").decode().strip()
    statuses = {number: {"pre_acceptance": status(old, f"draft/adr/{ADR[number]}", "Proposed"),
                         "accepted": status(ACCEPT, f"draft/adr/{ADR[number]}", "Accepted"),
                         "branch": status(TREE, f"draft/adr/{ADR[number]}", "Accepted")}
                for number in ("014", "015")}
    for revision, number, expected in (
        ("8c672288cbb7c9f34b59f7a5d347625683e2e40e", "014", "Proposed"),
        ("e7d5181f72601f6c5e446beeb3b397bc90241fbc", "015", "Proposed"),
        ("e7d5181f72601f6c5e446beeb3b397bc90241fbc", "017", "Accepted"),
    ):
        statuses.setdefault(number, {})["research_baseline"] = status(revision, f"docs/adr/{ADR[number]}", expected)
    print(json.dumps({"tree": TREE, "python": platform.python_version(), "decision_sources": statuses,
                      "reference_scan": references(), "recovered_baseline": recovered_baseline()},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
