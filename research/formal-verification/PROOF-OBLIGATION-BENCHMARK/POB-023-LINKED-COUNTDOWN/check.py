"""Exercise the exact ordinary linked countdown admission and trace outputs."""

import argparse
import ctypes
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch


HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
TEMPLATE = json.loads((HERE / "bodies.json").read_bytes())["expanded"]["canonicalBody"]
BENCH = Path("research/formal-verification/PROOF-OBLIGATION-BENCHMARK")
PRIOR = BENCH / "POB023-BOUNDED-TRACE-01"
TESTS = Path("draft/build/server/tests")
BOOGIE_CAPTURE = Path("research/formal-verification/RT-33/SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh")
Z3_CAPTURE = BENCH / "POB025-GUARDED-INDEX-01/capture-z3.sh"
ORDINARY = ("reference", "stutter_truthful", "stutter_strict", "loop_reference")


def digest(path):
    """Identify exact file contents."""
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def command(*args):
    """Run a pinned helper with a bounded wait."""
    return subprocess.check_output(args, timeout=30)


def goal(stutter):
    """Generate the exact length, order and completion field predicates from the finite relation."""
    outcomes = []
    for n in range(6):
        if stutter and n:
            states = list(range(n, 0, -1)) + [1] * (7 - n)
            complete = False
        else:
            states = list(range(n, -1, -1))
            complete = True
        digits = sum(state * 8 ** index for index, state in enumerate(reversed(states)))
        code = 16 * digits + 2 * (len(states) - 1) + int(complete)
        outcomes.append(f"(n != {n} or result == {code})")
    return outcomes


def contract(label, requires, ensures):
    """Use the ordinary contract declaration and immutable rule identities."""
    return {"op": "put_contract", "id": label,
            "rules": [{"kind": kind, "predicate": rule}
                      for kind, items in (("requires", requires), ("ensures", ensures)) for rule in items]}


def author(mcp, client, label, templates):
    """Bind the original step and its requirement before installing the selected monitor."""
    is_loop = label == "loop_reference"
    stutter = label.startswith("stutter")
    package = "pob023_linked_" + label
    root = client.call("create_package", {"name": package, "language_version": "2.5.8.1.1"})
    step = templates["stutter" if stutter else "decrease"]
    step_rules = ("1 <= n <= 5",), (
        "(n == 1 and result == 1) or (n >= 2 and result == n - 1)" if stutter else "result == n - 1",
    )
    trace_rules = ("0 <= n <= 5",), goal(label == "stutter_truthful")
    declarations = [
        {"op": "set_version", "version": "1", "expected_version": None},
        contract("step_claim", *step_rules), contract("trace_claim", *trace_rules),
        {"op": "put_function", "id": "step", "signature": "(n: I64) -> I64",
         "canonical_body": step, "provided_contract": mcp.local("step_claim")},
        {"op": "put_interface", "id": "step_api", "name": "advance", "public_contract": mcp.local("step_claim")},
        {"op": "bind", "interface": mcp.local("step_api"), "implementation": mcp.local("step"),
         "expected_implementation": None},
    ]
    declared = client.call("apply_change_set", mcp.apply_request(root["workspace_id"], 0, "linked provider", declarations))
    ids = declared["identities"]
    body = (templates["monitor"].replace("countdown::", package + "::") if is_loop else
            TEMPLATE.replace("STEP_CONTRACT", ids["step_claim"]).replace("STEP", ids["step"]))
    operations = [
        {"op": "put_function", "id": "trace", "signature": ("safe " if is_loop else "") + "(n: I64) -> I64",
         "canonical_body": body, "provided_contract": ids["trace_claim"]},
        {"op": "put_interface", "id": "trace_api", "name": "bounded_trace", "public_contract": ids["trace_claim"]},
        {"op": "bind", "interface": mcp.local("trace_api"), "implementation": mcp.local("trace"),
         "expected_implementation": None},
        {"op": "put_export", "interface": mcp.local("trace_api"),
         "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_pob023_linked_trace"}},
    ]
    edited = client.call("apply_change_set", mcp.apply_request(root["workspace_id"], declared["revision"],
                         "linked monitor", operations))
    ids = ids | edited["identities"]
    observed = client.call("inspect_spg", {"workspace_id": root["workspace_id"]})
    tables = observed["tables"]
    subjects = {}
    for function, exact_body, (requires, ensures) in (("step", step, step_rules), ("trace", body, trace_rules)):
        impl = ids[function]
        claim = ids[function + "_claim"]
        function_row = tables["functions"][impl]
        assert function_row["canonicalBody"] == exact_body and function_row["providedContractHash"] == claim
        interface = ids[function + "_api"]
        assert tables["interfaces"][interface]["publicContractHash"] == claim
        binding, = [row for row in tables["bindings"].values() if row["interfaceHash"] == interface]
        assert binding["implHash"] == impl
        rules = sorted((row["kind"], row["predicate"]["expression"]) for row in tables["contract_rules"].values()
                       if row["contractHash"] == claim)
        assert rules == sorted((kind, rule) for kind, items in (("requires", requires), ("ensures", ensures))
                               for rule in items)
        subjects[function] = {"implementation": impl, "contract": claim, "body": exact_body, "rules": rules}
    edges = [edge for edge in observed["call_graph"]["edges"] if edge["caller"] == ids["trace"]]
    assert len(edges) == 1 and edges[0]["callee"] == ids["step"]
    return edited, subjects, edges


