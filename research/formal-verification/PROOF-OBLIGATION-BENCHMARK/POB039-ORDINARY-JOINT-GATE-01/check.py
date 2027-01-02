"""Validate exact ordinary finite roster composition and the preserved false claims."""

import argparse
from collections import Counter
import ctypes
from hashlib import file_digest, sha256
from itertools import combinations, product
import json
import os
from pathlib import Path
from shutil import copy2
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
POB = Path("research/formal-verification/PROOF-OBLIGATION-BENCHMARK")
PRIOR = POB / "POB039-FINITE-JOINT-DISTRIBUTION-01"
CAPTURE = Path("research/formal-verification/RT-33/SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh")
BASE = "3db116db5686e213c15240465a4b10269ee97a28"
SOURCE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
SERVER = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
TESTS = Path("draft/build/server/tests")
INPUTS = ("a", "b", "c", "d")
SIGNATURE = "(a: I64, b: I64, c: I64, d: I64) -> I64"
PRECONDITION = " and ".join(f"0 <= {name} <= 3" for name in INPUTS)
BODIES = json.loads((HERE / "bodies.json").read_text())


def digest(path):
    """Fingerprint the exact file used by the corresponding tool or record."""
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def require_exact_inputs(root, server):
    """Pin historical evidence and the actual ordinary server/harness sources."""
    paths = [POB / "cases/POB-039.json", POB / "POB-039-FINITE-JOINT-DISTRIBUTION.md", CAPTURE,
             PRIOR / "raw-37.json", PRIOR / "raw-91.json", PRIOR / "Distribution.lean",
             Path("draft/src/server/boogie_verify.rs"), Path("draft/src/server/verification_runs.rs"),
             Path("draft/build/server/mcp_client.py"), TESTS / "mcp_e2e.py", TESTS / "mcp_test_daemon.py",
             Path("draft/adr/082-native-verification-ir-and-vcg.md")]
    sources = {}
    for path in paths:
        declared = subprocess.check_output(["git", "-C", root, "show", f"{BASE}:{path}"])
        assert (root / path).read_bytes() == declared
        sources[str(path)] = sha256(declared).hexdigest()
    case = json.loads((root / paths[0]).read_text())
    assert (case["id"], case["revision"]) == ("POB-039", 1)
    assert digest(server) == SERVER
    drift = subprocess.check_output(
        ["git", "-C", root, "diff", "--name-only", SOURCE, BASE, "--",
         "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"])
    assert not drift
    return sources


def conditional_count(total):
    """Specify required admitted count as a separate ordinary contract."""
    colls = list(combinations(INPUTS, 2))
    present = " and ".join(f"{a} != {b}" for a, b in colls)
    repeated = " or ".join(f"{a} == {b}" for a, b in colls)
    return f"(({present}) and result == {total}) or (({repeated}) and result == -1)"


POSITIVE = {
    "histogram": "4 <= result <= 2048",
    "joint_or": conditional_count(3),
    "joint_nonzero": conditional_count(3),
    "first_only": conditional_count(2),
    "marginals_only": "-1 <= result <= 4",
}


def expectation(roster):
    """Count exact integer masses independently of the native code structure."""
    pairs = [divmod(number, 2) for number in roster]
    counts = Counter(pairs)
    first = Counter(a for a, _ in pairs)
    second = Counter(b for _, b in pairs)
    joint = [counts[pair] for pair in product(range(2), repeat=2)]
    uniform = [first[x] for x in range(2)] == [2, 2] == [second[x] for x in range(2)]
    independent = all(4 * counts[a, b] == first[a] * second[b] for a, b in product(range(2), repeat=2))
    qualifies = uniform and independent
    success = sum(bool(a or b) for a, b in pairs)
    return {"joint": joint, "marginals": [[first[x] for x in range(2)], [second[x] for x in range(2)]],
            "uniform": uniform, "independent": independent, "admitted": qualifies, "or_count": success,
            "native": [sum(n * (8 ** place) for place, n in enumerate(joint)),
                       success if qualifies else -1, success if qualifies else -1,
                       first[1] if qualifies else -1, success if uniform else -1]}


HELPER_CLAIMS = {
    "weight": " or ".join(f"(n == {i} and result == {8 ** i})" for i in range(4)),
    "either_bit": "(n == 0 and result == 0) or (n != 0 and result == 1)",
    "nonzero": "(n == 0 and result == 0) or (n != 0 and result == 1)",
    "first_bit": "(n < 2 and result == 0) or (n >= 2 and result == 1)",
    "second_bit": "((n == 0 or n == 2) and result == 0) or ((n == 1 or n == 3) and result == 1)",
}


