"""Match bounded POB-007 composition through ordinary MCP, Why3, Lean and a finite oracle."""
import argparse
from configparser import ConfigParser
import ctypes
from hashlib import file_digest
from itertools import product
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = "research/formal-verification"
RT = f"{ROOT}/RT-33"
BASELINE = "173e7ecd67c28ca9717d7d94750e199bdf6d7bc9"
SERVER_SOURCE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
SERVER_SHA256 = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
CAPTURE = f"{RT}/SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"
WHY3 = f"{RT}/WHY3-BOOGIE-ADAPTER-01/why3-debian"
CASE = f"{ROOT}/PROOF-OBLIGATION-BENCHMARK/cases/POB-007.json"
ORIGINAL_ORACLE = f"{ROOT}/PROOF-OBLIGATION-BENCHMARK/oracles.py"
TESTS = "draft/build/server/tests"
PINS = (CAPTURE, WHY3, CASE, ORIGINAL_ORACLE, "draft/build/server/mcp_client.py",
        f"{TESTS}/mcp_e2e.py", f"{TESTS}/mcp_test_daemon.py", "draft/src/server/boogie_verify.rs",
        "draft/src/server/verification_runs.rs")
ARGUMENTS = ("a", "b", "amount", "fail", "reserve")
PROVIDED = "0 <= a <= 4 and 0 <= amount <= 4 and 0 <= fail <= 1"
REQUIRED = "0 <= a <= 3 and 0 <= amount <= 4 and 0 <= fail <= 1"
DOMAIN = REQUIRED + " and 0 <= b <= 3 and 0 <= reserve <= 1"
PERMIT = "((a < amount or fail != 0) and result == 0) or ((a >= amount and fail == 0) and result == 1)"
DENIED = "a * 16 + b * 2"
TRANSFERRED = "64 + (a - amount) * 16 + (b + amount) * 2"
DOMAIN_POINTS = tuple(product(range(4), range(4), range(5), range(2), range(2)))


def need(condition, message):
    if not condition:
        raise ValueError(message)


def digest(path):
    with path.open("rb") as file:
        return file_digest(file, "sha256").hexdigest()


def expected_row(a, b, amount, fail, reserve):
    """Compute the independently stated complete abstract transfer from the requirement."""
    if fail or amount > a:
        return (0, a, b, reserve)
    return (1, a - amount, b + amount, reserve)


def from_wire(value):
    """Decode actual native and backend observations in independently reconstructed mixed radix."""
    code, reserve = divmod(value, 2)
    high, destination = divmod(code, 8)
    status, source = divmod(high, 4)
    return status, source, destination, reserve


def simulated_variant(name, args):
    """Classify the independently selected faults without calling the proof backend."""
    a, b, amount, fail, reserve = args
    expected = expected_row(*args)
    if name == "rollback" and fail and amount <= a:
        return (0, a - amount, b, reserve)
    if name.startswith("frame") and expected[0] == 1:
        return (*expected[:3], 1 - reserve)
    return expected


def oracle_counts(name):
    correct_finance = correct_frame = correct_combined = 0
    for inputs in DOMAIN_POINTS:
        expected = expected_row(*inputs)
        actual = simulated_variant(name, inputs)
        correct_finance += expected[:3] == actual[:3]
        correct_frame += expected[3] == actual[3]
        correct_combined += expected == actual
    return {"count": len(DOMAIN_POINTS), "financial_mismatches": len(DOMAIN_POINTS) - correct_finance,
            "frame_mismatches": len(DOMAIN_POINTS) - correct_frame,
            "combined_mismatches": len(DOMAIN_POINTS) - correct_combined}


def claim(full):
    def post(base):
        return f"result == {base} + reserve" if full else f"{base} <= result and result <= {base} + 1"

    return (f"((a < amount or fail != 0) and {post(DENIED)}) or "
            f"((a >= amount and fail == 0) and {post(TRANSFERRED)})")