def verify(mcp, client, label, templates):
    """Handle ordinary proof and mandatory publication for an exact linked scope."""
    edited, subjects, edges = author(mcp, client, label, templates)
    request = mcp.scope(edited)
    outcome = client.call("verify_workspace", request)
    report = outcome["report"]["report"]
    expected = {"reference": "VERIFIED", "stutter_truthful": "VERIFIED", "stutter_strict": "REJECTED",
                "loop_reference": "UNSUPPORTED"}[label]
    assert report["status"] == expected, report
    run_rows = []
    root = f"llmlang://workspace/{edited['workspace_id']}/object"
    for identifier in outcome["run_ids"]:
        saved = mcp.read_object(client, f"{root}/verification_runs/{identifier}")["row"]
        obligation = mcp.read_object(client, f"{root}/verification_obligations/{saved['obligation_hash']}")["row"]
        run_rows.append({"status": saved["status"], "obligation": obligation})
    allowed = expected == "VERIFIED"
    result = client.call("commit_workspace", request, succeeds=allowed)
    if not allowed:
        assert result["code"] == "VerificationFailed" and "snapshot_id" not in result
    return {"subjects": subjects, "call_graph": edges, "report": report, "failures": outcome["failures"],
            "runs": sorted(run_rows, key=lambda row: row["obligation"]["obligation_hash"]),
            "snapshot": result.get("snapshot_id"), "gate": "published" if allowed else result["code"]}


def observe(client, claims):
    """Build only the two verified linked snapshots and retain complete packed outputs."""
    observed = {}
    for label in ("reference", "stutter_truthful"):
        snapshot = claims[label]["snapshot"]
        by_mode = {}
        for mode, optimized in (("O0", False), ("O3", True)):
            artifact = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64",
                                   "artifact_kind": "c_shared", "optimize": optimized})
            assert artifact["snapshot_id"] == snapshot and artifact["verification_status"] == "unchecked"
            binary, header = Path(artifact["artifact"]), Path(artifact["header"])
            try:
                library = ctypes.CDLL(str(binary))
                trace = library.llmlang_c_pob023_linked_trace
                trace.argtypes, trace.restype = [ctypes.c_int64], ctypes.c_int64
                by_mode[mode] = {"rows": [[n, trace(n)] for n in range(6)], "artifact_sha256": digest(binary),
                                 "status": artifact["verification_status"], "snapshot": snapshot}
            finally:
                binary.unlink()
                header.unlink()
        observed[label] = by_mode
    return observed


def main():
    """Check the named workspace and save the bytes submitted normally to both backends."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server", "rustc", "boogie", "z3", "archive"):
        parser.add_argument(name, type=lambda value: Path(value).resolve())
    args = parser.parse_args()
    prior_files = [PRIOR / f"{name}.body.json" for name in ("decrease", "stutter", "monitor")]
    paths = [BENCH / PROTOCOL["case"], *prior_files, BOOGIE_CAPTURE, Z3_CAPTURE, TESTS / "mcp_e2e.py",
             TESTS / "mcp_test_daemon.py", BENCH / "POB015-DEFINED-DIVISION-01/check.py",
             Path("draft/build/server/mcp_client.py")]
    sources = {}
    for path in paths:
        archived = command("git", "-C", args.checkout, "show", f"{PROTOCOL['baseline']}:{path}")
        assert archived == (args.checkout / path).read_bytes()
        sources[str(path)] = sha256(archived).hexdigest()
    assert not command("git", "-C", args.checkout, "diff", "--name-only", PROTOCOL["server_source"],
                       PROTOCOL["baseline"], "--", "draft/src/library", "draft/src/server", "draft/build/server/Cargo.lock")
    binaries = {name: digest(getattr(args, name)) for name in ("server", "rustc", "boogie", "z3")}
    assert binaries["server"] == PROTOCOL["server_sha256"]
    templates = {path.name.split(".")[0]: json.loads((args.checkout / path).read_bytes())["canonicalBody"]
                 for path in prior_files}
    sys.path.insert(0, str(args.checkout / TESTS))
    import mcp_e2e as mcp

    args.archive.mkdir(exist_ok=True)
    with TemporaryDirectory(prefix="llmlang-pob023-linked-") as temporary:
        root = Path(temporary)
        submitted = root / "wire"
        submitted.mkdir()
        environment = {"BOOGIE": str(args.checkout / BOOGIE_CAPTURE), "LLMLANG_REAL_BOOGIE": str(args.boogie),
                       "LLMLANG_BPL_CAPTURE": str(submitted), "Z3": str(args.checkout / Z3_CAPTURE),
                       "LLMLANG_REAL_Z3": str(args.z3), "LLMLANG_Z3_CAPTURE": str(submitted), "RUSTC": str(args.rustc)}
        try:
            with patch.dict(os.environ, environment), mcp.server(args.server, root / "catalog") as client:
                claims = {label: verify(mcp, client, label, templates) for label in ORDINARY}
                native = observe(client, claims)
        finally:
            mcp.shutdown_suite_daemons()
        wire = sorted({digest(path) + path.suffix for path in submitted.iterdir()})
        for path in submitted.iterdir():
            (args.archive / (digest(path) + path.suffix)).write_bytes(path.read_bytes())
    versions = {"python": sys.version.split()[0], "rustc": command(args.rustc, "--version").decode().strip(),
                "boogie": command(args.boogie, "/version").decode().splitlines()[0],
                "z3": command(args.z3, "--version").decode().strip()}
    print(json.dumps({"claims": claims, "native": native, "wire": wire, "sources": sources, "tools": binaries,
                      "versions": versions, "inputs": {name: digest(HERE / name)
                                   for name in ("check.py", "protocol.json", "bodies.json")}}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
