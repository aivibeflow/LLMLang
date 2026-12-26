"""Replay pinned synthetic CF-007 transfers through ordinary native LLMLang bodies."""

import argparse
from collections import Counter
import ctypes
from hashlib import file_digest, sha256
from itertools import product
import json
import os
from pathlib import Path
import platform
import runpy
from shutil import which
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
CORPUS = HERE.parent
SERVER = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
TESTS = "draft/build/server/tests"
TOOLS = ("draft/build/server/mcp_client.py", "draft/build/server/run_timing.py",
         f"{TESTS}/mcp_e2e.py", f"{TESTS}/mcp_test_daemon.py", f"{TESTS}/c_import_target.py")
BUILD_INPUTS = ("draft/src/server", "draft/src/library", "draft/build/server/Cargo.toml",
                "draft/build/server/Cargo.lock")
TARGET = {"arch": "x86_64", "os": "linux"}
STAGES = dict(enumerate(("fee", "reserve", "risk", "refund", "settle"), 1))
VARIANTS = {"reference": "transfer", "omit_fee_refund": "omit_fee_refund",
            "skip_risk": "skip_risk", "fee_floor": "fee_floor", "equivalent_fee": "equivalent_fee"}
BASE = 1 << 14
AMOUNTS = (1, 99, 100, 101, 999, 3000, 4999, 5000, 5001)


def sha(path):
    """Hash actual experiment inputs or generated artifacts."""
    with path.open("rb") as source:
        return file_digest(source, "sha256").hexdigest()


def pack(state):
    """Carry four bounded immutable balances in one signed-64-bit ABI value."""
    assert len(state) == 4 and all(0 <= balance < BASE for balance in state)
    return sum(balance * BASE**index for index, balance in enumerate(state))


def unpack(value):
    """Read exactly four balances and reject any unexpected high bits."""
    assert 0 <= value < BASE**4
    return [value // BASE**index % BASE for index in range(4)]


def edit_once(source, old, new):
    """Keep each generated study variant to one declared local source replacement."""
    assert source.count(old) == 1, old
    return source.replace(old, new)


def bodies():
    """Prepare ordinary source functions and the archive's three candidate defects."""
    all_bodies = json.loads((HERE / "bodies.json").read_bytes())
    fee = all_bodies["fee"]
    source = all_bodies["transfer"]
    for name, formula in (("floor_fee", "amount / 100i64"), ("fee_alternative", "(amount - 1i64) / 100i64 + 1i64")):
        all_bodies[name] = fee | {"canonical_body": edit_once(fee["canonical_body"], "(amount + 99i64) / 100i64", formula)}
    denial = "if cf007_native::risk_hook(reserved, amount) == 0i64 { return cf007_native::refund(reserved, total) * 2i64; } "
    for name, old, replacement in (
        ("omit_fee_refund", "refund(reserved, total)", "refund(reserved, amount)"),
        ("skip_risk", denial, ""),
        ("fee_floor", "::fee(amount)", "::floor_fee(amount)"),
        ("equivalent_fee", "::fee(amount)", "::fee_alternative(amount)"),
    ):
        all_bodies[name] = source | {"canonical_body": edit_once(source["canonical_body"], old, replacement)}
    return all_bodies


def build(client, directory):
    """Author and build the ordinary functions with exact imported observer symbols."""
    from c_import_target import binding, make_archive
    from mcp_e2e import apply_request, local, scope

    archive = make_archive(directory, "cf007_observer", (HERE / "observer.c").read_text(), "-O2")
    client.install_archives(archive)
    workspace = client.call("create_package", {"name": "cf007_native", "language_version": "2.5.8.1.1"})
    operations = [{"op": "set_version", "version": "1", "expected_version": None},
                  {"op": "put_contract", "id": "plain", "rules": []}]
    imports = {
        "record_hook": ("(op: I64, before: I64, after: I64, amount: I64, fee: I64, result: I64) -> I64", "cf007_record"),
        "risk_hook": ("(state: I64, amount: I64) -> I64", "cf007_risk"),
        "reset_hook": ("(decision: I64) -> I64", "cf007_reset"),
        "sample_hook": ("(row: I64, field: I64) -> I64", "cf007_sample"),
    }
    for name, (signature, symbol) in imports.items():
        operations.append({"op": "put_function", "id": name, "signature": signature, "provided_contract": local("plain"),
                           "c_import": {"abi": "linux-x86_64-sysv", "linkage": "static_archive",
                                        "symbol": symbol, "library": "cf007_observer"}, **TARGET})
        operations.extend(binding(name, target=True))
    sources = bodies()
    sources["fixture_reset"] = {"signature": imports["reset_hook"][0],
                                "canonical_body": "{ cf007_native::reset_hook(decision) }"}
    sources["fixture_sample"] = {"signature": imports["sample_hook"][0],
                                 "canonical_body": "{ cf007_native::sample_hook(row, field) }"}
    for name, definition in sources.items():
        operations.append({"op": "put_function", "id": name, "provided_contract": local("plain"), **definition, **TARGET})
        operations.extend(binding(name, target=True, exported=name in (*VARIANTS.values(), "fixture_reset", "fixture_sample")))
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "cf007", operations))
    verified = client.call("verify_workspace", scope(edited))["report"]["report"]
    boundaries = [row for row in verified["primitive_boundaries"] if row["primitive"] == "c_import"]
    assert {boundary["status"] for boundary in boundaries} == {"ASSUMED"}
    assumed = sorted({item["primitive_contract"]["declaration"]["symbol"] for item in boundaries})
    assert assumed == sorted(symbol for _, symbol in imports.values())
    published = client.call("commit_workspace", scope(edited))
    built = client.call("build_package", {"snapshot_id": published["snapshot_id"], "target": "linux-x86_64",
                        "artifact_kind": "c_shared"})
    assert built["snapshot_id"] == published["snapshot_id"] and built["target"] == "linux-x86_64"
    assert built["verification_status"] == "unchecked"
    assert sorted({item["symbol"] for item in built["native_imports"].values()}) == assumed
    artifact = Path(built["artifact"])
    return artifact, {
        "source_impls": {name: edited["identities"][name] for name in sources},
        "source_body_sha256": {name: sha256(spec["canonical_body"].encode()).hexdigest()
                               for name, spec in sources.items()},
        "public_contract": edited["identities"]["plain"], "assumed_symbols": assumed,
        "verification_status": verified["status"], "build_verification_status": built["verification_status"],
        "snapshot_id": published["snapshot_id"], "build_snapshot_id": built["snapshot_id"],
        "provider_archive_sha256": sha(archive), "native_elf_sha256": sha(artifact), "native_elf_bytes": artifact.stat().st_size,
    }


