"""Reconcile stable proof subjects, exact transport and independent finite observations."""
import argparse
import json
from pathlib import Path

from check import FIXTURE, HERE, digest, formula

LABELS = ("A", "B", "wrong")


def role(result, kind):
    rows = [row for row in result["rows"] if row["kind"] == kind]
    row, = rows
    return row


def audit(data):
    assert data["fixture_sha256"] == digest(HERE / "bodies.json")
    assert FIXTURE["canonicalBody"] == (
        "{ record::record_claim_scope::Pair { value: sample, tag: 1u8 } }"
    )
    edit, edited_wire, fresh, wire = (data[key] for key in ("edit_track", "edited_wire", "fresh", "wire"))
    ids = [edit[label]["ids"] for label in LABELS]
    assert len({row["record"] for row in ids}) == 1
    for name in ("api", "contract", "impl"):
        assert len({row[name] for row in ids}) == 3
    shapes = {}
    for label in LABELS:
        edited = edit[label]
        positive = label != "wrong"
        assert edited["ids"] == fresh[label]["ids"] == wire[label]["ids"] == edited_wire[label]["ids"]
        assert edited["first"] == fresh[label]["first"]
        assert edited["first"]["z3_calls"] == 2 and edited["first"]["reused"] == 0
        assert edited["repeat"]["rows"] == edited["first"]["rows"] == wire[label]["rows"]
        assert edited["repeat"]["z3_calls"] == (0 if positive else 2)
        assert edited["repeat"]["reused"] == (2 if positive else 0)
        expected = "VERIFIED" if positive else "REJECTED"
        assert edited["first"]["status"] == edited["repeat"]["status"] == expected
        for kind in ("body_conformance", "public_refinement"):
            check = role(edited["first"], kind)
            assert check["status"] == expected
            assert check["implementation_hash"] == edited["ids"]["impl"]
            assert check["contract_hash"] == edited["ids"]["contract"]
            assert check["struct_impl_hash"] == edited["ids"]["record"]
            if not positive:
                assert 0 <= check["arguments"]["sample"] <= 255
                assert check["result"] == {"value": check["arguments"]["sample"], "tag": 1}
                assert check["expected"] == {"value": check["arguments"]["sample"], "tag": 2}
            if kind == "public_refinement":
                assert check["interface_hash"] == edited["ids"]["api"]
        scoped_requests = [formula(req) for req in edited_wire[label]["first"]["requests"]]
        assert scoped_requests == [formula(req) for req in wire[label]["requests"]], scoped_requests
        assert len(scoped_requests) == 2 and scoped_requests[0] == scoped_requests[1]
        shapes[label] = scoped_requests[0]
        assert f"(define-fun record_expected_1 () Int {1 if positive else 2})" in shapes[label]
        for phase in ("first", "repeat"):
            assert edited_wire[label][phase]["rows"] == edited[phase]["rows"]
            assert len(edited_wire[label][phase]["requests"]) == edited[phase]["z3_calls"]
        grounding, = data["grounding"][label]
        assert grounding == {"sat": 0 if positive else 256, "unsat": 256 if positive else 0,
                             "input_range": [0, 255], "tag_actual": 1, "tag_claimed": 1 if positive else 2}
        receipt, comparison = edited["commit"], fresh[label]["commit"]
        if positive:
            assert all(item["status"] == expected and item["toolchainDigest"] and not item["hasCertificate"]
                       for item in receipt["verifier"].values())
            assert receipt["published"] and comparison["published"]
            assert receipt["obligations"] == comparison["obligations"]
            assert receipt["verifier"] == comparison["verifier"]
            assert {item["kind"] for item in receipt["obligations"].values()} == {
                "body_conformance", "public_refinement"}
            for identity, row in receipt["obligations"].items():
                assert row["obligationHash"] == identity and row["callerImplHash"] == edited["ids"]["impl"]
                if row["kind"] == "public_refinement":
                    assert row["publicContractHash"] == edited["ids"]["contract"]
        else:
            assert receipt == comparison == {"refused": "VerificationFailed", "rows": edited["first"]["rows"]}
    assert shapes["A"] == shapes["B"] != shapes["wrong"]
    assert set(edit["A"]["commit"]["obligations"]).isdisjoint(edit["B"]["commit"]["obligations"])
    assert edit["A"]["commit"]["verifier"] == edit["B"]["commit"]["verifier"]
    assert edit["version_only"] == edit["A"]["repeat"]
    assert fresh["version_only"]["ids"] == edit["A"]["ids"]
    assert fresh["version_only"]["first"] == edit["A"]["first"]
    return {"exact_subjects": len(ids), "query_shapes": len(set(shapes.values())), "grounded": 768}


def stable(value, instrumented=False):
    if isinstance(value, dict):
        excluded = {"snapshot_id", "toolchainDigest"} if instrumented else {"snapshot_id"}
        return {name: stable(child, instrumented or name == "edited_wire")
                for name, child in value.items() if name not in excluded}
    if isinstance(value, list):
        return [stable(child, instrumented) for child in value]
    if isinstance(value, str) and value.startswith("(reset)\n"):
        return formula(value)
    return value


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("receipts", type=Path, nargs="+")
    args = parser.parse_args()
    data = [json.loads(file.read_text()) for file in args.receipts]
    for path, run in zip(args.receipts, data):
        print(path.name, audit(run))
    assert all(stable(run) == stable(data[0]) for run in data)


if __name__ == "__main__":
    main()
