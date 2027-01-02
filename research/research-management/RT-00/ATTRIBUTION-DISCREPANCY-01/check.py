"""Bind exact historical report statements to workflow metadata and rerun scoped tests."""

import ast
from collections import Counter
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PIN = "6b5302ce55425fd1a172938040e2d907486f6428"
PYTHON_27 = "11b884f312a62b60f7f6a6a01de1d6c46dc68c1e"
PYTHON_30 = "81510bff28a5bd695f918efd3f9cf6ebeaaf2618"
LEAN = "121612be622ce0c8f0e31b28d1cba7ef17bce6ea"
LEAN_V2 = "7f63cff6dbe645719a90d2fb14937d42361cdee3"
OLD_REPORT = "research/RESEARCH-SCENARIO-32-CANONICAL-TYPED-RELATIONAL-QUERY-IR.md"
CURRENT_REPORT = "research/formal-verification/RT-07/RESEARCH-SCENARIO-32-CANONICAL-TYPED-RELATIONAL-QUERY-IR.md"
PROTOTYPE = "research/PROTOTYPES/DEPENDENCY-GRAPH-01"
TEST = "tests/test_qf_lia_profile.py"
RT00 = "research/research-management/RT-00"
E_PATH = "research/RT-00-E-GLOBAL-LINK-AND-ANCHOR-AUDIT-2026-11-21.md"
RCA_PATH = "research/RESEARCH-CORPUS-AUDIT-2026-11-20.md"
OLDER = "9b780f67b3e4a33cee32e3e0c0200ea395be1848"
HEADER = "94f459d4facfde50ca0eae62d5b801e1d1f6ff96"
B6 = "3643ea099bdd89c64e9fa468bddbc3ad29e80155"
LATER = "1e20da507308bccdb5780ad4834e939d0f3bb8eb"


def git(*args):
    """Read immutable Git objects."""
    return subprocess.check_output(["git", *args])


def exact(revision, path):
    """Read a path from an explicit tree."""
    return git("show", f"{revision}:{path}")


def digest(raw):
    """Identify exact source bytes."""
    return sha256(raw).hexdigest()


def reproduce_python(revision):
    """Materialize only the pinned Python sources and run the named focused file."""
    tracked = git("ls-tree", "-r", "-z", revision, f"{PROTOTYPE}/src", f"{PROTOTYPE}/{TEST}")
    hashes = {}
    with TemporaryDirectory(prefix="llmlang-qflia-attribution-") as temporary:
        directory = Path(temporary)
        for entry in tracked.decode().split("\0"):
            if not entry:
                continue
            fields, path = entry.split("\t", 1)
            _, kind, oid = fields.split()
            assert kind == "blob"
            leaf = path.removeprefix(f"{PROTOTYPE}/")
            data = git("cat-file", "blob", oid)
            hashes[leaf] = {"blob": oid, "sha256": digest(data)}
            local = directory / leaf
            local.parent.mkdir(parents=True, exist_ok=True)
            local.write_bytes(data)
        classes = [node for node in ast.parse((directory / TEST).read_text()).body if isinstance(node, ast.ClassDef)]
        names = [item.name for node in classes for item in node.body
                 if isinstance(item, ast.FunctionDef) and item.name.startswith("test_")]
        assert len(names) == len(set(names))
        run = subprocess.run([sys.executable, "-B", "-m", "unittest", "discover", "-s", "tests", "-p", Path(TEST).name],
                             cwd=directory, env=dict(os.environ, PYTHONPATH="", PYTHONNOUSERSITE="1"),
                             check=True, capture_output=True, text=True)
        observed = re.search(r"Ran (\d+) tests? in ", run.stderr)
        assert observed and int(observed[1]) == len(names) and run.stderr.endswith("\nOK\n")
        return {"inputs": hashes, "tests": sorted(names), "passed": len(names),
                "tree": git("rev-parse", f"{revision}:{PROTOTYPE}").decode().strip()}


