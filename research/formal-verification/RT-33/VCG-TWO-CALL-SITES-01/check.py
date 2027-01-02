"""Replay an exact two-site scalar VIR and modular obligation roster."""
import argparse
import ctypes
from copy import deepcopy
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
BASELINE = "3970ac7ac8e7a0e2df70bf5278aca3b5629460a8"
SERVER_SOURCE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
SERVER_SHA256 = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
SUITE = "draft/build/server/tests"
CAPTURE = "research/formal-verification/RT-33/SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"
PINS = (CAPTURE, f"{SUITE}/mcp_e2e.py", f"{SUITE}/mcp_test_daemon.py", "draft/build/server/mcp_client.py",
        "draft/src/server/inspection.rs", "draft/src/server/scalar_source.rs",
        "draft/src/server/verification_runs.rs", "draft/adr/082-native-verification-ir-and-vcg.md",
        "draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md")
EDITION = "2.5.8.1.1"
SIGNATURE = "(n: I64) -> I64"
ID = r"[a-f0-9]{64}"
CALL = r'call\("(' + ID + r')", "(' + ID + r')", ([na])\)'
CALLER = re.compile(r"\{ let a = (?P<first>" + CALL + r"); return (?P<second>" + CALL + r"); \}")
SITES = ("first", "second")
SITE_ROLES = ("precondition", "provider_body", "required_input", "required_outcome")
ROLES = tuple(f"{site}_{role}" for site in SITES for role in SITE_ROLES) + (
    "caller_outcome", "public_input", "public_outcome")


def need(condition, message):
    if not condition:
        raise ValueError(message)


def digest(path):
    with path.open("rb") as file:
        return file_digest(file, "sha256").hexdigest()


def identity(value):
    return sha256(json.dumps(value, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def contract_operations(name, low, high, bumps):
    predicate = " or ".join(f"result == n + {delta}" for delta in bumps)
    return {"op": "put_contract", "id": name, "rules": [
        {"kind": "requires", "predicate": f"{low} <= n <= {high}"},
        {"kind": "ensures", "predicate": predicate},
    ]}


def author(client, case, config, bodies):
    from mcp_e2e import apply_request, local

    workspace = client.call("create_package", {"name": f"two_calls_{case}", "language_version": EDITION})
    operations = [
        {"op": "set_version", "version": "1", "expected_version": None},
        contract_operations("provided", 0, 4, [1]),
        contract_operations("required_first", 0, 2, config["first_bumps"]),
        contract_operations("required_second", 1, config["second_upper"], [1]),
        contract_operations("caller_contract", 0, 2, [2]),
        contract_operations("public_contract", 0, 2, [config["public_bump"]]),
        {"op": "put_function", "id": "provider", "signature": SIGNATURE,
         "canonical_body": bodies["increment"], "provided_contract": local("provided")},
    ]
    if config["second_body"] != 1:
        operations.append({"op": "put_function", "id": "changed", "signature": SIGNATURE,
                           "canonical_body": bodies["changed_increment"], "provided_contract": local("provided")})
    initial = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "providers", operations))
    ids = initial["identities"]
    values = {
        "first_provider": ids["provider"],
        "second_provider": ids.get("changed", ids["provider"]),
        "first_required": ids["required_first"],
        "second_required": ids["required_second"],
    }
    body = bodies["caller"]
    for key, value in values.items():
        body = body.replace("{{" + key + "}}", value)
    edits = [
        {"op": "put_function", "id": "caller", "signature": SIGNATURE,
         "canonical_body": body, "provided_contract": ids["caller_contract"]},
        {"op": "put_interface", "id": "api", "name": "twice", "public_contract": ids["public_contract"]},
        {"op": "bind", "interface": local("api"), "implementation": local("caller"),
         "expected_implementation": None},
        {"op": "put_export", "interface": local("api"),
         "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_two_sites"}},
    ]
    completed = client.call("apply_change_set", apply_request(workspace["workspace_id"], initial["revision"],
                                                              "caller", edits))
    return completed, body


def decode_contract(tables, key):
    rows = [row for row in tables["contract_rules"].values() if row["contractHash"] == key]
    need(key in tables["contracts"] and len(rows) == 2 and {row["kind"] for row in rows} == {"requires", "ensures"},
         "contract must have one interval and one outcome clause")
    parts = {row["kind"]: row["predicate"]["expression"] for row in rows}
    bounds = re.fullmatch(r"(\d+) <= n <= (\d+)", parts["requires"])
    bumps = [re.fullmatch(r"result == n \+ (\d+)", term) for term in parts["ensures"].split(" or ")]
    need(bounds is not None and all(bumps), f"contract is outside exact decoder profile: {parts}")
    lo, hi = map(int, bounds.groups())
    steps = [int(term[1]) for term in bumps]
    need(0 <= lo <= hi <= 4 and steps in ([1], [2], [3], [1, 2]), "contract exceeds declared bounded profile")
    return {"hash": key, "lo": lo, "hi": hi, "bumps": steps, "rules": rows}


