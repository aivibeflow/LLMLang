"""Reconcile source, verification and native artifact evidence without conflating their scopes."""

import argparse
from collections import Counter
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import runpy
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
RT33 = HERE.parent
ROOT = HERE.parents[3]
PIN = "a2f2a6d567ba18ade2c03d9d549c0f711c1d04f9"
STATE = "formal-verification/RT-33"
INPUTS = {
    "paired": f"{STATE}/NATIVE-VCG-PAIRED-01/evidence.json",
    "why3": f"{STATE}/VCG-WHY3-DIFFERENTIAL-01/evidence.json",
    "wide_i64": f"{STATE}/SCALAR-WIDE-CORRESPONDENCE-01/evidence.json",
    "requirement_roles": f"{STATE}/VCG-MANDATORY-SCALAR-CALL-01/evidence.json",
    "f64": f"{STATE}/F64-BACKEND-CORRESPONDENCE-01/evidence.json",
    "f64_abi": f"{STATE}/F64-NATIVE-BRIDGE-01/evidence.json",
    "fp8": f"{STATE}/FP8-CLASSIFICATION-CORRESPONDENCE-01/evidence.json",
    "state": f"{STATE}/VCG-STATE-CERTIFICATE-DEADLINE-01/evidence.json",
    "layout": f"{STATE}/EXACT-LAYOUT-DUAL-ABI-01/evidence.json",
    "rust_archives": f"{STATE}/EXACT-LAYOUT-DUAL-ABI-01/observed-rust-archives.json",
    "rust_paths": f"{STATE}/EXACT-RUST-METADATA-PATH-01/evidence.json",
    "call_premise": f"{STATE}/I64-CALL-PREMISE-REUSE-01/evidence.json",
    "float_deadline": "formal-verification/RT-36/TOOLCHAIN-DEADLINE-PUBLICATION-01/evidence.json",
    "renderer": "formal-verification/RT-32/PROOF-FIELD-REPLAY-01/evidence.json",
    "loaded_t41": "language-design/RT-01/T41-LOADED-ARITHMETIC-01/composition.json",
}
# The path-sensitivity receipt was produced after the archived plan and earlier evidence pin.
PATH_RECEIPT_SHA = "54a329f67b14c787525c2b0511c29b6d663c2fc6cdb0a808e12833581990db0c"
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from mcp_e2e import stop_suite_daemon


def read_pinned(path):
    """Check the working copy against one immutable Git snapshot."""
    stable = subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    assert stable == path.read_bytes(), path
    return stable


def archives():
    """Identify all evidence inputs and the exact unchecked gate they address."""
    planned = subprocess.check_output(["git", "show", f"{PIN}:PLAN.md"], cwd=ROOT)
    gate, = [line for line in planned.decode().splitlines() if line.startswith(
        "- [ ] Keep `UNKNOWN`, `UNSUPPORTED`, tool errors, conditional evidence and source-confirmed counterexamples")]
    evidence, pins = {}, {}
    for key, relative in INPUTS.items():
        path = ROOT / "research" / relative
        if key == "rust_paths":
            raw = path.read_bytes()
            assert sha256(raw).hexdigest() == PATH_RECEIPT_SHA
        else:
            raw = subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
        pins[key] = {"path": str(path.relative_to(ROOT)), "sha256": sha256(raw).hexdigest()}
        evidence[key] = json.loads(raw)
    return evidence, pins, {"text": gate.split(" The [Toolchain verdict replay]", 1)[0],
                            "plan_sha256": sha256(planned).hexdigest()}