def source_chronology(remote):
    """Compare the dated Python text and the separate Lean workflow at exact sources."""
    old = exact(PYTHON_27, OLD_REPORT)
    updated = exact(PYTHON_30, OLD_REPORT)
    current = exact(PIN, CURRENT_REPORT)
    assert b"**27 tests passed**" in old and b"30 focused tests pass" not in old
    assert all(b"**27 tests passed**" in raw and b"30 focused tests pass" in raw for raw in (updated, current))
    assert b"Implement a strict Lean-side decoder" in old
    assert b"has now been added" in old and b"latest CI result for these additions is pending" in old
    assert b"44180154227" in updated and b"44180154227" in current
    evidence = {pin: reproduce_python(pin) for pin in (PYTHON_27, PYTHON_30, PIN)}
    assert [entry["passed"] for entry in evidence.values()] == [27, 30, 30]
    added = sorted(set(evidence[PYTHON_30]["tests"]) - set(evidence[PYTHON_27]["tests"]))
    assert len(added) == 3
    assert set(evidence[PYTHON_27]["tests"]) < set(evidence[PYTHON_30]["tests"])
    assert evidence[PYTHON_30]["tests"] == evidence[PIN]["tests"]
    workflow = exact(LEAN, ".github/workflows/logos-binding.yml")
    decoder_path = f"{PROTOTYPE}/logos_binding/LLMLangLogosBinding.lean"
    decoder = exact(LEAN, decoder_path)
    newer_decoder = exact(PYTHON_30, decoder_path)
    old_check = b'if schema != "llmlang.qf_lia.relational-query/1"'
    new_check = b'if schema != "llmlang.qf_lia.relational-query/2"'
    assert old_check in decoder and new_check not in decoder and b"factor_left" not in decoder
    assert new_check in newer_decoder and old_check not in newer_decoder and b"factor_left" in newer_decoder
    assert b"lean4:v4.34.0" in workflow and b"lake build LLMLangLogosBinding" in workflow
    assert b"lake env lean --run Main.lean" in workflow and b"decodeQueryTerm" in decoder
    run = remote["runs"]["44180154227"]
    job, = remote["jobs"]["44180154227"]
    assert run["head_sha"] == LEAN and run["event"] == "push"
    assert run["conclusion"] == job["conclusion"] == "success"
    assert any(step["name"] == "Run parser-state binding and semantic correspondence tests"
               and step["conclusion"] == "success" for step in job["steps"])
    v2 = remote["runs"]["44185102839"]
    v2_job, = remote["jobs"]["44185102839"]
    window = remote["version_2_workflow_window"]
    assert window["total_count"] == len(window["workflow_runs"]) == 4
    assert {row["id"] for row in window["workflow_runs"] if row["conclusion"] == "success"} == {v2["id"]}
    assert v2["head_sha"] == LEAN_V2 and v2["event"] == "push"
    assert v2["conclusion"] == v2_job["conclusion"] == "success"
    assert any(step["name"] == "Run parser-state binding and semantic correspondence tests"
               and step["conclusion"] == "success" for step in v2_job["steps"])
    v2_workflow = exact(LEAN_V2, ".github/workflows/logos-binding.yml")
    assert v2_workflow == exact(PYTHON_30, ".github/workflows/logos-binding.yml")
    assert exact(LEAN_V2, decoder_path) == newer_decoder
    v2_fixture = f"{PROTOTYPE}/logos_binding/Main.lean"
    assert exact(LEAN_V2, v2_fixture) != exact(PYTHON_30, v2_fixture)
    return {"source_sha256": {PYTHON_27: digest(old), PYTHON_30: digest(updated), PIN: digest(current)},
            "python_focused": evidence, "added_in_30": added,
            "lean_run": {"id": run["id"], "commit": LEAN, "workflow_sha256": digest(workflow),
                         "decoder_sha256": digest(decoder), "schema": 1,
                         "disposition": "workflow-job-confirmed-no-raw-log"},
            "later_version_2_decoder": {"commit": PYTHON_30, "decoder_sha256": digest(newer_decoder),
                                       "schema": 2, "run_id": v2["id"], "run_commit": LEAN_V2,
                                       "run_workflow_sha256": digest(v2_workflow),
                                       "run_fixture_sha256": digest(exact(LEAN_V2, v2_fixture)),
                                       "earlier_fixture_sha256": digest(exact(PYTHON_30, v2_fixture)),
                                       "disposition": "later-workflow-job-confirmed-no-raw-log"}}


def historical_document(blob):
    """Verify exact historical Git blob identity for the recovered source prose."""
    archive = json.loads((HERE / "historical-sources.json").read_bytes())
    text = archive[blob]
    actual = subprocess.check_output(["git", "hash-object", "--stdin"], input=text.encode()).decode().strip()
    assert actual == blob
    return text


def project_tree(remote, sha):
    """Reconstruct the exact Markdown membership from a complete GitHub Git tree projection."""
    commit = remote["merge_commits"][sha]
    tree = remote["document_rosters"][sha]
    assert commit["sha"] == sha and commit["tree"] == tree["sha"] and not tree["truncated"]
    documents = tree["documents"]
    roster = {row["path"]: row["sha"] for row in documents}
    assert len(documents) == len(roster)
    assert all(path.startswith("research/") and Path(path).suffix in {".md", ".mdx"} for path in roster)
    return roster, dict(Counter(Path(path).suffix for path in roster))