def decode(spg, implementation, interface_hash, expected_body):
    """Decode only the exact resolved I64 body syntax and public interface binding."""
    tables = spg["tables"]
    manifest = spg["manifest"]
    need(manifest["language_version"] == EDITION and not manifest["dependencies"],
         "unsupported language or dependency")
    functions = tables["functions"]
    caller = functions[implementation]
    body = caller["canonicalBody"]
    need(body == expected_body and body.isascii(), "stored body does not match exact resolved ASCII input")
    matched = CALLER.fullmatch(body)
    need(matched is not None, "unrecognized modular caller body")
    signatures = tables["function_signatures"]
    need(signatures[caller["functionSignatureHash"]]["functionSignatureContent"] == SIGNATURE,
         "unsupported I64 caller signature")
    binding, = tables["bindings"].values()
    need(binding["interfaceHash"] == interface_hash and binding["implHash"] == implementation,
         "unresolved interface binding")
    public = tables["interfaces"][interface_hash]["publicContractHash"]
    sites = []
    for site, argument in zip(SITES, ("n", "a")):
        callee_hash, required, value = re.fullmatch(CALL, matched[site]).groups()
        need(value == argument, "caller value flow differs from ordered I64 profile")
        callee = functions[callee_hash]
        provider_source = callee["canonicalBody"]
        add = re.fullmatch(r"\{ return n \+ ([12]); \}", provider_source)
        need(add is not None and
             signatures[callee["functionSignatureHash"]]["functionSignatureContent"] == SIGNATURE,
             "unsupported provider body or type")
        sites.append({"site": site, "source_bytes": list(matched.span(site)), "input": value, "type": "I64",
                      "provider": callee_hash, "body": provider_source, "delta": int(add[1]),
                      "provided": decode_contract(tables, callee["providedContractHash"]),
                      "required": decode_contract(tables, required)})
    edges = {(row["callee"], row["required_contract_hash"]) for row in spg["call_graph"]["edges"]
             if row["caller"] == implementation}
    need(edges == {(row["provider"], row["required"]["hash"]) for row in sites} and len(edges) == 2,
         "independent source offsets disagree with exact SPG call edge pins")
    return {"schema": "research-vir-two-pinned-calls/1", "edition": EDITION, "target": "linux-x86_64",
            "implementation": implementation, "interface": interface_hash, "source": body, "sites": sites,
            "caller": decode_contract(tables, caller["providedContractHash"]),
            "public": decode_contract(tables, public), "binding": binding}


def oracle(case):
    """Use preregistered independent witness tables, without reading any emitted rules."""
    failures = {
        "reference": {},
        "tight_second": {"second_precondition": [[2, 3]]},
        "wide_first": {"second_precondition": [[2, 4]], "caller_outcome": [[0, 2, 3], [1, 3, 4]]},
        "changed_provider": {"second_provider_body": [[n, n + 2] for n in range(5)]},
        "changed_public": {"public_outcome": [[n, n + 2] for n in range(3)]},
    }
    return [{"role": role, "witnesses": failures[case].get(role, [])} for role in ROLES]