def scalar_matrix(receipts):
    """Bind the compared scalar query routes to their observed exact roles and inputs."""
    paired = receipts["paired"]["subjects"]
    why = receipts["why3"]["cases"]
    assert set(paired) == set(why)
    aligned = {}
    for name, record in paired.items():
        candidate, legacy, comparison = record["candidate"], record["legacy"], why[name]
        if name == "division_reference":
            assert candidate["status"] == "UNSUPPORTED" and legacy["published"] is True
            assert comparison["candidate"] == "UNSUPPORTED"
            continue
        direct = candidate["direct_checks"]["conformance"]
        assert comparison["legacy_bindings"] == legacy["identities"]
        assert comparison["subject_envelope_sha256"] == candidate["envelope_sha256"]
        assert comparison["direct_wire_sha256"] == direct["wire_sha256"]
        assert comparison["exact_boogie_sha256"] == legacy["boogie_sha256"]
        aligned[name] = {"implementation": legacy["identities"]["f"], "contract": legacy["identities"]["goal"],
                         "direct_search": {tool: row["search"] for tool, row in direct["searches"].items()},
                         "why3": comparison["routes"]["why3"]["diagnostic"],
                         "published": legacy["published"]}
    wide = receipts["wide_i64"]
    native_count = sum(len(cases) for row in wide["widened_native"].values() for cases in row["native"].values())
    assert native_count == 986 and len(aligned) == 6
    mandatory = receipts["requirement_roles"]["cases"]
    assert len(mandatory) == 7 and sum(row["package_published"] for row in mandatory.values()) == 2
    return {"paired_same_identity": aligned,
            "division": {"managed_published": True, "detached": "UNSUPPORTED"},
            "full_range_numeric_body_cases": len(wide["cases"]), "native_scalar_calls": native_count,
            "mandatory_detached_role_cases": len(mandatory),
            "mandatory_managed_publications": sum(row["package_published"] for row in mandatory.values())}


def float_matrix(receipts):
    """Measure actual proof wire, ABI admission and sampled native results separately."""
    original = receipts["f64"]["cases"]
    bridges = receipts["f64_abi"]["cases"]
    probes = sum(row.get("concrete_checks", 0) for case in original.values() for row in case["queries"].values()
                 if isinstance(row, dict))
    assert probes == 410
    for name in ("archived_finite_exact", "archived_finite_guarantee", "archived_exact_bits"):
        case = bridges[name]
        impl = case["provider"]["provider"]
        assert impl in {row["checks"]["body_conformance"]["implementation_hash"] for row in original.values()}
    native = sum(row["cases"] for case in bridges.values() for row in case.get("native", {}).values())
    assert native == 49198
    fp8 = receipts["fp8"]["fixtures"]
    grounded = sum(row["wire"]["body_ground_checks_per_solver"] for row in fp8.values())
    native_calls = sum(artifact["calls"] for case in fp8.values()
                       for artifact in case["publication"].get("optimized", {}).values())
    assert grounded == native_calls == 1024
    assert all(row["wire"]["cvc5_default_refusal"] for key, row in fp8.items() if key.startswith("fp8_e5m2_"))
    return {"f64_direct_wire_point_probes": probes, "f64_uint64_bridge_calls": native,
            "f64_direct_export_refusals": sum("c_abi_result" in row["publication"] for row in original.values()),
            "fp8_query_checks_each_solver": grounded, "fp8_native_calls": native_calls,
            "fp8_cvc5_default_rejections": sum(row["wire"]["cvc5_default_refusal"] is not None for row in fp8.values()),
            "fp8_body_dispositions": dict(Counter(row["checks"]["body_conformance"]["status"] for row in fp8.values()))}


def context_matrix(receipts):
    """Preserve separate causes for invalidation, tool failure and publication refusal."""
    premise = receipts["call_premise"]["phases"]
    assert premise["cold"]["boogie_sha256"] == premise["unused_premise"]["boogie_sha256"] == (
        premise["restored_premise"]["boogie_sha256"])
    changed = premise["changed_premise"]
    assert changed["boogie_sha256"] != premise["cold"]["boogie_sha256"] and changed["status"] == "UNKNOWN"
    cold_state = receipts["state"]["cold_first_commit"]
    assert cold_state["checked_with_held_fallback"]["package_published"]
    advance = cold_state["checked_changed_binding_version"]
    assert advance["state_construction_outcome"] == "UNKNOWN" and not advance["package_published"]
    float_failure = receipts["float_deadline"]["scenarios"]
    assert set(float_failure) == {"stable", "replaced", "unconfirmable"}
    return {"legacy_consumed_premise": {key: {"status": row["status"], "solver_runs": row["solver_runs"]}
                                       for key, row in premise.items()},
            "state_cold_publication": {key: {"construction": row["state_construction_outcome"],
                                             "published": row["package_published"]}
                                      for key, row in cold_state.items()},
            "float_deadline_identity_branches": sorted(float_failure),
            "candidate_renderer_field_mutations": len(receipts["renderer"]["mutations"])}