def author(client, name, full, bodies):
    from mcp_e2e import apply_request, local

    def rules(key, pre, post):
        return {"op": "put_contract", "id": key, "rules": [
            {"kind": "requires", "predicate": pre}, {"kind": "ensures", "predicate": post},
        ]}

    ws = client.call("create_package", {"name": f"pob007_{name}", "language_version": "2.5.8.1.1"})
    prior = client.call("apply_change_set", apply_request(ws["workspace_id"], 0, "permission", [
        {"op": "set_version", "version": "1", "expected_version": None},
        rules("provided", PROVIDED, PERMIT), rules("required", REQUIRED, PERMIT),
        rules("caller_contract", DOMAIN, claim(full)),
        {"op": "put_function", "id": "permission", "signature": "(a: I64, amount: I64, fail: I64) -> I64",
         "canonical_body": bodies["permission"], "provided_contract": local("provided")},
    ]))
    body_name = "frame" if name == "frame_projection" else name
    ids = prior["identities"]
    body = bodies[body_name].replace("{{provider}}", ids["permission"]).replace("{{required}}", ids["required"])
    edited = client.call("apply_change_set", apply_request(ws["workspace_id"], prior["revision"], "composition", [
        {"op": "put_function", "id": "caller", "signature": "(a: I64, b: I64, amount: I64, fail: I64, reserve: I64) -> I64",
         "canonical_body": body, "provided_contract": ids["caller_contract"]},
        {"op": "put_interface", "id": "api", "name": "transfer", "public_contract": ids["caller_contract"]},
        {"op": "bind", "interface": local("api"), "implementation": local("caller"), "expected_implementation": None},
        {"op": "put_export", "interface": local("api"),
         "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_pob007_transfer"}},
    ]))
    return edited, ids | edited["identities"], body


def selected_source(client, edited, ids, body, provider, full):
    spg = client.call("inspect_spg", {"workspace_id": edited["workspace_id"], "mode": "raw"})
    tables = spg["tables"]
    for name, expected in (("caller", body), ("permission", provider)):
        actual = tables["functions"][ids[name]]["canonicalBody"]
        need(actual == expected, f"canonical source drift on {name}: {actual}")
    caller = tables["functions"][ids["caller"]]
    callee = tables["functions"][ids["permission"]]
    binding, = tables["bindings"].values()
    public = tables["interfaces"][ids["api"]]
    need(binding["implHash"] == ids["caller"] and binding["interfaceHash"] == ids["api"] and
         public["publicContractHash"] == ids["caller_contract"] and
         caller["providedContractHash"] == ids["caller_contract"] and
         callee["providedContractHash"] == ids["provided"], "selected modular provider/public binding differs")
    claim_ids = {ids["provided"]: ("permission", PROVIDED, PERMIT), ids["required"]: ("call", REQUIRED, PERMIT),
                 ids["caller_contract"]: ("caller", DOMAIN, claim(full))}
    clauses = {}
    for key, (role, pre, post) in claim_ids.items():
        records = [row for row in tables["contract_rules"].values() if row["contractHash"] == key]
        clauses[role] = records
        need({row["kind"]: row["predicate"]["expression"] for row in records} == {"requires": pre, "ensures": post},
             f"{role} clause bytes differ")
    need(spg["call_graph"]["edges"] == [{"caller": ids["caller"], "callee": ids["permission"],
                                        "required_contract_hash": ids["required"]}], "exact call graph differs")
    return {"caller": caller, "provider": callee, "clauses": clauses, "binding": binding, "interface": public,
            "call_graph": spg["call_graph"], "ids": ids}


def read_attempts(client, edited, report):
    from mcp_e2e import read_object

    prefix = f"llmlang://workspace/{edited['workspace_id']}/object"
    rows = []
    for key in report["run_ids"]:
        run = read_object(client, f"{prefix}/verification_runs/{key}")["row"]
        obligation = read_object(client, f"{prefix}/verification_obligations/{run['obligation_hash']}")["row"]
        rows.append({"status": run["status"], "obligation": obligation, "toolchain": run["toolchain_digest"]})
    return sorted(rows, key=lambda row: row["obligation"]["obligation_hash"])


def native_table(client, snapshot, name):
    build = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64",
                                          "optimize": True, "artifact_kind": "c_shared"})
    path = Path(build["artifact"])
    library = ctypes.CDLL(str(path))
    native = library.llmlang_c_pob007_transfer
    native.argtypes = [ctypes.c_int64] * len(ARGUMENTS)
    native.restype = ctypes.c_int64
    rows = []
    for inputs in DOMAIN_POINTS:
        packed = native(*inputs)
        actual = from_wire(packed)
        need(actual == simulated_variant(name, inputs), f"{name}: native source model mismatch at {inputs}")
        need(actual[:3] == expected_row(*inputs)[:3], f"{name}: wrong admitted finance result")
        rows.append([list(inputs), packed])
    return {"values": rows, "sha256": digest(path), "snapshot": snapshot}


