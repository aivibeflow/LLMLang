"""Independent checks of ADR-062 function-owned proofs and published Git recovery."""
import argparse
import base64
import json
import os
import shutil
import subprocess
from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory

from bootstrap_spg_framing_e2e import canonical_row_digest
from unified_static_contract_e2e import OWNER, apply, prepare, publish, session, verify
from static_initializer import slot, initialize


def digest(value):
    return sha256(json.dumps(value, separators=(",", ":"), sort_keys=True).encode()).hexdigest()


def validate(client, work, ids, manifest, other, generated, package=False, cold=False):
    response = verify(client, work)
    stats = response["cache_stats"]
    report = response["report"]["report"]
    row, = [r for r in report["state_construction_checks"] if r["implementation_hash"] == ids["init"]]
    assert stats["boogie_batches_started"] == 0
    if package:
        assert stats["direct_z3_checks_started"] == int(cold)
        assert stats["certificates"] == {"generated": 0, "replayed": 2}
    else:
        assert stats["direct_z3_checks_started"] == (2 - other if generated else 0)
        assert report["reused_state_checks"] == (0 if generated and not other else 1)
    assert (row.get("verification_run_reuse", {}).get("source") == "package") == package
    assert "static_revision" not in row and row["status"] == "VERIFIED"
    assert row["solver_check"] is generated
    return check_construction(ids, manifest, row, generated, 0, other)


def check_construction(ids, manifest, row, generated, n, other):
    owner, name = OWNER, "counter"
    key = json.dumps([owner, name], separators=(",", ":"))
    content = dict(name=name, struct_impl_hash=ids["state"],
                   canonical_initializer=slot(ids, ids["init"])["canonical_initializer"])
    revision = canonical_row_digest(key, content).hex()
    assert json.loads(ids[name]) == [owner, name, revision]
    subject = ids["init"]
    assert row["state"] == dict(n=n, other=other)
    premise = digest(["closed-record-construction/v1", subject, ids["state"], ids["bound"],
                      ids["type"], ids["layout"]])
    # Independently spell the entire typed query, including the unconstrained-by-rule
    # second field. A stale proof of the first projection must still miss.
    wire = "(set-logic QF_LIA)\n"
    for i, value in enumerate((n, other)):
        wire += f"(declare-const slot_{premise}_{i} Int)\n(assert (= slot_{premise}_{i} {value}))\n"
    wire += f"(assert (not (= slot_{premise}_0 {n})))\n(check-sat)\n(exit)\n"
    return check_wire(manifest, row, generated, wire)


def check_wire(manifest, row, generated, wire):
    fmt = "alethe/carcara-qf-lia-v1"
    semantics = [manifest["language_version"], manifest["language_component_registry_digest"]]
    query = digest(["llmlang-certificate-query/v1", fmt, semantics, wire])
    evidence = row["certificate_evidence"]
    assert query == row["certificate_query_digest"] == evidence["query_digest"]
    assert evidence["source"] == ("generated" if generated else "replayed")
    assert row["checked_certificate"]["format"] == fmt
    payload = base64.b64decode(row["checked_certificate"]["payload"], validate=True)
    assert 0 < len(payload) < 10000
    for var, field in (("CVC5", "configured_producer_executable"), ("CARCARA", "checker_executable")):
        path = Path(os.environ["LLMLANG_CERTIFICATE_" + var])
        assert sha256(path.read_bytes()).hexdigest() == evidence["tools"][field]
    # Run the pinned checker again on our independently reconstructed bytes.
    with TemporaryDirectory() as tmp:
        query_file, proof_file = Path(tmp) / "query.smt2", Path(tmp) / "proof.alethe"
        query_file.write_bytes(wire.encode())
        proof_file.write_bytes(payload)
        verdict = subprocess.check_output([os.environ["LLMLANG_CERTIFICATE_CARCARA"], "check",
                                           proof_file, query_file], text=True, timeout=5)
        assert verdict.strip() == "valid"
    return dict(implementation=row["implementation_hash"], structure=row["struct_impl_hash"], contract=row["contract_hash"], rule=row["rule_hash"],
                query=query, wire_bytes=len(wire), wire_sha256=sha256(wire.encode()).hexdigest(),
                payload_bytes=len(payload), payload_sha256=sha256(payload).hexdigest(),
                tools=evidence["tools"], semantics=semantics), wire, payload


def tables(client):
    return client.call("inspect_spg", {"package_name": OWNER, "mode": "raw"})["tables"]