def bind_exports(artifact):
    """Load the matched artifact and use only its declared integer C ABI."""
    lib = ctypes.CDLL(str(artifact))
    exports = {}
    names = {name: 2 for name in (*VARIANTS.values(), "fixture_sample")} | {"fixture_reset": 1}
    for name, count in names.items():
        function = getattr(lib, f"llmlang_c_{name}")
        function.argtypes = [ctypes.c_int64] * count
        function.restype = ctypes.c_int64
        exports[name] = function
    return exports


def execute(exports, variant, state, amount, approved):
    """Read actual returned balances and the trace through the separate foreign ledger."""
    assert exports["fixture_reset"](approved) == 0
    value = exports[VARIANTS[variant]](pack(state), amount)
    sample = exports["fixture_sample"]
    assert sample(-1, 1) == 0
    trace = []
    for row in range(sample(-1, 0)):
        stage, before, after, parameter, fee, flag = (sample(row, column) for column in range(6))
        trace.append([STAGES[stage], unpack(before), unpack(after), parameter, fee, flag])
    return {"success": bool(value & 1), "final": unpack(value // 2), "trace": trace}


def expected(model, state, amount, approved, variant):
    """Derive exact call-boundary values and cross-check them against the archived model."""
    bank_variant = "reference" if variant == "equivalent_fee" else variant
    success, final, calls = model(state, amount, approved, bank_variant)
    fee = min(50, amount // 100 if variant == "fee_floor" else -(-amount // 100))
    a, b, reserve, c = state
    total = amount + fee
    funded = a >= total
    before = list(state)
    reserved = [a - total, b, reserve + total, c] if funded else before
    events = [["fee", [0] * 4, [0] * 4, amount, fee, 1],
              ["reserve", before, reserved, total, 0, int(funded)]]
    if "risk" in calls:
        events.append(["risk", reserved, reserved, amount, 0, int(approved)])
    if "refund" in calls:
        events.append(["refund", reserved, list(final), amount if variant == "omit_fee_refund" else total, 0, 1])
    if "settle" in calls:
        events.append(["settle", reserved, list(final), amount, fee, 1])
    assert tuple(row[0] for row in events) == calls
    return {"success": success, "final": list(final), "trace": events}


def cases():
    """Generate the previous ordered 432-row domain and the original witness pair."""
    for amount, reserve, receiver, bank, funded, approved in product(
        AMOUNTS, (0, 7), (0, 2), (0, 5), (-1, 0, 1), (False, True)
    ):
        fee = min(50, -(-amount // 100))
        yield "archive", (amount + fee + funded, receiver, reserve, bank), amount, approved
    for approved in (False, True):
        yield "canonical", (10000, 2000, 7, 0), 3000, approved


def historical_projection(observation):
    """Retain the verdict, four final balances and call names used by the archived comparison."""
    return observation["success"], observation["final"], [event[0] for event in observation["trace"]]


def run(exports, model, oracle, archived, output):
    """Compare all native variants, intermediate observations and historical mismatch counts."""
    counts = {name: Counter(cases=0, wrong_exact_behavior=0, wrong_conservation=0, wrong_reserve_restoration=0)
              for name in VARIANTS}
    detailed = {name: Counter(mismatches=0, beyond_historical_projection=0) for name in VARIANTS}
    witnesses = {}
    for family, state, amount, approved in cases():
        reference = expected(model, state, amount, approved, "reference")
        assert (reference["success"], tuple(reference["final"]), tuple(row[0] for row in reference["trace"])) == (
            oracle(state, amount, approved))
        for variant in VARIANTS:
            actual = execute(exports, variant, state, amount, approved)
            anticipated = expected(model, state, amount, approved, variant)
            row = {"family": family, "variant": variant, "initial": state, "amount": amount, "risk": approved,
                   "actual": actual, "reference": reference, "expected_variant": anticipated}
            assert actual == anticipated, row
            assert all(all(0 <= value < BASE for value in balances) and sum(balances) == sum(state)
                       for _stage, before, after, _amount, _fee, _flag in actual["trace"][1:]
                       for balances in (before, after)), row
            if family == "archive":
                flags = counts[variant]
                historical_mismatch = historical_projection(actual) != historical_projection(reference)
                detailed_mismatch = actual != reference
                flags["cases"] += 1
                flags["wrong_exact_behavior"] += historical_mismatch
                flags["wrong_conservation"] += sum(actual["final"]) != sum(state)
                flags["wrong_reserve_restoration"] += actual["final"][2] != state[2]
                detailed[variant]["mismatches"] += detailed_mismatch
                detailed[variant]["beyond_historical_projection"] += detailed_mismatch and not historical_mismatch
                if variant == "skip_risk" and approved and actual["final"] == reference["final"] and detailed_mismatch:
                    witnesses.setdefault("approved_risk_skipped", row)
                if variant == "fee_floor" and detailed_mismatch and not historical_mismatch:
                    witnesses.setdefault("changed_fee_with_exact_rollback", row)
            elif not approved:
                witnesses[f"denial_{variant}"] = row
            print(json.dumps(row, sort_keys=True, separators=(",", ":")), file=output)
    assert {name: counts[name] for name in archived["counts"]} == archived["counts"]
    assert counts["equivalent_fee"] == counts["reference"]
    assert detailed["equivalent_fee"] == detailed["reference"] == {"mismatches": 0, "beyond_historical_projection": 0}
    assert witnesses["denial_omit_fee_refund"]["actual"]["final"] == [9970, 2000, 37, 0]
    assert witnesses["denial_reference"]["actual"]["final"] == [10000, 2000, 7, 0]
    return {"counts": counts, "detailed_trace": detailed, "witnesses": witnesses}


def main():
    """Pin historical evidence and execute without replacing the original verification path."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server", "scratch"):
        parser.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    parser.add_argument("--raw", type=Path, required=True)
    args = parser.parse_args()
    protocol = json.loads((HERE / "protocol.json").read_bytes())
    assert sha(args.server) == SERVER
    for pair in [(protocol["server_source"], protocol["baseline"], *BUILD_INPUTS),
                 (protocol["baseline"], "--", *TOOLS)]:
        assert not subprocess.check_output(["git", "-C", args.checkout, "diff", "--name-only", *pair])
    old = CORPUS / "COMPOSITION-QUALIFICATION-01"
    historical = json.loads((old / "evidence.json").read_bytes())
    inputs = (old / "evidence.json", old / "run.py", old / "Composition.lean",
              CORPUS / "cases" / "CF-007-compositional-bank-transfer.md")
    for path in inputs:
        assert path.read_bytes() == subprocess.check_output(
            ["git", "-C", ROOT, "show", f"{protocol['baseline']}:{path.relative_to(ROOT)}"])
    for path in inputs[1:]:
        assert sha(path) == historical["inputs_sha256"][path.name]
    archived_model = runpy.run_path(str(old / "run.py"))
    bank = historical["bank"]
    assert json.loads(json.dumps(archived_model["bank_cases"]())) == bank
    sys.path.insert(0, str(args.checkout / TESTS))
    from mcp_e2e import server, shutdown_suite_daemons
    with TemporaryDirectory(prefix="cf007-study-", dir=args.scratch) as directory:
        root = Path(directory)
        os.environ["TMPDIR"] = directory
        try:
            with server(args.server, root / "catalog") as client:
                artifact, built = build(client, root)
                exports = bind_exports(artifact)
                with args.raw.open("w") as capture:
                    result = run(exports, archived_model["bank_model"], archived_model["bank_oracle"], bank, capture)
        finally:
            shutdown_suite_daemons()
    print(json.dumps({"study": protocol["id"], "baseline": protocol["baseline"], "server_sha256": SERVER,
                      "python": platform.python_version(), "tools": {name: sha(args.checkout / name) for name in TOOLS},
                      "native_tools": {name: sha(Path(which(name))) for name in ("cc", "ar", "rustc")},
                      "verification_tools": {name: sha(Path(os.environ[name])) for name in ("BOOGIE", "Z3")},
                      "inputs": {str(path.relative_to(ROOT)): sha(path) for path in (*inputs, HERE / "protocol.json",
                                 HERE / "observer.c", HERE / "bodies.json", Path(__file__))},
                      "raw_sha256": sha(args.raw), "build": built, **result}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
