"""Check the current architecture notes against the exact historical bilingual sources."""

from hashlib import sha1, sha256
from pathlib import Path
import json
import platform
import re
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
BASE = "9176a0144c43833b77511af6c1c71bdcea6d6797"
PIN = "48317019735999b60ed4e4de3ca2b6763a0c43b6"
PAIRS = {
    "concept": "research/language-design/RT-01/LLMLang-CONCEPT.md",
    "verification": "research/formal-verification/RT-07/LLMLang-FORMAL-VERIFICATION.md",
    "coverage": "research/formal-verification/VERIFICATION-COVERAGE.md",
    "feasibility": "research/research-management/LLMLANG-FEASIBILITY-SUMMARY.md",
}
ADRS = {
    "082": "draft/adr/082-native-verification-ir-and-vcg.md",
    "083": "draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md",
}


def git(*args):
    """Resolve only exact named Git objects and paths."""
    return subprocess.check_output(["git", *args], cwd=ROOT)


def blob(revision, path):
    """Bind one immutable source round-trip to its exact Git identity."""
    ref = f"{revision}:{path}"
    value = git("show", ref)
    sha = git("rev-parse", ref).decode().strip()
    assert sha1(f"blob {len(value)}\0".encode() + value).hexdigest() == sha
    return value.decode(), sha


def only_line(text, prefix):
    """Return the unique line carrying the identified architecture note."""
    result = [line for line in text.splitlines() if line.startswith(prefix)]
    assert len(result) == 1, result
    return result[0]


def changed_note(label, language, previous, current):
    """Verify the evidence body is byte-identical when the reviewed live note is removed."""
    if label == "coverage":
        note = only_line(current, "> **Current architecture.**")
        if language == "russian":
            original = only_line(previous, "> Architecture update (2026-12-18):")
            assert current.replace(note, original, 1) == previous
        else:
            assert current.replace(note + "\n\n", "", 1) == previous
        return note
    if language == "russian" and label in {"concept", "verification"}:
        note = only_line(current, "> [ADR-083]")
        assert current.replace(">\n" + note + "\n", "", 1) == previous
        return note
    assert current == previous
    return None


def main():
    """Check bilingual note additions and reproduce the archived coverage matrix audit."""
    tree = set(git("ls-tree", "-r", "--name-only", PIN, "--", "research").decode().splitlines())
    names = {str(Path(path).with_suffix(".ru.md")) for path in PAIRS.values()}
    assert {path for path in tree if path.endswith(".ru.md")} == names
    statuses = {}
    for name, path in ADRS.items():
        content, identity = blob(PIN, path)
        assert re.search(r"(?m)^- \*\*Status\*\* — Accepted$", content)
        assert (ROOT / path).read_text() == content
        statuses[name] = {"path": path, "blob": identity, "status": "Accepted"}
    records = {}
    for name, english in PAIRS.items():
        records[name] = {}
        for language, path in (("english", english), ("russian", str(Path(english).with_suffix(".ru.md")))):
            prior, identity = blob(PIN, path)
            current = (ROOT / path).read_text()
            original = blob(BASE, path)[1] if path != PAIRS["coverage"] else None
            note = changed_note(name, language, prior, current)
            if note:
                assert "ADR-083" in note and "Direct external SMT remains eligible" in note
                for target in re.findall(r"\]\(([^)]*)\)", note):
                    assert ((ROOT / path).parent / target).is_file(), target
            records[name][language] = {"path": path, "original_blob": original, "before_blob": identity,
                                        "current_digest": sha256(current.encode()).hexdigest(), "note": note}
    assert records["coverage"]["english"]["note"] == records["coverage"]["russian"]["note"]
    archive = HERE.parent / "VERIFICATION-COVERAGE-COMPANION-01"
    old_receipt = (archive / "evidence.json").read_bytes()
    rerun = subprocess.check_output(["python3", "-B", archive / "check.py"], cwd=ROOT)
    assert rerun == old_receipt
    print(json.dumps({"baseline": BASE, "pin": PIN, "python": platform.python_version(), "pairs": records,
                      "authorities": statuses, "historical_coverage_sha256": sha256(rerun).hexdigest()},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
