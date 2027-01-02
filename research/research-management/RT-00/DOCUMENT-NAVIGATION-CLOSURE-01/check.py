"""Check exact inbound navigation before and after the thematic index links."""

from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import platform
import subprocess
import sys
import tarfile
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(ROOT / ".github/scripts"))
from audit_research_index_coverage import audit, extract_targets, resolve_local_target
from audit_research_index_reachability import measure

BEFORE = "1daecb1e13b8f0c65ee4e7af38adadabc22bb1ad"
AFTER = "b6bf16f6a92e6733df3c4810fc0526aad86b2321"


def git(*args):
    """Read immutable tree data from the repository."""
    return subprocess.check_output(["git", *args], cwd=ROOT)


def docs(revision, root):
    """Extract only the pinned research documents and root plan for navigation checks."""
    revisions = git("ls-tree", "-r", "--name-only", "-z", revision, "--", "research", "PLAN.md").decode().split("\0")
    selected = {name for name in revisions if Path(name).suffix.lower() in (".md", ".mdx")}
    with subprocess.Popen(["git", "archive", revision, "research", "PLAN.md"], cwd=ROOT,
                          stdout=subprocess.PIPE) as archive:
        with tarfile.open(mode="r|", fileobj=archive.stdout) as stream:
            for member in stream:
                if member.name not in selected:
                    continue
                assert member.isfile()
                path = root / member.name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(stream.extractfile(member).read())
        assert archive.wait(timeout=10) == 0
    assert len(list(root.rglob("*.md")) + list(root.rglob("*.mdx"))) == len(selected)


def scoped_navigation(root):
    """Retain only inbound and reachable document observations from the two indices."""
    incoming = audit(root)["research_documents_with_zero_inbound"]
    summary = measure(root)["summary"]
    return {"zero_inbound": incoming, "documents": summary["markdown_mdx_documents"],
            "explicitly_reachable": summary["documents_reachable_by_document_links"]}


def main():
    """Verify every newly added link targets a previously unlinked exact document."""
    changed = git("diff", "--name-only", BEFORE, AFTER, "--", "research").decode().splitlines()
    assert len(changed) == 9 and all(Path(name).name == "README.md" for name in changed)
    added = {}
    with TemporaryDirectory(prefix="llmlang-document-navigation-") as scratch:
        before, after = (Path(scratch) / label for label in ("before", "after"))
        docs(BEFORE, before)
        docs(AFTER, after)
        old = scoped_navigation(before)
        new = scoped_navigation(after)
        assert old["documents"] == new["documents"] == 1495
        assert old["explicitly_reachable"] == 1419 and new["explicitly_reachable"] == 1495
        assert len(old["zero_inbound"]) == 65 and not new["zero_inbound"]
        for name in changed:
            old_index, new_index = (base / name for base in (before, after))
            previous = set(extract_targets(old_index.read_text()))
            updated = set(extract_targets(new_index.read_text()))
            assert previous <= updated
            for href in sorted(updated - previous):
                target = resolve_local_target(after, new_index, href)
                assert target in old["zero_inbound"] and target not in added
                file = after / target
                assert file.read_bytes() == (before / target).read_bytes()
                added[target] = {"index": name, "link": href, "sha256": sha256(file.read_bytes()).hexdigest()}
        assert added.keys() == set(old["zero_inbound"])
        assert {row["index"] for row in added.values()} == set(changed)
    print(json.dumps({"before": BEFORE, "after": AFTER, "python": platform.python_version(),
                      "before_navigation": old, "after_navigation": new, "links": added,
                      "links_by_index": Counter(row["index"] for row in added.values())}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