def observe(client, scratch, capture, name, expectation, bodies):
    from mcp_e2e import scope

    edited, ids, body = author(client, name, expectation["claim"] == "full", bodies)
    source = selected_source(client, edited, ids, body, bodies["permission"], expectation["claim"] == "full")
    preview = client.call("verify_workspace", scope(edited))
    report = preview["report"]["report"]
    expected_status = expectation["ordinary"]
    accepted = expected_status == "VERIFIED"
    need(report["status"] == expected_status and preview["report"]["ok"] == accepted,
         f"{name}: ordinary verification disposition differs: {preview}")
    archive = scratch / f"{report['boogie_source_sha256']}.bpl"
    need(digest(archive) == report["boogie_source_sha256"], "captured Boogie digest differs")
    wire = archive.read_text()
    checks = []
    counterexamples = []
    for row in report["checks"]:
        identity = report["identities"][row["function"]]
        need(all(f"procedure {row[key]}(" in wire for key in ("body_procedure", "refinement_procedure")),
             "missing reported procedure in captured Boogie input")
        if identity["implementation_hash"] == ids["caller"]:
            for witness in row.get("body_counterexamples", []):
                if witness["status"] != "confirmed-source":
                    continue
                args = tuple(witness["arguments"][label] for label in ARGUMENTS)
                actual = from_wire(witness["observed_outcome"]["value"])
                need(args in DOMAIN_POINTS and actual == simulated_variant(name, args) and
                     actual != expected_row(*args), f"{name}: source-confirmed observation does not distinguish mutant")
                counterexamples.append({"input": args, "observed": actual, "oracle": expected_row(*args)})
        fields = ("function", "body", "refinement", "body_procedure", "refinement_procedure")
        checks.append({"identity": identity, **{key: row[key] for key in fields}})
    need(accepted or counterexamples, f"{name}: missing source-confirmed counterexample")
    attempts = read_attempts(client, edited, preview)
    need(any(row["status"] in ("VERIFIED", "UNKNOWN", "REJECTED") and row["obligation"]["kind"] == "call_compatibility"
             and row["obligation"]["caller_impl_hash"] == ids["caller"]
             and row["obligation"]["callee_impl_hash"] == ids["permission"]
             and row["obligation"]["caller_required_contract_hash"] == ids["required"] for row in attempts),
         "missing exact persisted required call row")
    need(any(row["status"] == "VERIFIED" and row["obligation"]["kind"] == "body_conformance"
             and row["obligation"]["caller_impl_hash"] == ids["permission"] for row in attempts),
         "isolated provider conformance did not verify")
    commit = client.call("commit_workspace", scope(edited), succeeds=accepted)
    if accepted:
        native = native_table(client, commit["snapshot_id"], name)
    else:
        need(commit["code"] == "VerificationFailed" and
             client.call("inspect_workspace", {"workspace_id": edited["workspace_id"]})["state"] == "open",
             "rejected full contract received publication authority")
        native = None
    if capture:
        (capture / f"{name}.bpl").write_bytes(archive.read_bytes())
    return {"source": source, "ordinary": report["status"], "native": native,
            "commit": "published" if accepted else commit["code"],
            "checks": sorted(checks, key=lambda row: row["function"]),
            "attempts": attempts, "counterexamples": counterexamples,
            "boogie_sha256": report["boogie_source_sha256"]}