def check_link_attribution(remote):
    """Keep separate merge inputs, stated occurrence counts and unavailable raw downloads."""
    rosters = {}
    counts = {}
    for sha in (OLDER, HEADER, B6, LATER):
        rosters[sha], counts[sha] = project_tree(remote, sha)
    assert [counts[sha] for sha in (OLDER, HEADER, B6)] == [{".md": 253, ".mdx": 3}] * 3
    assert counts[LATER] == {".md": 285, ".mdx": 3}
    assert rosters[OLDER].keys() == rosters[HEADER].keys() == rosters[B6].keys()
    changes = {}
    for a, b in ((OLDER, HEADER), (HEADER, B6), (B6, LATER)):
        before, after = rosters[a], rosters[b]
        changed = sorted(path for path in before.keys() & after.keys() if before[path] != after[path])
        changes[f"{a}..{b}"] = {"added": len(after.keys() - before.keys()), "removed": len(before.keys() - after.keys()),
                                "changed": changed}
        if b != LATER:
            assert set(changed) == {E_PATH, RCA_PATH}
    first_source = historical_document(rosters[OLDER][E_PATH])
    earlier = historical_document(rosters[HEADER][E_PATH])
    carried = historical_document(rosters[B6][E_PATH])
    assert "pending the refreshed current-main PR scan" in first_source
    assert rosters[B6][E_PATH] == rosters[LATER][E_PATH]
    b6_path = f"{RT00}/RT-00-B-06-UNIFIED-CONTRADICTIONS-AND-UNRESOLVED-REGISTER-2026-11-21.md"
    b6 = exact(PIN, b6_path).decode().split("### E follow-up result — PR #160", 1)[1].split("## 13.", 1)[0]
    live = exact(PIN, f"{RT00}/{Path(E_PATH).name}").decode()
    later = live.split("## 7. Latest-main", 1)[1]
    assert "2,890 occurrences" in carried.split("## 6. Disposition", 1)[1] and OLDER in carried
    for total in ("3,142", "1,797", "1,263"):
        assert total in later
    observed = {}
    for sha, run_id, artifact_id, numbers, text in (
        (OLDER, "44941928320", "14722285577", (2890, 1318, 1641, 82, 1167), earlier),
        (HEADER, "44942627405", "14721939022", (2891, 1318, 1641, 82, 1168), carried.split("## 6. Disposition", 1)[0]),
        (B6, "44942704138", "14721739745", (2891, 1318, 1641, 82, 1168), b6),
        (LATER, "44951564661", "14725687794", (3142, 1463, 1797, 82, 1263), later),
    ):
        run = remote["runs"][run_id]
        artifact = remote["artifacts"][artifact_id]
        job, = remote["jobs"][run_id]
        commit = remote["merge_commits"][sha]
        assert run["head_sha"] == artifact["head_sha"] == commit["parents"][1]
        assert run["id"] == artifact["run"] and str(run["id"]) + "-1" in artifact["name"]
        assert run["event"] == "pull_request" and run["path"] == ".github/workflows/research-link-anchor-audit.yml"
        assert job["conclusion"] == run["conclusion"] == "success"
        assert str(run["id"]) in text and sha in text and str(artifact["id"]) in text
        assert all(f"{number:,}" in text for number in numbers)
        total, unique, accepted, errors, excluded = numbers
        assert total == accepted + errors + excluded
        expected_digest = artifact["digest"].removeprefix("sha256:")
        if sha != B6:
            assert expected_digest in text
        assert not remote["artifact_downloads"][artifact_id]["exact_zip_retrieved"]
        observed[sha] = {"first_parent": commit["parents"][0], "workflow_head": run["head_sha"],
                         "run_id": run["id"], "artifact_id": artifact["id"], "artifact_digest_metadata": artifact["digest"],
                         "document_counts": counts[sha], "raw_scan_reproduced": False,
                         "reported": {"occurrences": total, "unique": unique, "accepted": accepted,
                                      "errors": errors, "excluded": excluded}}
    return {"observations": observed, "tree_changes": changes,
            "current_e_blob_sha256": digest(live.encode()), "b6_reported_slice_sha256": digest(b6.encode())}


def main():
    """Reconstruct the bounded discrepancy ledger."""
    remote_path = HERE / "remote.json"
    remote = json.loads(remote_path.read_bytes())
    result = {"baseline": PIN, "remote_sha256": digest(remote_path.read_bytes()),
              "protocol_sha256": digest((HERE / "scope.md").read_bytes()),
              "git": git("--version").decode().strip(), "python": platform.python_version(),
              "qf_lia": source_chronology(remote), "link_attribution": check_link_attribution(remote)}
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
