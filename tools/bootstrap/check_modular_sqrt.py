"""Check the exact local sqrt_f64 forwarding proof through ordinary MCP."""
import argparse
from collections import Counter
from hashlib import sha256
import json
import os
from pathlib import Path
from time import monotonic_ns

from check_portable_float_calls import PINS, apply, lib, scope, session, stage
from profile_portable_f64 import sqrt_evidence, sqrt_masks

PROVIDER, PUBLIC = PINS["sqrt_f64"]
CALLER = "50ad1952bb775db2ec88bea71dcf5b992e9c9da8d2f884e8ac459d8598bf76a8"
STRONG = "bb0af53b5351270ec65d0c4da05547ae02d64e492693d02476471920db9802f4"


def check_rows(rows):
    assert len(rows) == 16 and all(r["status"] == "VERIFIED" for r in rows)
    sqrt_evidence(rows, {"sqrt_f64": CALLER})
    edge, = [r for r in rows if r["kind"] == "call_refinement" and r.get("caller_impl_hash") == CALLER]
    assert (edge["implementation_hash"], edge["contract_hash"], edge["provided_contract_hash"]) == (
        PROVIDER, PUBLIC, STRONG)
    for impl, required in [(PROVIDER, PUBLIC), (CALLER, STRONG)]:
        assert any(r["kind"] == "public_refinement" and r["implementation_hash"] == impl
                   and r["contract_hash"] == required and r["provided_contract_hash"] == STRONG for r in rows)


def request(c, root, label, ws, method="verify_workspace", succeeds=True):
    journal = root / "journal"
    journal.write_text("")
    start = monotonic_ns()
    reply = c.call(method, scope(ws), succeeds=succeeds)
    wall = (monotonic_ns() - start) / 1e9
    events = [json.loads(line) for line in journal.read_text().splitlines()]
    counts = Counter(e["step"] for e in events)
    (root / (label + ".journal")).write_bytes(journal.read_bytes())
    if "cache_stats" in reply:
        assert reply["cache_stats"]["direct_z3_checks_started"] == counts["Z3"]
    report = reply.get("report", {}).get("report", {})
    rows = report.get("floating_checks", [])
    result = dict(wall=round(wall, 3), status=report.get("status", reply.get("code", "committed")),
                  version=reply.get("version_hash"), counts=Counter(r["status"] for r in rows),
                  z3=counts["Z3"], lemmas=counts["input sqrt lemma UNSAT"],
                  implications=counts["public sqrt implication UNSAT"])
    print(label, result, flush=True)
    result.update(checks=rows, cache=reply.get("cache_stats"))
    (root / (label + ".json")).write_text(json.dumps(result, sort_keys=True, indent=2))
    return result


def controls(c, ws, root):
    tables = lib.package_tables(c, "libm")
    api, = [key for key, row in tables["interfaces"].items() if row["name"] == "libm.sqrt_f64"]
    fn = dict(op="put_function", id="change", signature="(value: F64) -> F64",
              canonical_body="{ value }", provided_contract=PUBLIC)
    bind = dict(op="bind", interface=api, implementation={"local": "change"},
                expected_implementation=PROVIDER)
    invalid = {
        "changed_provider": [fn, bind],
        "target_override": [dict(bind, implementation=PROVIDER, expected_implementation=None,
                                 arch="x86_64", os="linux")],
        "public_as_provided": [dict(fn, canonical_body=f'{{ call("{PROVIDER}", "{PUBLIC}", value) }}')],
        "missing_operand": [dict(fn, canonical_body="{ libm::sqrt_f64() }")],
    }
    for name, ops in invalid.items():
        error = apply(c, ws, name, ops, succeeds=False)
        print(name, error["code"], error["message"][:110], flush=True)
        assert error["code"] == "ValidationFailed"
        if name in ("changed_provider", "target_override"):
            assert "wrong portable float binding" in error["message"]
        if name == "public_as_provided":
            assert "unresolved exact float call" in error["message"]
        assert c.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})["revision"] == ws["revision"]

    forward = "{ libm::sqrt_f64(value) }"
    same = apply(c, ws, "public_only", [dict(fn, id="plain", canonical_body=forward)])
    plain = request(c, root, "public", same)
    assert plain["status"] == "VERIFIED"
    simple = same["identities"]["plain"]
    assert simple != CALLER
    body, = [r for r in plain["checks"] if r["kind"] == "body_conformance"
             and r["implementation_hash"] == simple]
    assert body["provided_contract_hash"] == PUBLIC and body["bound_premises"] == [[PROVIDER, STRONG, PUBLIC]]
    # At x=4 the correct answer is +2, while sqrt(-4) is the required negative quiet NaN.
    ops = []
    for tag, actual, claim in (("falseclaim", forward, "0x4010000000000000"),
                               ("operand", "{ libm::sqrt_f64(-value) }", "0x4000000000000000")):
        rules = []
        for i in range(2, 65):
            # sqrt(4**i) = 2**i. The negated operand instead has the public NaN encoding.
            raw = (1023 + 2 * i) << 52
            expected = (1023 + i) << 52 if actual == forward else 0xfff8000000000000
            rules.append(dict(kind="ensures", predicate=(
                f"not (bits(value) == {raw:#x}) or (bits(result) == {expected:#x})"
            )))
        rules.append(dict(kind="ensures", predicate=(
            "not (bits(value) == 0x4010000000000000) or "
            f"((canonical_bits(sqrt(value)) == 0x4000000000000000) and (bits(result) == {claim}))"
        )))
        ops.extend([dict(op="put_contract", id=tag + "rules", rules=rules),
                    dict(fn, id=tag, canonical_body=actual, provided_contract={"local": tag + "rules"})])
    bad = apply(c, same, "counterexamples", ops)
    rejected = request(c, root, "negative", bad)
    assert rejected["status"] == "REJECTED"
    for tag, result in (("falseclaim", 0x4000000000000000), ("operand", 0xfff8000000000000)):
        row, = [r for r in rejected["checks"] if r["kind"] == "body_conformance"
                and r["implementation_hash"] == bad["identities"][tag]]
        assert row["status"] == "REJECTED" and row["failed"] == "body-postcondition", row
        model = row["counterexample"]
        assert int(model["value"]["bits"], 16) == 0x4010000000000000
        assert int(model["result"]["bits"], 16) == result, model
    assert c.call("commit_workspace", scope(bad), succeeds=False)["code"] == "VerificationFailed"