def whyml(name, full):
    """Emit a named proof comparison for the same selected restricted body shape."""
    failure = "a*16 + b*2 + reserve"
    if name == "rollback":
        failure = f"if amount <= a then (a - amount)*16 + b*2 + reserve else {failure}"
    exit_tail = "1 - reserve" if name.startswith("frame") else "reserve"

    def predicate(base):
        if full:
            return f"result = {base} + reserve"
        return f"{base} <= result /\\ result <= {base} + 1"

    gate = "((a < amount \\/ fail <> 0) /\\ result = 0) \\/ ((a >= amount /\\ fail = 0) /\\ result = 1)"
    return f"""module Transfer
  use int.Int
  let permission (a amount fail: int) : int
    requires {{ 0 <= a /\\ a <= 4 /\\ 0 <= amount /\\ amount <= 4 /\\ 0 <= fail /\\ fail <= 1 }}
    ensures {{ {gate} }}
  = if a < amount then 0 else if fail <> 0 then 0 else 1

  let transfer (a b amount fail reserve: int) : int
    requires {{ 0 <= a /\\ a <= 3 /\\ 0 <= b /\\ b <= 3 /\\
                0 <= amount /\\ amount <= 4 /\\ 0 <= fail /\\ fail <= 1 /\\ 0 <= reserve /\\ reserve <= 1 }}
    ensures {{ ((a < amount \\/ fail <> 0) /\\ {predicate("a*16 + b*2")}) \\/
               ((a >= amount /\\ fail = 0) /\\ {predicate("64 + (a - amount)*16 + (b + amount)*2")}) }}
  = let permit = permission a amount fail in
    if permit = 0 then ({failure})
    else 64 + (a - amount)*16 + (b + amount)*2 + {exit_tail}
end
"""