def legacy(client, checked, vir, case, scratch, captured):
    from mcp_e2e import read_object, scope

    verified = client.call("verify_workspace", scope(checked))
    report = verified["report"]["report"]
    accepted = case == "reference"
    expected = "VERIFIED" if accepted else "REJECTED"
    permitted = {"UNKNOWN", "REJECTED"} if case == "wide_first" else {expected}
    need(verified["report"]["ok"] == accepted and report["status"] in permitted,
         f"{case}: unexpected legacy report: {verified}")
    expected_calls = {(site["provider"], site["required"]["hash"]) for site in vir["sites"]}
    calls = {(row["callee_impl_hash"], row["required_contract_hash"]) for row in report["calls"]
             if row["caller_impl_hash"] == vir["implementation"]}
    need(calls == expected_calls, f"{case}: legacy report did not bind both call requirements")
    body_hash = report["boogie_source_sha256"]
    artifact = scratch / f"{body_hash}.bpl"
    need(digest(artifact) == body_hash, "exact backend capture differs")
    wire = artifact.read_text()
    roles = []
    for row in report["checks"]:
        aliases = report["identities"][row["function"]]
        for key in ("body_procedure", "refinement_procedure"):
            need(f"procedure {row[key]}(" in wire, f"{case}: missing exact submitted procedure {row[key]}")
        fields = ("function", "body_procedure", "body", "refinement_procedure", "refinement",
                  "body_counterexamples", "refinement_counterexamples")
        roles.append({key: row[key] for key in fields if key in row} | {"identity": aliases})
    if captured is not None:
        (captured / f"{case}.bpl").write_bytes(artifact.read_bytes())
    attempts = []
    for run in verified["run_ids"]:
        scope_uri = f"llmlang://workspace/{checked['workspace_id']}/object"
        row = read_object(client, f"{scope_uri}/verification_runs/{run}")["row"]
        obligation = read_object(client, f"{scope_uri}/verification_obligations/{row['obligation_hash']}")["row"]
        attempts.append({"status": row["status"], "obligation": obligation, "toolchain": row["toolchain_digest"]})
    attempts.sort(key=lambda item: item["obligation"]["obligation_hash"])
    call_attempts = {(item["obligation"]["callee_impl_hash"], item["obligation"]["caller_required_contract_hash"])
                     : item["status"] for item in attempts
                     if item["obligation"]["kind"] == "call_compatibility" and
                     item["obligation"]["caller_impl_hash"] == vir["implementation"]}
    need(call_attempts.keys() == expected_calls, f"{case}: recorded attempts omitted an exact edge")
    confirmed_calls = [witness for row in roles for witness in row.get("body_counterexamples", [])
                       if witness["kind"] == "callee-precondition" and witness["status"] == "confirmed-source"]
    if case == "tight_second":
        second = vir["sites"][1]
        need(call_attempts[(second["provider"], second["required"]["hash"])] == "REJECTED" and
             len(confirmed_calls) == 1 and confirmed_calls[0]["arguments"] == {"n": 2} and
             confirmed_calls[0]["invalid_call"]["arguments"] == {"n": 3},
             f"tight second pin did not report the exact real failing occurrence: {confirmed_calls}")
    if case == "wide_first":
        need(not confirmed_calls, f"abstract-only precondition witness was upgraded: {confirmed_calls}")
    commit = client.call("commit_workspace", scope(checked), succeeds=accepted)
    observed = None
    if accepted:
        published = client.call("inspect_spg", {"snapshot_id": commit["snapshot_id"]})
        need(published["tables"]["functions"][vir["implementation"]]["canonicalBody"] == vir["source"],
             "committed caller does not match the decoded VIR subject")
        built = client.call("build_package", {"snapshot_id": commit["snapshot_id"], "target": "linux-x86_64",
                                              "artifact_kind": "c_shared", "optimize": True})
        library_path = Path(built["artifact"])
        library = ctypes.CDLL(str(library_path))
        function = library.llmlang_c_two_sites
        function.argtypes = [ctypes.c_int64]
        function.restype = ctypes.c_int64
        native_table = [[n, function(n)] for n in range(3)]
        need(native_table == [[0, 2], [1, 3], [2, 4]], "native observation differs from preregistered table")
        observed = {"snapshot": commit["snapshot_id"], "artifact_sha256": digest(library_path), "values": native_table}
    else:
        need(commit["code"] == "VerificationFailed", f"{case}: strong claim published")
    return {"status": report["status"], "accepted": accepted, "wire_sha256": body_hash, "native": observed,
            "procedures": sorted(roles, key=lambda item: item["function"]), "attempts": attempts,
            "failures": verified.get("failures", [])}


def lean_value(item):
    if isinstance(item, int):
        return f"({item})"
    return "[" + ", ".join(lean_value(value) for value in item) + "]"


def lean_contract(contract):
    return f"⟨{contract['lo']}, {contract['hi']}, {lean_value(contract['bumps'])}⟩"


def lean_run(lean, run_root, cases):
    """Emit the actual roster and kernel-check equality to independent finite evidence."""
    chunks = [(HERE / "Modular.lean").read_text(), "open Lean Modular\n"]
    for name, case in cases.items():
        vir = case["vir"]
        parts = [f"⟨{site['delta']}, {lean_contract(site['provided'])}, {lean_contract(site['required'])}⟩"
                 for site in vir["sites"]]
        parts += [lean_contract(vir["caller"]), lean_contract(vir["public"])]
        declaration = ", ".join(parts)
        chunks.append(f"def {name} : Program := ⟨{declaration}⟩")
        expected = ", ".join(f"⟨{json.dumps(row['role'])}, {lean_value(row['witnesses'])}⟩"
                             for row in oracle(name))
        chunks += [f"theorem checked_{name} : emit {name} = [{expected}] := by decide",
                   f"#print axioms checked_{name}", f"#eval IO.println (toJson (emit {name})).compress"]
    module = run_root / "Replay.lean"
    module.write_text("\n".join(chunks) + "\n")
    result = subprocess.run([lean, module], cwd=run_root, text=True, capture_output=True, timeout=30, check=True)
    lines = result.stdout.splitlines()
    axioms = [line for line in lines if line.startswith("'checked_")]
    observed = [json.loads(line) for line in lines if line.startswith("[")]
    need(len(observed) == len(axioms) == len(cases) and not result.stderr, f"unexpected Lean output: {result}")
    need(all(line.endswith("[propext, Classical.choice, Quot.sound]") for line in axioms),
         f"unexpected Lean proof assumptions: {axioms}")
    for (name, case), rows in zip(cases.items(), observed):
        need(rows == oracle(name), "Lean emitter diverges from independent finite oracle")
        case["obligations"] = rows
        case["evidence"] = {"subject": identity(case["vir"]), "obligations": rows}
    return {"axiom_audit": axioms, "generated_module_sha256": digest(module)}


