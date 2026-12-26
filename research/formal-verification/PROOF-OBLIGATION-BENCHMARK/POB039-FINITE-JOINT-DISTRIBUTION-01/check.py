"""Check finite POB-039 observations and exact scalar claims through ordinary Toolchain."""
import argparse
from collections import Counter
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
CASE = f"{ROOT}/PROOF-OBLIGATION-BENCHMARK/cases/POB-039.json"
CAPTURE = f"{ROOT}/RT-33/SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"
TESTS = "draft/build/server/tests"
BASELINE = "4e70cf996ef4598521c62f59b98af55f22967a6c"
SERVER_SOURCE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
SERVER_SHA256 = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
PINS = (CASE, CAPTURE, "draft/src/server/boogie_verify.rs", "draft/src/server/verification_runs.rs",
        "draft/build/server/mcp_client.py", f"{TESTS}/mcp_e2e.py", f"{TESTS}/mcp_test_daemon.py")
SIGNATURE = "(n: I64) -> I64"
CLAIMS = {
    "identity": "result == n",
    "correlation": "(n < 2 and result == 0) or (n >= 2 and result == 3)",
    "or_result": "(n == 0 and result == 0) or (n > 0 and result == 1)",
    "first_result": "(n < 2 and result == 0) or (n >= 2 and result == 1)",
}
POSITIVE = {"independent": ("independent", "identity"), "correlated": ("correlated", "correlation"),
            "reference": ("reference", "or_result"), "alternative": ("alternative", "or_result"),
            "first_only": ("first_only", "first_result")}
NEGATIVE = {"correlation_under_identity": ("correlated", "identity"),
            "first_only_under_or": ("first_only", "or_result")}
EXPECTED = {"independent": [0, 1, 2, 3], "correlated": [0, 0, 3, 3],
            "reference": [0, 1, 1, 1], "alternative": [0, 1, 1, 1], "first_only": [0, 0, 1, 1]}


def need(condition, message):
    if not condition:
        raise ValueError(message)