def operations(mcp, name, signature, body, precondition, claim, export):
    """Create ordinary exact implementation and public contract records."""
    contract, interface = f"{name}_contract", f"{name}_api"
    result = [
        {"op": "put_contract", "id": contract, "rules": [
            {"kind": "requires", "predicate": precondition}, {"kind": "ensures", "predicate": claim},
        ]},
        {"op": "put_function", "id": name, "signature": signature, "canonical_body": body,
         "provided_contract": mcp.local(contract)},
        {"op": "put_interface", "id": interface, "name": name, "public_contract": mcp.local(contract)},
        {"op": "bind", "interface": mcp.local(interface), "implementation": mcp.local(name),
         "expected_implementation": None},
    ]
    if export:
        result.append({"op": "put_export", "interface": mcp.local(interface),
                       "declaration": {"abi": "linux-x86_64-sysv", "symbol": f"llmlang_c_pob039_roster_{name}"}})
    return result


def edit(client, mcp, label, claims, exported):
    """Pin the fixed helpers before offering any exact composite source body."""
    workspace = client.call("create_package", {"name": f"pob039_{label}", "language_version": "2.5.8.1.1"})
    seed = [{"op": "set_version", "version": "1", "expected_version": None}]
    requested = {}
    for name, claim in HELPER_CLAIMS.items():
        body = BODIES[name]["canonicalBody"]
        requested[name] = ("0 <= n <= 3", claim, body)
        seed.extend(operations(mcp, name, "(n: I64) -> I64", body, "0 <= n <= 3", claim, False))
    request = mcp.apply_request(workspace["workspace_id"], workspace["revision"], "exact_helpers", seed)
    helpers = client.call("apply_change_set", request)
    pins = {f"{name}_{role}": helpers["identities"][
        name if role == "implementation" else f"{name}_contract"]
        for name in HELPER_CLAIMS for role in ("implementation", "contract")}
    subjects = []
    for name, claim in claims.items():
        body = BODIES[name]["canonicalBody"]
        for key, value in pins.items():
            body = body.replace("{" + key + "}", value)
        requested[name] = (PRECONDITION, claim, body)
        subjects.extend(operations(mcp, name, SIGNATURE, body, PRECONDITION, claim, exported))
    request = mcp.apply_request(helpers["workspace_id"], helpers["revision"], label, subjects)
    committed = client.call("apply_change_set", request)
    return committed, helpers["identities"] | committed["identities"], requested

def run_case(client, mcp, scratch, label, claims, publish):
    """Check exact SPG subjects and ordinary verifier diagnostics before commit."""
    workspace, identity, requested = edit(client, mcp, label, claims, publish)
    tables = client.call("inspect_spg", {"workspace_id": workspace["workspace_id"]})["tables"]
    setup = {}
    for name, (precondition, assertion, body) in requested.items():
        function = tables["functions"][identity[name]]
        public = tables["interfaces"][identity[f"{name}_api"]]
        required = identity[f"{name}_contract"]
        rules = {row["kind"]: row["predicate"]["expression"]
                 for row in tables["contract_rules"].values() if row["contractHash"] == required}
        bind, = [row for row in tables["bindings"].values() if row["interfaceHash"] == public["interfaceHash"]]
        assert function["canonicalBody"] == body
        assert function["providedContractHash"] == required == public["publicContractHash"]
        assert rules == {"requires": precondition, "ensures": assertion}
        assert bind["implHash"] == identity[name]
        setup[name] = {"function": function, "interface": public, "rules": rules, "binding": bind}
    request = mcp.scope(workspace)
    result = client.call("verify_workspace", request)
    report = result["report"]["report"]
    assert report["status"] == ("VERIFIED" if publish else "REJECTED"), report
    assert result["report"]["ok"] is publish
    boogie = scratch / f"{report['boogie_source_sha256']}.bpl"
    assert digest(boogie) == report["boogie_source_sha256"]
    captured = boogie.read_text()
    checks = {}
    for entry in report["checks"]:
        implementation = report["identities"][entry["function"]]["implementation_hash"]
        name, = [name for name in requested if identity[name] == implementation]
        observed = {key: entry[key] for key in ("body", "refinement", "body_procedure", "refinement_procedure")}
        assert all(f"procedure {entry[key]}(" in captured for key in ("body_procedure", "refinement_procedure"))
        if not publish and name in claims:
            observed["raw_counterexamples"] = entry.get("body_counterexamples", [])
            for witness in observed["raw_counterexamples"]:
                if witness["status"] == "confirmed-source":
                    coordinates = [witness["arguments"][argument] for argument in INPUTS]
                    actual = witness["observed_outcome"]["value"]
                    expected = expectation(coordinates)
                    should = expected["native"][3 if name == "first_only" else 4]
                    assert actual == should
                    if name == "first_only":
                        assert actual != (3 if expected["admitted"] else -1)
                    else:
                        assert actual in (2, 4)
                    observed["confirmed_counterexample"] = {"roster": coordinates, "observed": actual,
                                                             "joint": expected["joint"], "marginals": expected["marginals"]}
        checks[name] = observed
    assert checks.keys() == requested.keys()
    persisted = []
    root = f"llmlang://workspace/{workspace['workspace_id']}/object"
    for key in result["run_ids"]:
        row = mcp.read_object(client, f"{root}/verification_runs/{key}")["row"]
        obligation = mcp.read_object(client, f"{root}/verification_obligations/{row['obligation_hash']}")["row"]
        persisted.append({"status": row["status"], "obligation": obligation})
    persisted.sort(key=lambda row: row["obligation"]["obligation_hash"])
    for name in requested:
        roles = {row["obligation"]["kind"]: row["status"] for row in persisted
                 if row["obligation"]["caller_impl_hash"] == identity[name]
                 and row["obligation"]["kind"] in ("body_conformance", "public_refinement")}
        required_status = "REJECTED" if not publish and name in claims else "VERIFIED"
        assert roles == {"body_conformance": required_status, "public_refinement": "VERIFIED"}, (name, roles)
    commit = client.call("commit_workspace", request, succeeds=publish)
    if publish:
        published = client.call("inspect_spg", {"snapshot_id": commit["snapshot_id"]})["tables"]["functions"]
        assert all(published[identity[name]] == setup[name]["function"] for name in requested)
    else:
        assert commit["code"] == "VerificationFailed" and "snapshot_id" not in commit
    return commit, {"scope": setup, "checks": checks, "attempts": persisted, "status": report["status"],
                    "commit": "published" if publish else commit["code"],
                    "query_sha256": digest(boogie), "query_bytes": boogie.stat().st_size}


