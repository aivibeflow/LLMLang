"""Observe exact native six-transition prefixes and local scalar proof roles for POB-023."""
import argparse
import ctypes
from hashlib import file_digest
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = "research/formal-verification"
CAPTURE = f"{ROOT}/RT-33/SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"
ORIGINAL = f"{ROOT}/PROOF-OBLIGATION-BENCHMARK/cases/POB-023.json"
BASELINE = "615f369de38f4919b191ffd00b6828c0b21e1a6b"
SERVER_SOURCE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
SERVER_SHA256 = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
TESTS = "draft/build/server/tests"
PINS = (ORIGINAL, CAPTURE, "draft/src/server/scalar_source.rs", "draft/src/server/boogie_verify.rs",
        "draft/src/server/verification_runs.rs", "draft/build/server/mcp_client.py",
        f"{TESTS}/mcp_e2e.py", f"{TESTS}/mcp_test_daemon.py")


def need(condition, message):
    if not condition:
        raise ValueError(message)


def digest(path):
    with path.open("rb") as file:
        return file_digest(file, "sha256").hexdigest()


def expected_trace(n, stalled):
    """Derive the exact finite trace directly from descending values and padding at one."""
    if not stalled or n == 0:
        return {"states": list(range(n, -1, -1)), "complete": True}
    return {"states": list(range(n, 0, -1)) + [1] * (7 - n), "complete": False}


def unpack(raw):
    """Map the encoded native output to each state, length and completion bit."""
    value, trailer = divmod(raw, 16)
    steps, complete = divmod(trailer, 2)
    need(0 <= steps <= 6, "encoded native trace exceeds six transitions")
    states = []
    for _ in range(steps + 1):
        value, current = divmod(value, 8)
        need(0 <= current <= 5, "encoded native state outside declared domain")
        states.append(current)
    need(value == 0, "unexpected data before initial trace state")
    return {"states": states[::-1], "complete": bool(complete)}


def author(client, name, bodies):
    from mcp_e2e import apply_request, local

    package = f"countdown_{name}"
    strict = name == "stutter_strict_claim"
    linked = name.startswith("linked_")
    variant = name.removeprefix("linked_")
    function = bodies["decrease"] if variant == "reference" else bodies["stutter"]
    guarantee = (
        "(n == 1 and result == 1) or (n >= 2 and result == n - 1)"
        if variant == "stutter" else "result == n - 1"
    )
    monitor = (bodies["monitor"].replace("countdown::", f"{package}::") if linked else
               bodies.get(f"inline-{variant}"))
    ws = client.call("create_package", {"name": package, "language_version": "2.5.8.1.1"})
    operations = [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "step_claim", "rules": [
            {"kind": "requires", "predicate": "1 <= n <= 5"}, {"kind": "ensures", "predicate": guarantee},
        ]},
        {"op": "put_function", "id": "step", "signature": "(n: I64) -> I64",
         "canonical_body": function, "provided_contract": local("step_claim")},
        {"op": "put_interface", "id": "step_api", "name": "advance", "public_contract": local("step_claim")},
        {"op": "bind", "interface": local("step_api"), "implementation": local("step"),
         "expected_implementation": None},
    ]
    if not strict:
        operations.extend([
            {"op": "put_contract", "id": "observational", "rules": []},
            {"op": "put_function", "id": "trace", "signature": "safe (n: I64) -> I64",
             "canonical_body": monitor, "provided_contract": local("observational")},
            {"op": "put_interface", "id": "trace_api", "name": "bounded_trace",
             "public_contract": local("observational")},
            {"op": "bind", "interface": local("trace_api"), "implementation": local("trace"),
             "expected_implementation": None},
            {"op": "put_export", "interface": local("trace_api"),
             "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_countdown_trace"}},
        ])
    edit = client.call("apply_change_set", apply_request(ws["workspace_id"], 0, "fixture", operations))
    return edit, function, monitor


def selected_source(client, edited, name, function, monitor):
    ids = edited["identities"]
    observed = client.call("inspect_spg", {"workspace_id": edited["workspace_id"]})
    tables = observed["tables"]
    step = tables["functions"][ids["step"]]
    scope = tables["interfaces"][ids["step_api"]]
    need(step["canonicalBody"] == function and step["providedContractHash"] == ids["step_claim"]
         and scope["publicContractHash"] == ids["step_claim"], "step body or selected contract changed")
    trace = None
    if name != "stutter_strict_claim":
        trace = tables["functions"][ids["trace"]]
        need(trace["canonicalBody"] == monitor and trace["providedContractHash"] == ids["observational"],
             "trace body or declared observational scope changed")
        calls = [edge for edge in observed["call_graph"]["edges"] if edge["caller"] == ids["trace"]]
        if name.startswith("linked_"):
            need(len(calls) == 1 and calls[0]["callee"] == ids["step"], f"trace did not resolve exact step pin: {calls}")
        else:
            need(not calls, f"inline observational monitor has an unexpected call: {calls}")
    rules = [row for row in tables["contract_rules"].values() if row["contractHash"] == ids["step_claim"]]
    return {"step": step, "trace": trace, "step_scope": scope, "selected_step_rules": rules,
            "call_graph": observed["call_graph"], "ids": ids}