def artifact_matrix(receipts):
    """Keep record execution, Rust metadata and loaded arithmetic interpretations separate."""
    layout = receipts["layout"]["profiles"]
    assert len(layout) == 2
    assert all(profile["verification"]["status"] == "NO_OBLIGATIONS" for profile in layout.values())
    artifacts = [route for profile in layout.values() for route in profile["targets"]["observations"].values()]
    assert len(artifacts) == 8 and all(item["verification_status"] == "unchecked" for item in artifacts)
    total = sum(len(item["observations"]) for item in artifacts)
    assert total == 96
    path = receipts["rust_paths"]["experiment"]
    earlier = layout["wire_port"]["targets"]["observations"]["native_O3"]["archive_code_members"]
    assert list(earlier.values()) == [path["stable_production_code_sha256"]]
    assert not path["controlled_equalities"]["cwd_only"]["whole_archive"]
    assert path["controlled_equalities"]["remapped_source_and_cwd"]["whole_archive"]
    return {"exact_layout_native_vectors": total, "structure_only_preview_disposition": "NO_OBLIGATIONS",
            "native_build_disposition": "unchecked",
            "rust_path_matched_code_identity": path["stable_production_code_sha256"],
            "rust_path_controlled_equalities": path["controlled_equalities"],
            "t41_loaded_composition_kernel_checks": len(receipts["loaded_t41"]["checks"])}


def checked_tools(args, receipts, vir):
    """Recheck the exact four executable identities retained by the paired comparison."""
    tools = {name: vir["sha"](getattr(args, name).read_bytes()) for name in ("server", "boogie", "z3", "cvc5")}
    assert tools == receipts["paired"]["tools_sha256"], tools
    return tools


def fresh_healthy(args, know, fixture, vir, paired, scratch):
    """Replay the exact managed source subjects through ordinary preview and commit."""
    shim = RT33 / "SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"
    read_pinned(shim)
    env = {"BOOGIE": str(shim), "LLMLANG_REAL_BOOGIE": str(args.boogie), "Z3": str(args.z3),
           "LLMLANG_BPL_CAPTURE": str(scratch)}
    args.generated = scratch / "generated-bpl"
    args.generated.mkdir()
    evidence = {}
    with patch.dict(os.environ, env), fixture["server"](args.server, scratch / "managed") as client:
        for name, old in know.items():
            expected = old["legacy"]
            actual = paired["capture"](client, fixture, vir, args, scratch, name, expected["exact_source"],
                                       expected["provided_domain"], expected["result_postcondition"], expected["status"])
            assert actual == expected, (name, actual, expected)
            evidence[name] = {"body": actual["conformance"], "public_refinement": actual["public_refinement"],
                              "managed_status": actual["status"], "package_published": actual["published"],
                              "actual_boogie_sha256": actual["boogie_sha256"]}
    stop_suite_daemon(scratch / "managed")
    return evidence


def fresh_without_managed(args, know, fixture, scratch):
    """Test unsupported request selection separately from the installed backend tool error."""
    env = {"BOOGIE": str(scratch / "missing-boogie"), "Z3": str(args.z3)}
    assert shutil.which("boogie") is None
    evidence = {}
    state = scratch / "no-managed"
    with patch.dict(os.environ, env), fixture["server"](args.server, state) as client:
        for name, entry in know.items():
            expected = entry["legacy"]
            label = f"native_vcg_pair_{name}"
            work, content = fixture["apply"](client, label, expected["exact_source"], expected["provided_domain"],
                                            expected["result_postcondition"])
            assert work["identities"] == expected["identities"] and content == expected["row_content_hash"]
            request = fixture["scope"](work)
            inspection = {"workspace_id": work["workspace_id"]}
            before = client.call("inspect_workspace", inspection)
            selectors = {action: client.call(action, request | {"backend": "native-direct"}, succeeds=False)
                         for action in ("verify_workspace", "commit_workspace")}
            assert all(row["code"] == "InvalidArguments" and "unknown field `backend`" in row["message"]
                       for row in selectors.values()), selectors
            assert before == client.call("inspect_workspace", inspection)
            verified = client.call("verify_workspace", request)
            body = verified["report"]["report"]
            assert body["status"] == body["scalar_status"] == "ERROR", verified
            assert not verified["failures"] and "Boogie was not found" in body["diagnostic"], verified
            assert verified["cache_stats"]["direct_z3_checks_started"] == 0, verified
            refused = client.call("commit_workspace", request, succeeds=False)
            assert refused["code"] == "VerificationFailed" and "snapshot_id" not in refused, refused
            assert not (state / "packages" / label / "1").exists()
            commit = refused["verification"]["report"]["report"]
            assert commit["status"] == "ERROR"
            evidence[name] = {"selector_errors": selectors, "preview_rpc_accepted": True,
                              "ordinary_preview_status": body["status"], "ordinary_commit_status": commit["status"],
                              "commit_rpc_error": refused["code"], "direct_z3_started": 0, "package_published": False}
    stop_suite_daemon(state)
    return evidence