def evaluate(client, snapshot, scratch):
    """Run the entire Cartesian roster through uniquely loaded native libraries."""
    roster = list(product(range(4), repeat=4))
    expected = [expectation(row)["native"] for row in roster]
    runs = {}
    by_level = {}
    for label, opt in (("O0", False), ("O3", True)):
        output = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64",
                                               "optimize": opt, "artifact_kind": "c_shared"})
        assert output["snapshot_id"] == snapshot
        library = copy2(output["artifact"], scratch / f"probe-{label}.so")
        module = ctypes.CDLL(str(library))
        functions = []
        for name in POSITIVE:
            function = getattr(module, f"llmlang_c_pob039_roster_{name}")
            function.argtypes = [ctypes.c_int64] * 4
            function.restype = ctypes.c_int64
            functions.append(function)
        values = [[function(*item) for function in functions] for item in roster]
        assert values == expected
        by_level[label] = values
        runs[label] = {"archive": digest(Path(library)), "archive_bytes": Path(library).stat().st_size,
                       "optimize": opt, "artifact_kind": "c_shared", "snapshot": snapshot}
    return {"column_order": list(POSITIVE), "native": runs, "roster": [
        {"pairs": list(item), "observed_O0": zero, "observed_O3": three, "oracle": expectation(item)}
        for item, zero, three in zip(roster, by_level["O0"], by_level["O3"], strict=True)]}


def main():
    """Use two ordinary required commit controls and one exact accepted build cohort."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    parser.add_argument("--server", type=Path, required=True)
    args = parser.parse_args()
    root, server = args.checkout.resolve(), args.server.resolve()
    sources = require_exact_inputs(root, server)
    sys.path.insert(0, str(root / TESTS))
    import mcp_e2e as mcp
    executable_tools = {"boogie": Path(os.environ["BOOGIE"]), "z3": Path(os.environ["Z3"]), "server": server}
    with TemporaryDirectory(prefix="joint-gate-roster-") as folder:
        scratch = Path(folder)
        env = {"BOOGIE": str(root / CAPTURE), "LLMLANG_REAL_BOOGIE": str(executable_tools["boogie"]),
               "LLMLANG_BPL_CAPTURE": folder, "TMPDIR": folder}
        try:
            with patch.dict(os.environ, env), mcp.server(server, scratch / "catalog") as client:
                committed, admitted = run_case(client, mcp, scratch, "roster", POSITIVE, True)
                _, first = run_case(client, mcp, scratch, "false_first", {"first_only": conditional_count(3)}, False)
                _, marginal = run_case(client, mcp, scratch, "false_marginal", {
                    "marginals_only": "result == -1 or result == 3"}, False)
                rejected = {"first_only": first, "marginals_only": marginal}
                for name, record in rejected.items():
                    original = admitted["scope"][name]["function"]
                    candidate = record["scope"][name]["function"]
                    assert original["canonicalBody"] == candidate["canonicalBody"]
                    assert original["providedContractHash"] != candidate["providedContractHash"]
                native = evaluate(client, committed["snapshot_id"], scratch)
        finally:
            mcp.shutdown_suite_daemons()
    summary = {"experiment": "POB039-ORDINARY-JOINT-GATE-01", "baseline": BASE,
               "seed": os.environ.get("PYTHONHASHSEED"), "sources": sources, "python": sys.version.split()[0],
               "tool_sha256": {name: digest(path) for name, path in executable_tools.items()},
               "body_record_sha256": digest(HERE / "bodies.json"),
               "initial_body_record_sha256": digest(HERE / "bodies-initial.json"),
               "accepted": admitted, "rejected": rejected, **native}
    print(json.dumps(summary, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