def digest(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def author(client, label, shapes, bodies, export):
    from mcp_e2e import apply_request, local

    ws = client.call("create_package", {"name": f"pob039_{label}", "language_version": "2.5.8.1.1"})
    operations = [{"op": "set_version", "version": "1", "expected_version": None}]
    for name, (body, contract) in shapes.items():
        operations.extend([
            {"op": "put_contract", "id": f"{name}_contract", "rules": [
                {"kind": "requires", "predicate": "0 <= n <= 3"},
                {"kind": "ensures", "predicate": CLAIMS[contract]},
            ]},
            {"op": "put_function", "id": name, "signature": SIGNATURE,
             "canonical_body": bodies[body], "provided_contract": local(f"{name}_contract")},
            {"op": "put_interface", "id": f"{name}_api", "name": name, "public_contract": local(f"{name}_contract")},
            {"op": "bind", "interface": local(f"{name}_api"), "implementation": local(name),
             "expected_implementation": None},
        ])
        if export:
            operations.append({"op": "put_export", "interface": local(f"{name}_api"),
                               "declaration": {"abi": "linux-x86_64-sysv", "symbol": f"llmlang_c_pob039_{name}"}})
    return client.call("apply_change_set", apply_request(ws["workspace_id"], 0, "observe-distribution", operations))


def selected(client, edited, shapes, bodies):
    ids = edited["identities"]
    spg = client.call("inspect_spg", {"workspace_id": edited["workspace_id"]})["tables"]
    rows = {}
    for name, (body, claim) in shapes.items():
        implementation, interface, contract = ids[name], ids[f"{name}_api"], ids[f"{name}_contract"]
        source = spg["functions"][implementation]
        public = spg["interfaces"][interface]
        rules = [row for row in spg["contract_rules"].values() if row["contractHash"] == contract]
        bindings = [row for row in spg["bindings"].values() if row["interfaceHash"] == interface]
        need(source["canonicalBody"] == bodies[body] and source["providedContractHash"] == contract
             and public["publicContractHash"] == contract and len(bindings) == 1
             and bindings[0]["implHash"] == implementation, "exact scalar scope identity changed")
        need({row["kind"]: row["predicate"]["expression"] for row in rules} ==
             {"requires": "0 <= n <= 3", "ensures": CLAIMS[claim]}, "exact claim grammar differs")
        rows[name] = {"function": source, "interface": public, "rules": rules, "binding": bindings[0]}
    return rows


def run_case(client, scratch, capture, label, shapes, bodies, accepted):
    from mcp_e2e import read_object, scope

    edited = author(client, label, shapes, bodies, accepted)
    subject = selected(client, edited, shapes, bodies)
    aliases = {row["function"]["implHash"]: name for name, row in subject.items()}
    preview = client.call("verify_workspace", scope(edited))
    report = preview["report"]["report"]
    need(preview["report"]["ok"] == accepted and report["status"] == ("VERIFIED" if accepted else "REJECTED"),
         f"{label}: unexpected ordinary verifier disposition: {preview}")
    wire = scratch / f"{report['boogie_source_sha256']}.bpl"
    need(digest(wire) == report["boogie_source_sha256"], "proof input bytes differ")
    input_text = wire.read_text()
    checks = {}
    for row in report["checks"]:
        identity = report["identities"][row["function"]]["implementation_hash"]
        name = aliases[identity]
        for key in ("body_procedure", "refinement_procedure"):
            need(f"procedure {row[key]}(" in input_text, "missing exact generated procedure")
        checks[name] = {key: row[key] for key in ("body", "refinement", "body_procedure", "refinement_procedure")}
        if not accepted:
            witnesses = [item for item in row.get("body_counterexamples", []) if item["status"] == "confirmed-source"]
            need(len(witnesses) == 1, f"wrong count of source-confirmed witnesses: {witnesses}")
            result = witnesses[0]
            point = result["arguments"]["n"]
            actual = result["observed_outcome"]["value"]
            case_body, offered = shapes[name]
            intended = EXPECTED["independent" if offered == "identity" else "reference"]
            need(0 <= point <= 3 and actual == EXPECTED[case_body][point] and actual != intended[point],
                 f"{label}: counterexample fails independent finite oracle")
            checks[name]["confirmed_witness"] = {"input": point, "observed": actual, "required": intended[point]}
    need(checks.keys() == shapes.keys(), f"{label}: unexpected check roster")
    attempts = []
    prefix = f"llmlang://workspace/{edited['workspace_id']}/object"
    for key in preview["run_ids"]:
        row = read_object(client, f"{prefix}/verification_runs/{key}")["row"]
        obligation = read_object(client, f"{prefix}/verification_obligations/{row['obligation_hash']}")["row"]
        attempts.append({"status": row["status"], "obligation": obligation})
    attempts.sort(key=lambda item: item["obligation"]["obligation_hash"])
    for implementation in aliases:
        roles = {row["obligation"]["kind"]: row["status"] for row in attempts
                 if row["obligation"]["caller_impl_hash"] == implementation}
        need(roles == {"body_conformance": "VERIFIED" if accepted else "REJECTED", "public_refinement": "VERIFIED"},
             f"{label}: wrong stored proof roles: {roles}")
    commit = client.call("commit_workspace", scope(edited), succeeds=accepted)
    native = None
    if accepted:
        snapshot = commit["snapshot_id"]
        published = client.call("inspect_spg", {"snapshot_id": snapshot})["tables"]["functions"]
        need(all(published[identity] == subject[name]["function"] for identity, name in aliases.items()),
             "ordinary published source is different from the verified body")
        output = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64",
                                               "optimize": True, "artifact_kind": "c_shared"})
        artifact = Path(output["artifact"])
        library = ctypes.CDLL(str(artifact))
        values = {}
        for name in shapes:
            function = getattr(library, f"llmlang_c_pob039_{name}")
            function.argtypes = [ctypes.c_int64]
            function.restype = ctypes.c_int64
            values[name] = [function(n) for n in range(4)]
            need(values[name] == EXPECTED[name], f"{name}: ordinary ABI observations differ")
        native = {"snapshot": snapshot, "sha256": digest(artifact), "values": values}
    else:
        need(commit["code"] == "VerificationFailed" and "snapshot_id" not in commit and
             client.call("inspect_workspace", {"workspace_id": edited["workspace_id"]})["state"] == "open",
             f"{label}: wrong mandatory commit disposition")
    if capture:
        (capture / f"{label}.bpl").write_bytes(wire.read_bytes())
    return {"source": subject, "status": report["status"], "commit": "published" if accepted else commit["code"],
            "checks": checks, "attempts": attempts, "boogie_sha256": digest(wire), "native": native}