def fresh_detached(args, know, vir, paired, direct):
    """Match the detached queries to the exact source identities and replay both engines."""
    result = {}
    for name, original in know.items():
        candidate = original["candidate"]
        compared = paired["paired"]("increment", name, args, vir, direct, original["legacy"], None)
        assert vir["canonical"](compared) == vir["canonical"](candidate), compared
        body = compared["direct_checks"]["conformance"]
        actual_increment = 1 if name.endswith("reference") else 2
        for search in body["searches"].values():
            if search["search"] == "sat":
                n = search["n"]
                lower, upper = original["legacy"]["provided_domain"]
                assert lower <= n <= upper and n + 1 <= (1 << 63) - 1
                result_value = n + actual_increment
                result_or_overflow = result_value if result_value <= (1 << 63) - 1 else "ArithmeticOverflow"
                assert result_or_overflow != n + 1
        result[name] = {"envelope": compared["envelope_sha256"], "wire_sha256": body["wire_sha256"],
                        "independent_integer_partition": body["integer_sign_partition"], "search": body["searches"]}
    return result


def replay(args, receipts):
    """Exercise one unchanged reference/fault pair across production and detached boundaries."""
    base = RT33 / "SCALAR-BACKEND-CORRESPONDENCE-01/run.py"
    vira = RT33 / "NATIVE-VIR-SPG-01/check.py"
    pair = RT33 / "NATIVE-VCG-PAIRED-01/check.py"
    adapter = RT33 / "NATIVE-VCG-DIRECT-SMT-01/check.py"
    reused = {str(path.relative_to(ROOT)): sha256(read_pinned(path)).hexdigest()
              for path in (base, vira, pair, adapter, ROOT / "draft/src/server/main.rs")}
    fixture, vir, paired, direct = (runpy.run_path(str(path)) for path in (base, vira, pair, adapter))
    tools = checked_tools(args, receipts, vir)
    know = {name: receipts["paired"]["subjects"][name] for name in ("increment_reference", "increment_fault")}
    try:
        with TemporaryDirectory(prefix="llmlang-correspondence-gate-") as temp:
            scratch = Path(temp)
            healthy = fresh_healthy(args, know, fixture, vir, paired, scratch)
            absent = fresh_without_managed(args, know, fixture, scratch)
            detached = fresh_detached(args, know, vir, paired, direct)
    finally:
        fixture["shutdown_suite_daemons"]()
    return {"ordinary_managed": healthy, "ordinary_without_managed": absent, "detached": detached,
            "exact_source_identities": {name: value["legacy"]["identities"] for name, value in know.items()},
            "tools_sha256": tools, "reused_source_sha256": reused}


def main():
    """Emit a pinned structured coverage ledger and one scoped admission replay."""
    cli = argparse.ArgumentParser(description=__doc__)
    for option in ("server", "boogie", "z3", "cvc5"):
        cli.add_argument(option, type=lambda value: Path(value).resolve(strict=True))
    args = cli.parse_args()
    evidence, pins, gate = archives()
    coverage = {"scalar": scalar_matrix(evidence), "floating": float_matrix(evidence),
                "context": context_matrix(evidence), "artifact": artifact_matrix(evidence)}
    print(json.dumps({
        "baseline": PIN, "active_gate": gate, "python": platform.python_version(), "inputs": pins,
        "coverage_observations": coverage, "same_claim_production_boundary": replay(args, evidence),
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