def why_compare(root, scratch, bundle, z3, cases, capture):
    launcher = root / WHY3
    config = scratch / "why3.conf"
    env = {**os.environ, "WHY3_BUNDLE": str(bundle), "WHY3CONFIG": str(config),
           "PATH": f"{z3.parent}:{os.environ['PATH']}"}
    subprocess.run([launcher, "config", "detect"], env=env, capture_output=True, text=True, timeout=15, check=True)
    parsed = ConfigParser(interpolation=None)
    need(parsed.read(config) and parsed["partial_prover"]["name"].strip('"') == "Z3" and
         parsed["partial_prover"]["version"].strip('"') == "4.13.3" and
         Path(parsed["partial_prover"]["path"].strip('"')).resolve() == z3.resolve(),
         "Why3 did not select the pinned comparison solver")
    output = {}
    for label, case in cases.items():
        name = label + ".mlw"
        (scratch / name).write_text(whyml(label, case["claim"] == "full"))
        goals = {}
        for goal in ("permission'vc", "transfer'vc"):
            command = [launcher, "prove", "-P", "Z3,4.13.3,", name, "-T", "Transfer", "-G", goal]
            raw = subprocess.run([*command, "--json"], cwd=scratch, env=env, capture_output=True, text=True, timeout=20)
            need(raw.stdout.startswith("{"), f"Why3 did not return a named goal result: {raw}")
            message = json.loads(raw.stdout)
            expected = "Valid" if goal == "permission'vc" or case["ordinary"] == "VERIFIED" else "Unknown\n(sat)"
            need(message["term"]["goal_name"] == goal and
                 message["prover-result"]["answer"] == expected and not raw.stderr and
                 raw.returncode == (0 if expected == "Valid" else 2), f"Why3 scope or verdict differs: {raw}")
            export = scratch / f"{label}-{goal.replace(chr(39), '-')}"
            export.mkdir()
            result = subprocess.run([*command, "-o", export], cwd=scratch, env=env, capture_output=True,
                                    text=True, timeout=20, check=True)
            need(not result.stderr, f"Why3 export diagnostic: {result.stderr}")
            file, = export.glob("*.smt2")
            replay = subprocess.run([z3, "-in", "-smt2"], input=file.read_text(), capture_output=True,
                                    text=True, timeout=15, check=True)
            expected_z3 = "unsat" if expected == "Valid" else "sat"
            need(not replay.stderr and replay.stdout.splitlines()[0] == expected_z3,
                 f"external replay of named Why3 goal differs: {replay}")
            if capture:
                (capture / f"{export.name}.smt2").write_bytes(file.read_bytes())
            goals[goal] = {"answer": expected, "exact_smt2_sha256": digest(file), "z3_replay": expected_z3}
        if capture:
            (capture / name).write_bytes((scratch / name).read_bytes())
        output[label] = {"whyml_sha256": digest(scratch / name), "goals": goals}
    return output


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server", "lean", "why3_bundle"):
        parser.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    parser.add_argument("--captured", type=Path)
    args = parser.parse_args()
    root = args.checkout
    tools = {"server": args.server, "lean": args.lean, "boogie": Path(os.environ["BOOGIE"]),
             "z3": Path(os.environ["Z3"]), "why3": args.why3_bundle / "root/usr/bin/why3",
             "proot": args.why3_bundle / "proot/usr/bin/proot",
             "why3server": args.why3_bundle / "root/usr/lib/x86_64-linux-gnu/ocaml/5.3.0/why3/why3server",
             "why3prove": args.why3_bundle / "root/usr/lib/x86_64-linux-gnu/ocaml/5.3.0/why3/commands/why3prove.cmxs",
             "why3config": args.why3_bundle / "root/usr/lib/x86_64-linux-gnu/ocaml/5.3.0/why3/commands/why3config.cmxs"}
    need(not subprocess.check_output(["git", "-C", root, "diff", "--name-only", BASELINE, "--", *PINS]),
         "one or more pinned sources differ")
    build = ("draft/src/server", "draft/src/library", "draft/build/server/Cargo.toml", "draft/build/server/Cargo.lock")
    need(digest(args.server) == SERVER_SHA256 and not subprocess.check_output(
        ["git", "-C", root, "diff", "--name-only", SERVER_SOURCE, BASELINE, "--", *build]),
        "prepared Toolchain or checked build inputs differ")
    plan = json.loads((HERE / "preregister.json").read_bytes())
    case = json.loads((root / CASE).read_bytes())
    need(case["id"] == "POB-007" and case["revision"] == 1 and len(DOMAIN_POINTS) == 320, "fixture scope changed")
    counts = {}
    for name, expectation in plan["cases"].items():
        observed = oracle_counts(name)
        need(all(observed[key] == expectation[key] for key in observed if key != "count"),
             "preregistered witness counts disagree with independent finite oracle")
        counts[name] = observed
    if args.captured:
        args.captured.mkdir()
    bodies = {path.name.split(".")[0]: json.loads(path.read_bytes())["canonicalBody"]
              for path in HERE.glob("*.body.json")}
    sys.path.insert(0, str(root / TESTS))
    from mcp_e2e import server, shutdown_suite_daemons

    with TemporaryDirectory(prefix="llmlang-pob007-") as folder:
        scratch = Path(folder)
        env = {"BOOGIE": str(root / CAPTURE), "LLMLANG_REAL_BOOGIE": str(tools["boogie"]),
               "LLMLANG_BPL_CAPTURE": folder, "TMPDIR": folder}
        try:
            with patch.dict(os.environ, env), server(args.server, scratch / "catalog") as client:
                ordinary = {name: observe(client, scratch, args.captured, name, expected, bodies)
                            for name, expected in plan["cases"].items()}
        finally:
            shutdown_suite_daemons()
        need(ordinary["frame"]["source"]["ids"]["caller_contract"] !=
             ordinary["frame_projection"]["source"]["ids"]["caller_contract"],
             "weaker public claim did not change its scope identity")
        why3 = why_compare(root, scratch, args.why3_bundle, tools["z3"], plan["cases"], args.captured)
        lean = subprocess.run([args.lean, "-DwarningAsError=true", HERE / "Oracle.lean"], capture_output=True,
                              text=True, timeout=40, check=True)
        *axioms, observations = lean.stdout.splitlines()
        need(not lean.stderr and len(axioms) == 4 and all("sorryAx" not in line for line in axioms),
             f"unexpected Lean output: {lean}")
        need(json.loads(observations) == [[row[key] for key in
             ("count", "financial_mismatches", "frame_mismatches", "combined_mismatches")]
             for row in list(counts.values())[:3]], "kernel oracle differs from independently enumerated outcomes")
        sample = sum(path.stat().st_size for path in scratch.rglob("*") if path.is_file())
    print(json.dumps({"baseline": BASELINE, "hash_seed": os.environ.get("PYTHONHASHSEED"),
                      "source_sha256": {pin: digest(root / pin) for pin in PINS},
                      "tool_sha256": {key: digest(path) for key, path in tools.items()},
                      "lean_source_sha256": digest(HERE / "Oracle.lean"),
                      "oracle_counts": counts, "kernel_axioms": axioms, "ordinary": ordinary, "why3": why3,
                      "sampled_scratch_bytes": sample}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
