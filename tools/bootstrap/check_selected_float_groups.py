"""Partition actual selected libm solver jobs by complete dependency closures."""
import argparse
import json
import os
from pathlib import Path

from check_selected_float_proofs import DEFERRED, apply, lib, scope, session, verify

WIDTHS = ["8", "16", "32", "64"]
SMALL = ["f16", "e4m3fn", "e5m2"]
GROUPS = {
    "words": [op + "_" + fmt for fmt in ("f16", "f32", "f64")
              for op in ("to_bits", "from_bits", "abs", "copysign")] + [
        "is_finite_f32", "is_finite_f64", "is_nan_f32", "is_nan_f64",
        "from_f32_f16", "to_f32_f16", "sqrt_f16", "sqrt_f32"],
    "integral": [f"to_{sign}{width}_f80" for sign in "iu" for width in WIDTHS] + ["trunc_f80"],
    "checked": [f"try_to_{sign}{width}_f80" for sign in "iu" for width in WIDTHS],
    "single": [op + "_f32" for op in ("trunc", "ceil", "floor", "round_ties_even")],
    **{op: [op + "_" + fmt for fmt in SMALL] for op in ("trunc", "ceil", "floor", "round_ties_even")},
}


def closure(tables, names):
    pins = {tables["interfaces"][b["interfaceHash"]]["name"].removeprefix("libm."): b["implHash"]
            for b in tables["bindings"].values() if not b["arch"] and not b["os"]}
    implementations = {pins[name] for name in names}
    return expand(tables, implementations)


def expand(tables, implementations):
    edges = [r for r in tables["verification_obligations"].values() if r["kind"] == "call_compatibility"]
    while True:
        callees = {r["calleeImplHash"] for r in edges if r["callerImplHash"] in implementations}
        if callees <= implementations:
            break
        implementations |= callees
    return implementations


def helper_pins(t):
    # The two wide roots have four private direct callees each. Keep
    # their own provider bodies, outgoing edges and public checks separate.
    names = ("libm.sqrt_f64", "libm.sqrt_f80")
    wide = {b["implHash"] for b in t["bindings"].values()
            if t["interfaces"][b["interfaceHash"]]["name"] in names}
    calls = [r for r in t["verification_obligations"].values() if r["kind"] == "call_compatibility"]
    helpers = {r["calleeImplHash"] for r in calls if r["callerImplHash"] in wide}
    assert len(helpers) == 8 and not any(r["callerImplHash"] in helpers for r in calls)
    assert helpers == set(t["functions"]) - {b["implHash"] for b in t["bindings"].values()}
    return helpers


def resume_deadlines(binary, root, store):
    # At most one further ordinary request per incomplete timed group.
    # The daemon checks all receipts on the same stored revision.
    for group in GROUPS:
        directory = root / group
        prior = json.loads((directory / "cold.json").read_bytes())
        pending = [r for r in prior["rows"] if r["status"] != "VERIFIED"
                   and r.get("diagnostic") != DEFERRED]
        if not pending:
            continue
        assert all(r["status"] == "UNKNOWN" and any(word in r["diagnostic"]
                   for word in ("time limit", "deadline")) for r in pending)
        if (directory / "resume.json").exists():
            continue
        selected = {r["implementation_hash"] for r in prior["rows"]
                    if r["kind"] == "body_conformance" and r.get("diagnostic") != DEFERRED}
        os.environ["LLMLANG_FLOAT_PROOF_FOCUS"] = ",".join(sorted(selected))
        ws = json.loads((directory / "ws.json").read_bytes())
        with session(binary, root / "state", store) as (c, _):
            original = lib.package_tables(c, "libm")
            assert selected == closure(original, GROUPS[group])
            print("resuming", group, len(pending), flush=True)
            verify(c, ws, directory, "resume", original)


