"""Compare an ADR-062 initializer with an eligible function-owned Alethe run."""
import argparse
import base64
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from bootstrap_spg_framing_e2e import canonical_row_digest
from mcp_e2e import local, scope
from unified_static_contract_e2e import OWNER, apply, create, declaration, publish, session, slot, verify
from verification_certificate_target import author, check


def digest(value):
    return sha256(json.dumps(value, separators=(",", ":"), sort_keys=True).encode()).hexdigest()


def initial(client, owner, name="counter"):
    contract, structure = declaration(0)
    structure["name"] = owner + ".State"
    return apply(client, create(client, owner), "initial", contract, structure,
                 dict(slot(0), name=name),
                 {"op": "put_contract", "id": "plain", "rules": []},
                 {"op": "put_function", "id": "body", "signature": "() -> I32",
                  "canonical_body": "{ return 9i32; }", "provided_contract": local("plain")},
                 {"op": "put_interface", "id": "api", "signature": "() -> I32",
                  "name": owner + ".value", "public_contract": local("plain")},
                 {"op": "bind", "interface": local("api"), "implementation": local("body"),
                  "expected_implementation": None})


def validate(client, work, ids, manifest, other, generated, direct, owner=OWNER, name="counter"):
    response = verify(client, work)
    stats = response["cache_stats"]
    assert stats["direct_z3_checks_started"] == direct, stats
    report = response["report"]["report"]
    row, = report["state_construction_checks"]
    assert row["kind"] == "structure_construction" and row["check_boundary"] == "operation_exit"
    assert row["status"] == "VERIFIED" and row["solver_check"] is generated
    assert "implementation_hash" not in row and "verification_run_reuse" not in row
    assert row["struct_impl_hash"] == ids["state"] and row["contract_hash"] == ids["bound"]
    key = json.dumps([owner, name], separators=(",", ":"))
    content = dict(name=name, struct_impl_hash=ids["state"],
                   canonical_initializer=f"State {{ n: 0, other: {other} }}")
    revision = canonical_row_digest(key, content).hex()
    assert json.loads(ids["slot"]) == [owner, name, revision]
    subject = dict(owner=owner, name=name, content_hash=revision, component_ordinal=2)
    assert row["static_revision"] == subject and row["state"] == dict(n=0, other=other)
    premise = digest(["static-construction/v1", subject, ids["state"], ids["bound"]])
    # Independently spell the entire typed query, including the unconstrained-by-rule
    # second field. A stale proof of the first projection must still miss.
    wire = "(set-logic QF_LIA)\n"
    for i, value in enumerate((0, other)):
        wire += f"(declare-const slot_{premise}_{i} Int)\n(assert (= slot_{premise}_{i} {value}))\n"
    wire += f"(assert (not (= slot_{premise}_0 0)))\n(check-sat)\n(exit)\n"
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
    return dict(subject=subject, structure=ids["state"], contract=ids["bound"], rule=row["rule_hash"],
                query=query, wire_bytes=len(wire), wire_sha256=sha256(wire.encode()).hexdigest(),
                payload_bytes=len(payload), payload_sha256=sha256(payload).hexdigest(),
                tools=evidence["tools"], semantics=semantics), wire, payload


def exercise(binary, root, store):
    source, target = root / "source", root / "target"
    with session(binary, source, store) as client:
        work = initial(client, OWNER)
        ids, manifest = work["identities"], work["manifest"]
        original = validate(client, work, ids, manifest, 0, True, 2)
        assert validate(client, work, ids, manifest, 0, False, 0) == original
        first = publish(client, work)
        previous = client.call("inspect_spg", {"package_name": OWNER, "mode": "raw"})["tables"]
        assert all("certificate" not in r for r in previous["verification_runs"].values())
        other = initial(client, "neighbor")
        neighbor = validate(client, other, other["identities"], manifest, 0, True, 1, "neighbor")
        assert neighbor[0]["query"] != original[0]["query"]
        foreign = neighbor[2]
        positive = author(client, "eligible", "U64")
        ok, proof = check(client, positive, 2)
        assert ok and proof["certificate_evidence"]["source"] == "generated"
        ok, hit = check(client, positive, 0)
        assert ok and hit["checked_certificate"] == proof["checked_certificate"]
        run = hit["verification_run_reuse"]["run_id"]
        eligible = client.call("commit_workspace", scope(positive))
    with session(binary, root / "renamed", store) as client:
        renamed = initial(client, OWNER, "second")
        same = validate(client, renamed, renamed["identities"], manifest, 0, True, 2, OWNER, "second")
        assert same[0]["structure"] == original[0]["structure"]
        assert same[0]["query"] != original[0]["query"]
    with session(binary, source, store) as client:
        work = client.call("open_workspace", {"package_name": OWNER})
        assert validate(client, work, ids, manifest, 0, False, 0) == original
        original_path = source / "proof-cache" / "certificates" / original[0]["query"]
        for wrong_subject in (foreign, same[2]):
            original_path.write_bytes(wrong_subject)
            assert validate(client, work, ids, manifest, 0, True, 1) == original
        work = apply(client, work, "next", slot(1, ids["slot"], ids["state"]))
        changed = dict(ids, slot=work["identities"]["slot"])
        second = validate(client, work, changed, manifest, 1, True, 1)
        assert second[0]["query"] != original[0]["query"]
        later = publish(client, work)
        assert first["version_hash"] != later["version_hash"]
        current = client.call("inspect_spg", {"package_name": OWNER, "mode": "raw"})["tables"]
        assert previous["functions"] == current["functions"]
        assert all("certificate" not in r for r in current["verification_runs"].values())
    with session(binary, target, store) as client:
        imported = client.call("import_package", {"path": later["package_path"]})
        assert imported["version_hash"] == later["version_hash"]
        assert client.call("inspect_spg", {"package_name": OWNER, "mode": "raw"})["tables"] == current
        work = client.call("open_workspace", {"package_name": OWNER})
        assert validate(client, work, changed, manifest, 1, True, 2) == second
        assert validate(client, work, changed, manifest, 1, False, 0) == second
        path = target / "proof-cache" / "certificates" / second[0]["query"]
        for invalid in (original[2], foreign, base64.b64decode(proof["checked_certificate"]["payload"]),
                        second[2][:-40]):
            path.write_bytes(invalid)
            assert validate(client, work, changed, manifest, 1, True, 1) == second
            assert path.read_bytes() == second[2]
        loaded = client.call("import_package", {"path": eligible["package_path"]})
        task = client.call("open_workspace", {"snapshot_id": loaded["snapshot_id"]})
        ok, replay = check(client, task, 1)
        assert ok and replay["checked_certificate"] == proof["checked_certificate"]
        reuse = replay["verification_run_reuse"]
        assert reuse["source"] == "package" and reuse["run_id"] == run and reuse["certificate_rechecked"]
    with session(binary, target, store) as client:
        assert validate(client, work, changed, manifest, 1, False, 0) == second
        ok, replay = check(client, task, 0)
        assert ok and replay["verification_run_reuse"]["run_id"] == run
    return [dict(item[0], version=version["version_hash"], function=ids["body"])
            for item, version in ((original, first), (second, later))]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        a, b = [exercise(args.binary.resolve(), Path(tmp) / store, store) for store in ("file", "sqlite")]
        assert a == b
        print(json.dumps(a, sort_keys=True, indent=2))