def populations(specification, values):
    """Join the emitted pointwise tables over four explicitly weighted input buckets."""
    rows = {}
    for label, item in specification.items():
        pair_map = values[item["pair_map"]]
        decision = values[item["decision"]]
        histogram = [Counter(pair_map)[code] for code in range(4)]
        uniform = sum(code // 2 for code in pair_map) == sum(code % 2 for code in pair_map) == 2
        product_law = histogram == [1, 1, 1, 1]
        success = sum(decision[pair] for pair in pair_map)
        need((uniform, product_law, success) ==
             (item["uniform_marginals"], item["product_law"], item["successes"]), "joint population result differs")
        rows[label] = {"histogram": histogram, "uniform_marginals": uniform, "product_law": product_law,
                       "successes": success, "denominator": 4,
                       "classification": "outside-assumption" if not product_law else "meets-O2" if success == 3
                       else "refutes-O2"}
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("checkout", "server", "lean"):
        parser.add_argument(key, type=lambda raw: Path(raw).resolve(strict=True))
    parser.add_argument("--captured", type=Path)
    args = parser.parse_args()
    root = args.checkout
    need(not subprocess.check_output(["git", "-C", root, "diff", "--name-only", BASELINE, "--", *PINS]),
         "maintained or benchmark input drift")
    build = ("draft/src/server", "draft/src/library", "draft/build/server/Cargo.toml", "draft/build/server/Cargo.lock")
    need(digest(args.server) == SERVER_SHA256 and not subprocess.check_output(
        ["git", "-C", root, "diff", "--name-only", SERVER_SOURCE, BASELINE, "--", *build]),
        "prepared server/source drift")
    case = json.loads((root / CASE).read_bytes())
    need(case["id"] == "POB-039" and case["revision"] == 1, "benchmark entry drift")
    if args.captured:
        args.captured.mkdir()
    plan = json.loads((HERE / "preregister.json").read_bytes())
    bodies = {path.name.split(".")[0]: json.loads(path.read_bytes())["canonicalBody"]
              for path in HERE.glob("*.body.json")}
    tools = {"server": args.server, "lean": args.lean, "boogie": Path(os.environ["BOOGIE"]), "z3": Path(os.environ["Z3"])}
    sys.path.insert(0, str(root / TESTS))
    from mcp_e2e import server, shutdown_suite_daemons

    with TemporaryDirectory(prefix="llmlang-pob039-") as path:
        scratch = Path(path)
        try:
            with patch.dict(os.environ, {"BOOGIE": str(root / CAPTURE), "LLMLANG_REAL_BOOGIE": str(tools["boogie"]),
                                         "LLMLANG_BPL_CAPTURE": path, "TMPDIR": path}):
                with server(args.server, scratch / "catalog") as client:
                    ordinary = {"truthful_tables": run_case(client, scratch, args.captured, "truthful_tables",
                                                            POSITIVE, bodies, True)}
                    for negative, claims in NEGATIVE.items():
                        ordinary[negative] = run_case(client, scratch, args.captured, negative,
                                                      {negative: claims}, bodies, False)
                for negative, (body, _) in NEGATIVE.items():
                    original = ordinary["truthful_tables"]["source"][body]["function"]
                    modified = ordinary[negative]["source"][negative]["function"]
                    need(original["canonicalBody"] == modified["canonicalBody"] and
                         original["providedContractHash"] != modified["providedContractHash"],
                         f"{negative}: did not preserve source body under distinct claim")
        finally:
            shutdown_suite_daemons()
        results = populations(plan["cases"], ordinary["truthful_tables"]["native"]["values"])
        kernel = subprocess.run([args.lean, "-DwarningAsError=true", HERE / "Distribution.lean"],
                                capture_output=True, text=True, check=True, timeout=25)
        *axioms, packed = kernel.stdout.splitlines()
        expected_kernel = [[value["uniform_marginals"], [value["product_law"], value["successes"]]]
                           for value in results.values()]
        need(len(axioms) == 6 and "sorryAx" not in kernel.stdout and not kernel.stderr and
             json.loads(packed) == expected_kernel, f"independent Lean population differs: {kernel}")
        usage = sum(file.stat().st_size for file in scratch.rglob("*") if file.is_file())
    print(json.dumps({"baseline": BASELINE, "hash_seed": os.environ.get("PYTHONHASHSEED"),
                      "sampled_scratch_bytes": usage, "ordinary": ordinary, "populations": results,
                      "kernel_axioms": axioms, "lean_sha256": digest(HERE / "Distribution.lean"),
                      "source_sha256": {name: digest(root / name) for name in PINS},
                      "tool_sha256": {name: digest(path) for name, path in tools.items()}},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