def audit_publication(c, root):
    ws = c.call("open_workspace", dict(package_name="libm"))
    tables = lib.package_tables(c, "libm")
    api, = [key for key, row in tables["interfaces"].items() if row["name"] == "libm.sqrt_f64"]
    stale = apply(c, ws, "stalepin", [
        dict(op="bind", interface=api, implementation=PROVIDER, expected_implementation=CALLER),
    ], succeeds=False)
    assert stale["code"] == "Conflict" and PROVIDER in stale["message"] and CALLER in stale["message"]
    assert c.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})["revision"] == ws["revision"]
    rows = [r for r in tables["verification_obligations"].values()
            if r.get("callerImplHash") in (PROVIDER, CALLER)]
    assert len({r["obligationHash"] for r in rows}) == len(rows) == 9
    assert Counter(r["kind"] for r in rows) == {
        "body_conformance": 2, "call_compatibility": 5, "public_refinement": 2,
    }
    for impl in (PROVIDER, CALLER):
        assert {r["kind"] for r in rows if r["callerImplHash"] == impl} == {
            "body_conformance", "call_compatibility", "public_refinement",
        }
    # Inspect history for provenance only after the independent checks.
    (root / "obligations.json").write_text(json.dumps(rows, sort_keys=True))
    (root / "history.json").write_text(json.dumps(tables["verification_runs"], sort_keys=True))


def exercise(binary, root, store):
    root.mkdir(parents=True)
    journal = root / "journal"
    journal.touch()
    os.environ["LLMLANG_TIMING_JOURNAL"] = str(journal)
    print(store, sha256(binary.read_bytes()).hexdigest(), flush=True)
    sqrt_masks()
    with session(binary, root / "state", store) as (c, _):
        ws, ops, pins = stage(c, ["sqrt_f64"])
        assert len(pins) == 5 and PROVIDER in pins.values()
        edited = apply(c, ws, "named", ops)
        assert edited["identities"]["observe_sqrt_f64"] == CALLER
        (root / "workspace.json").write_text(json.dumps(edited))
        cold = request(c, root, "cold", edited)
        assert cold["status"] in ("VERIFIED", "UNKNOWN")
        warm = request(c, root, "warm", edited)
        check_rows(warm["checks"])
        if cold["status"] == "VERIFIED":
            check_rows(cold["checks"])
        commit = request(c, root, "commit", edited, "commit_workspace")
        assert commit["version"]
        tables = lib.package_tables(c, "libm")
        edge, = [r for r in tables["verification_obligations"].values()
                 if r["kind"] == "call_compatibility" and r["callerImplHash"] == CALLER]
        assert (edge["calleeImplHash"], edge["callerRequiredContractHash"]) == (PROVIDER, PUBLIC)
        (root / "edge.json").write_text(json.dumps(edge, sort_keys=True))
    with session(binary, root / "state", store) as (c, _):
        reopened = c.call("open_workspace", dict(package_name="libm"))
        check_rows(request(c, root, "restart", reopened)["checks"])
        controls(c, reopened, root)
        audit_publication(c, root)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("root", type=Path)
    parser.add_argument("store", choices=("file", "sqlite"))
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    exercise(args.binary.resolve(), args.root.resolve(), args.store)