def followup(binary, root, store):
    resume_deadlines(binary, root, store)
    # A separate launch may have a different environment fingerprint.
    # Record the observed reuse or fallback without assuming a cache hit.
    directory = root / "words"
    original_ws = json.loads((directory / "ws.json").read_bytes())
    inventory = json.loads((lib.io.ROOT / "draft/reports/implementation-080-extended-float.json").read_bytes())
    pins = inventory["inventory"]["bindings"]
    t = {"verification_obligations": json.loads((root / "obligations.json").read_bytes())}
    selected = expand(t, {pins[name][0] for name in GROUPS["words"]})
    os.environ["LLMLANG_FLOAT_PROOF_FOCUS"] = ",".join(sorted(selected))
    with session(binary, root / "state", store) as (c, _):
        verify(c, original_ws, directory, "restart", t)
    directory = root / "control"
    directory.mkdir()
    selected = {pins[n][0] for n in ("abs_f32", "to_bits_f32", "from_bits_f32")}
    os.environ["LLMLANG_FLOAT_PROOF_FOCUS"] = ",".join(sorted(selected | {"public:" + pins["sqrt_f32"][0]}))
    with session(binary, directory / "state", store) as (c, _):
        lib.check_publication(c.call("import_package", dict(path=str(lib.CORE / "libm"))))
        original = lib.package_tables(c, "libm")
        assert original["verification_obligations"] == json.loads((root / "obligations.json").read_bytes())
        assert selected == closure(original, ["abs_f32"])
        ws = c.call("open_workspace", dict(package_name="libm"))
        good = verify(c, ws, directory, "before", original)
        assert all(r["status"] == "VERIFIED" for r in good["rows"] if r.get("diagnostic") != DEFERRED)
        api, = [h for h, row in original["interfaces"].items() if row["name"] == "libm.sqrt_f32"]
        provider, public, _ = pins["sqrt_f32"]
        other = pins["abs_f32"][0]
        bind = dict(op="bind", interface=api, implementation=other, expected_implementation=provider)
        stale = apply(c, ws, "stale", [dict(bind, implementation=provider, expected_implementation=other)],
                      succeeds=False)
        assert stale["code"] == "Conflict" and provider in stale["message"] and other in stale["message"]
        for tag, operand in (("wrong_type", "1u32"), ("wrong_arity", "value, value")):
            bad = apply(c, ws, tag, [dict(
                op="put_function", id="bad", signature="(value: F80) -> I16",
                canonical_body=f"{{ libm::to_i16_f80(libm::trunc_f80({operand})) }}",
                provided_contract=pins["to_i16_f80"][1])], succeeds=False)
            assert bad["code"] == "ValidationFailed", bad
        assert c.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})["revision"] == ws["revision"]
        changed = apply(c, ws, "wrong_provider", [bind])
        rejected = verify(c, changed, directory, "wrong", original)
        failed, = [r for r in rejected["rows"] if r["status"] == "REJECTED"]
        assert failed["kind"] == "public_refinement" and failed["interface_hash"] == api
        assert failed["implementation_hash"] == other and failed["contract_hash"] == public
        assert failed["failed"] == "provider-guarantee" and not failed.get("reused")
        assert rejected["cache"]["direct_z3_checks_started"] > 0
        assert c.call("commit_workspace", scope(changed), succeeds=False)["code"] == "VerificationFailed"


# One odd-limb leaf hit the deadline in the grouped SQLite check.
ODD = "1b2303796d893b78a3f0fad401bab562bf7294fbcbe914d56c7ad5602288e7f2"


def helper_checks(binary, root, store, odd=False):
    roster = json.loads((lib.io.ROOT / "draft/reports/implementation-080-extended-float.json").read_bytes())
    helpers = set(roster["inventory"]["helpers"])
    assert ODD in helpers
    os.environ["LLMLANG_FLOAT_PROOF_FOCUS"] = ODD if odd else ",".join(sorted(helpers))
    directory = root / ("odd" if odd else "helpers")
    directory.mkdir()
    with session(binary, directory / "state", store) as (c, _):
        lib.check_publication(c.call("import_package", dict(path=str(lib.CORE / "libm"))))
        original = lib.package_tables(c, "libm")
        assert helpers == helper_pins(original)
        assert original["verification_obligations"] == json.loads((root / "obligations.json").read_bytes())
        ws = c.call("open_workspace", dict(package_name="libm"))
        verify(c, ws, directory, "cold", original)


def exercise(binary, root, store):
    root.mkdir(parents=True)
    with session(binary, root / "state", store) as (c, _):
        lib.check_publication(c.call("import_package", dict(path=str(lib.CORE / "libm"))))
        t = lib.package_tables(c, "libm")
        (root / "obligations.json").write_text(json.dumps(t["verification_obligations"], sort_keys=True))
    for group, names in GROUPS.items():
        directory = root / group
        directory.mkdir()
        selected = closure(t, names)
        os.environ["LLMLANG_FLOAT_PROOF_FOCUS"] = ",".join(sorted(selected))
        print(group, len(selected), flush=True)
        with session(binary, root / "state", store) as (c, _):
            ws = c.call("open_workspace", dict(package_name="libm"))
            (directory / "ws.json").write_text(json.dumps(ws))
            result = verify(c, ws, directory, "cold", t)
            target = [r for r in result["rows"] if r.get("diagnostic") != DEFERRED]
            missing = [r for r in target if r["status"] != "VERIFIED"]
            print("pending", len(missing), str(missing[:1])[:480], flush=True)
            if group == "words" and not missing:
                verify(c, ws, directory, "warm", t)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("root", type=Path)
    parser.add_argument("store", choices=("file", "sqlite"))
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--followup", action="store_true", help="resume deadline rows and run restart and mutation controls")
    mode.add_argument("--helpers", action="store_true", help="independent private root helpers")
    mode.add_argument("--odd", action="store_true", help="single odd-limb leaf control")
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    params = (args.binary.resolve(), args.root.resolve(), args.store)
    if args.odd or args.helpers:
        helper_checks(*params, odd=args.odd)
    elif args.followup:
        followup(*params)
    else:
        exercise(*params)