def attempts_for(client, edited, preview):
    from mcp_e2e import read_object

    prefix = f"llmlang://workspace/{edited['workspace_id']}/object"
    collected = []
    for key in preview["run_ids"]:
        run = read_object(client, f"{prefix}/verification_runs/{key}")["row"]
        obligation = read_object(client, f"{prefix}/verification_obligations/{run['obligation_hash']}")["row"]
        collected.append({"status": run["status"], "obligation": obligation})
    return sorted(collected, key=lambda row: row["obligation"]["obligation_hash"])


def observe_native(client, snapshot, name):
    artifact = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64",
                                            "optimize": True, "artifact_kind": "c_shared"})
    file = Path(artifact["artifact"])
    library = ctypes.CDLL(str(file))
    function = library.llmlang_c_countdown_trace
    function.argtypes = [ctypes.c_int64]
    function.restype = ctypes.c_int64
    rows = []
    for n in range(6):
        packed = function(n)
        actual = unpack(packed)
        need(actual == expected_trace(n, name == "stutter"), f"{name}/{n}: independent trace mismatch {actual}")
        rows.append({"n": n, "packed": packed, "trace": actual})
    return {"observations": rows, "snapshot": snapshot, "elf_sha256": digest(file)}


def trial(client, scratch, capture, name, bodies):
    from mcp_e2e import scope

    edited, function, body = author(client, name, bodies)
    source = selected_source(client, edited, name, function, body)
    preview = client.call("verify_workspace", scope(edited))
    report = preview["report"]["report"]
    strict = name == "stutter_strict_claim"
    linked = name.startswith("linked_")
    accepted = not strict and not linked
    expected_status = "UNSUPPORTED" if linked else "REJECTED" if strict else "VERIFIED"
    need(preview["report"]["ok"] == accepted and report["status"] == expected_status,
         f"{name}: ordinary route not as expected: {preview}")
    wire = scratch / f"{report['boogie_source_sha256']}.bpl"
    need(digest(wire) == report["boogie_source_sha256"], "reported generator digest differs")
    dump = wire.read_text()
    step = source["ids"]["step"]
    checks = []
    witnesses = []
    for check in report["checks"]:
        identity = report["identities"][check["function"]]
        need(identity["implementation_hash"] == step, "an unexpected monitor proof was emitted")
        for role in ("body_procedure", "refinement_procedure"):
            need(f"procedure {check[role]}(" in dump, "reported local procedure absent from Boogie input")
        witnesses.extend(row for row in check.get("body_counterexamples", []) if row["status"] == "confirmed-source")
        checks.append({key: check[key] for key in ("body", "refinement", "body_procedure", "refinement_procedure")})
    need(len(checks) == 1, "wrong count of exact scalar checks")
    if strict:
        need(len(witnesses) == 1 and witnesses[0]["arguments"] == {"n": 1} and
             witnesses[0]["observed_outcome"]["value"] == 1,
             "strict claim did not have the exact source-confirmed counterexample")
    attempts = attempts_for(client, edited, preview)
    role = {row["obligation"]["kind"]: row["status"] for row in attempts
            if row["obligation"].get("caller_impl_hash") == step}
    need(role.get("body_conformance") == ("REJECTED" if strict else "VERIFIED") and
         role.get("public_refinement") == "VERIFIED", f"wrong stored scalar proof roles: {attempts}")
    unsupported = []
    if linked:
        unsupported = [row for row in report["floating_checks"] if row["status"] == "UNSUPPORTED"]
        unsupported_row, = unsupported
        need(unsupported_row["kind"] == "callee_precondition" and
             unsupported_row["implementation_hash"] == source["ids"]["trace"] and
             unsupported_row["callee_impl_hash"] == step and
             "outside the floating-point proof fragment" in unsupported_row["diagnostic"],
             f"{name}: missing exact linked precondition refusal: {unsupported}")
    if accepted:
        need(source["ids"]["trace"] in report["no_behavioral_obligations"],
             "inline observational loop received an unexpected proof claim")
    commit = client.call("commit_workspace", scope(edited), succeeds=accepted)
    if not accepted:
        need(commit["code"] == "VerificationFailed" and "snapshot_id" not in commit,
             "refused source unexpectedly obtained publication authority")
        need(not any(package["name"] == f"countdown_{name}" for package in client.call("inspect_spg", {})["packages"]),
             f"{name}: refused fixture entered the published package catalog")
        native = None
    else:
        published = client.call("inspect_spg", {"snapshot_id": commit["snapshot_id"]})
        table = published["tables"]["functions"]
        need(table[source["ids"]["trace"]] == source["trace"] and table[step] == source["step"],
             "built snapshot did not preserve exact monitor and scalar source rows")
        native = observe_native(client, commit["snapshot_id"], name)
    if capture:
        (capture / f"{name}.bpl").write_bytes(wire.read_bytes())
    return {"source": source, "ordinary": report["status"], "checks": checks,
            "source_confirmed_witnesses": witnesses, "attempts": attempts, "unsupported": unsupported,
            "no_behavioral_obligations": report.get("no_behavioral_obligations", []),
            "boogie_sha256": digest(wire), "native": native,
            "commit": "published" if accepted else commit["code"]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("checkout", "server", "lean"):
        parser.add_argument(key, type=lambda value: Path(value).resolve(strict=True))
    parser.add_argument("--captured", type=Path)
    args = parser.parse_args()
    root = args.checkout
    need(not subprocess.check_output(["git", "-C", root, "diff", "--name-only", BASELINE, "--", *PINS]),
         "pinned Toolchain or benchmark inputs differ")
    build = ("draft/src/server", "draft/src/library", "draft/build/server/Cargo.toml", "draft/build/server/Cargo.lock")
    need(digest(args.server) == SERVER_SHA256 and not subprocess.check_output(
        ["git", "-C", root, "diff", "--name-only", SERVER_SOURCE, BASELINE, "--", *build]),
        "prepared server/source differs")
    case = json.loads((root / ORIGINAL).read_bytes())
    need(case["id"] == "POB-023" and case["revision"] == 1, "benchmark scope changed")
    if args.captured:
        args.captured.mkdir()
    tools = {"server": args.server, "lean": args.lean, "boogie": Path(os.environ["BOOGIE"]), "z3": Path(os.environ["Z3"])}
    bodies = {path.name.split(".")[0]: json.loads(path.read_bytes())["canonicalBody"]
              for path in HERE.glob("*.body.json")}
    names = ("reference", "stutter", "stutter_strict_claim", "linked_reference", "linked_stutter")
    sys.path.insert(0, str(root / TESTS))
    from mcp_e2e import server, shutdown_suite_daemons

    with TemporaryDirectory(prefix="llmlang-pob023-") as directory:
        scratch = Path(directory)
        try:
            with patch.dict(os.environ, {"BOOGIE": str(root / CAPTURE), "LLMLANG_REAL_BOOGIE": str(tools["boogie"]),
                                         "LLMLANG_BPL_CAPTURE": directory, "TMPDIR": directory}):
                with server(args.server, scratch / "catalog") as client:
                    runs = {name: trial(client, scratch, args.captured, name, bodies) for name in names}
        finally:
            shutdown_suite_daemons()
        lean = subprocess.run([args.lean, "-DwarningAsError=true", HERE / "Trace.lean"], timeout=25,
                              check=True, text=True, capture_output=True)
        *axioms, model = lean.stdout.splitlines()
        expected = [[expected_trace(n, stalled) for n in range(6)] for stalled in (False, True)]
        need(len(axioms) == 3 and not lean.stderr and "sorryAx" not in lean.stdout and json.loads(model) == expected,
             f"independent finite kernel replay differs: {lean}")
        need(runs["stutter"]["source"]["step"]["canonicalBody"] ==
             runs["stutter_strict_claim"]["source"]["step"]["canonicalBody"] and
             runs["stutter"]["source"]["ids"]["step_claim"] != runs["stutter_strict_claim"]["source"]["ids"]["step_claim"],
             "strict control changed body instead of selected claim")
        sample = sum(file.stat().st_size for file in scratch.rglob("*") if file.is_file())
    print(json.dumps({"baseline": BASELINE, "hash_seed": os.environ.get("PYTHONHASHSEED"),
                      "sources": {key: digest(root / key) for key in PINS},
                      "tools": {key: digest(file) for key, file in tools.items()},
                      "ordinary": runs, "kernel_axioms": axioms, "kernel_trace_tables": expected,
                      "model_sha256": digest(HERE / "Trace.lean"), "sampled_scratch_bytes": sample},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