def git_recovery(root, updated):
    repo = root / "git"
    shutil.copytree(updated["package_path"], repo / OWNER)
    def git(*args):
        subprocess.run(["git", "-C", repo, *args], check=True)
    git("init", "-q")
    git("add", OWNER)
    git("-c", "user.name=MCP", "-c", "user.email=test@example.invalid", "commit", "-qm", "Export")
    clean = root / "clean"
    git("clone", "-q", "--no-local", ".", str(clean))
    return clean


def exercise(binary, root, store, damage):
    source, target = root / "source", root / "target"
    with session(binary, source, store) as client:
        w, ids = prepare(client)
        w, first = initialize(client, w, ids, "n: 0i8, other: 0i8")
        ids.update(w["identities"], init=first)
        manifest = w["manifest"]
        w = apply(client, w, "shared", slot(ids, first, "shared"))
        original = validate(client, w, ids, manifest, 0, True)
        assert validate(client, w, ids, manifest, 0, False) == original
        old = publish(client, w)
        before = tables(client)
        w = client.call("open_workspace", {"package_name": OWNER})
        w = apply(client, w, "reassert", slot(ids, first, previous=ids["counter"]))
        assert w["identities"]["counter"] == ids["counter"]
        unchanged = verify(client, w)
        replay, = unchanged["report"]["report"]["state_construction_checks"]
        assert replay["verification_run_reuse"]["run_id"] in before["verification_runs"]
        assert unchanged["cache_stats"]["direct_z3_checks_started"] == 0
        w, second = initialize(client, w, ids, "n: 0i8, other: 1i8", previous=ids["counter"])
        changed = {**ids, **w["identities"], "init": second}
        assert first != second and ids["counter"] != changed["counter"]
        current = validate(client, w, changed, manifest, 1, True)
        assert current[0]["query"] != original[0]["query"]
        updated = publish(client, w)
        assert updated["version_hash"] != old["version_hash"]
        after = tables(client)
        assert before["functions"].items() <= after["functions"].items()
        # A real selection edit restamps the current obligations. The
        # unchanged construction can still recheck its exact local proof.
        assert before["verification_obligations"].keys().isdisjoint(after["verification_obligations"])
        assert len(before["verification_runs"]) == 1 and len(after["verification_runs"]) == 2
        assert len({r["obligationHash"] for r in after["verification_runs"].values()}) == 2
        assert all("certificate" in r for r in after["verification_runs"].values())
        assert len(after["versions"]) == 1 and len(after["static_variables"]) == 2
        assert ids["counter"] not in after["static_variables"]
        clean = git_recovery(root, updated)
    for restart in (False, True):
        with session(binary, target, store) as client:
            if not restart:
                loaded = client.call("import_package", {"path": str(clean / OWNER)})
                assert loaded["version_hash"] == updated["version_hash"]
            assert tables(client) == after
            w = client.call("open_workspace", {"package_name": OWNER})
            assert validate(client, w, changed, manifest, 1, False, True, cold=not restart) == current
            assert validate(client, w, ids, manifest, 0, False, True) == original
            rows = verify(client, w)["report"]["report"]["state_construction_checks"]
            assert len(rows) == 2
            for row in rows:
                hit = row["verification_run_reuse"]
                assert hit["source"] == "package" and hit["certificate_rechecked"]
                run = after["verification_runs"][hit["run_id"]]
                assert run["certificate"] == row["checked_certificate"]
                obligation = after["verification_obligations"][run["obligationHash"]]
                assert obligation["callerImplHash"] == row["implementation_hash"]
    if damage:
        bad = root / "bad"
        subprocess.run([damage, clean / OWNER, bad], check=True)
        with session(binary, root / "repair", store) as client:
            loaded = client.call("import_package", {"path": str(bad)})
            assert loaded["version_hash"] == updated["version_hash"]
            w = client.call("open_workspace", {"package_name": OWNER})
            result = verify(client, w)
            rows = result["report"]["report"]["state_construction_checks"]
            assert len(rows) == 2
            assert all(r["solver_check"] and "verification_run_reuse" not in r for r in rows), rows
            assert result["cache_stats"]["direct_z3_checks_started"] == 3
            assert result["cache_stats"]["certificates"]["generated"] == 2
            assert {r["certificate_query_digest"] for r in rows} == {original[0]["query"], current[0]["query"]}
    return [dict(item[0], version=version["version_hash"]) for item, version in ((original, old), (current, updated))]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--damage", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        a, b = [exercise(args.binary.resolve(), Path(tmp) / store, store, args.damage) for store in ("file", "sqlite")]
        assert a == b
        print(json.dumps(a, sort_keys=True, indent=2))