def admission_controls(cases):
    """Reject omissions and stale identities before any detached reuse."""
    def accept(bundle, current):
        return (bundle["subject"] == identity(current["vir"]) and
                [row["role"] for row in bundle["obligations"]] == list(ROLES) and
                bundle["obligations"] == current["obligations"])

    baseline = cases["reference"]
    good = baseline["evidence"]
    need(accept(good, baseline), "exact fresh bundle rejected")
    missing = deepcopy(good)
    missing["obligations"] = [row for row in missing["obligations"] if row["role"] != "second_precondition"]
    need(not accept(missing, baseline), "incomplete roster admitted")
    result = {"missing_second_precondition": "refused"}
    for name, case in cases.items():
        if name == "reference":
            continue
        need(not accept(good, case), f"{name}: stale bundle admitted")
        # Even replacing the subject digest does not authorize another role roster.
        rebound = {**good, "subject": identity(case["vir"])}
        need(not accept(rebound, case), f"{name}: rehashed stale role values admitted")
        result[name] = "stale and relabeled bundle refused"
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for label in ("checkout", "server", "lean"):
        parser.add_argument(label, type=lambda value: Path(value).resolve(strict=True))
    parser.add_argument("--captured", type=Path)
    args = parser.parse_args()
    root = args.checkout
    need(not subprocess.check_output(["git", "-C", root, "diff", "--name-only", BASELINE, "--", *PINS]),
         "selected maintained sources differ")
    build_inputs = ("draft/src/server", "draft/src/library", "draft/build/server/Cargo.toml", "draft/build/server/Cargo.lock")
    need(digest(args.server) == SERVER_SHA256 and not subprocess.check_output(
        ["git", "-C", root, "diff", "--name-only", SERVER_SOURCE, BASELINE, "--", *build_inputs]),
        "prepared server or checked build inputs differ")
    if args.captured is not None:
        args.captured.mkdir()
    plan = json.loads((HERE / "preregister.json").read_bytes())
    bodies = {path.name.split(".")[0]: json.loads(path.read_bytes())["canonicalBody"]
              for path in HERE.glob("*.body.json")}
    tools = {"server": args.server, "lean": args.lean, "boogie": Path(os.environ["BOOGIE"]), "z3": Path(os.environ["Z3"])}
    sys.path.insert(0, str(root / SUITE))
    from mcp_e2e import server, shutdown_suite_daemons

    cases = {}
    with TemporaryDirectory(prefix="llmlang-two-modular-sites-") as folder:
        scratch = Path(folder)
        try:
            with patch.dict(os.environ, {"BOOGIE": str(root / CAPTURE), "LLMLANG_REAL_BOOGIE": str(tools["boogie"]),
                                         "LLMLANG_BPL_CAPTURE": folder, "TMPDIR": folder}):
                with server(args.server, scratch / "catalog") as client:
                    for name, config in plan["cases"].items():
                        checked, body = author(client, name, config, bodies)
                        spg = client.call("inspect_spg", {"workspace_id": checked["workspace_id"]})
                        ids = checked["identities"]
                        vir = decode(spg, ids["caller"], ids["api"], body)
                        cases[name] = {"vir": vir, "legacy": legacy(client, checked, vir, name, scratch, args.captured)}
            detached = lean_run(args.lean, scratch, cases)
            controls = admission_controls(cases)
            sampled = sum(file.stat().st_size for file in scratch.rglob("*") if file.is_file())
        finally:
            shutdown_suite_daemons()
    print(json.dumps({"baseline": BASELINE, "cases": cases, "detached": detached, "controls": controls,
                      "sources": {path: digest(root / path) for path in PINS},
                      "tools": {name: digest(path) for name, path in tools.items()},
                      "sampled_scratch_bytes": sampled, "python": platform.python_version(),
                      "hash_seed": os.environ.get("PYTHONHASHSEED"), "model_sha256": digest(HERE / "Modular.lean")},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
