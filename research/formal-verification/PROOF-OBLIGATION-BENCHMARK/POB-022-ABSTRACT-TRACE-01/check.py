"""Observe synthetic paired trace fields through ordinary verification and native calls."""

import argparse
import ctypes
from hashlib import file_digest, sha256
from itertools import product
import json
import os
from pathlib import Path
import platform
import re
import runpy
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PLAN = HERE / "protocol.json"
CONFIG = json.loads(PLAN.read_bytes())
BODY_PATH = HERE / "bodies.json"
BODIES = {name: row["canonicalBody"] for name, row in json.loads(BODY_PATH.read_bytes()).items()}
SUITE = "draft/build/server/tests"
BENCH = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK"
CAPTURE = "research/formal-verification/RT-33/SCALAR-BACKEND-CORRESPONDENCE-01/capture-boogie.sh"
CASES = {"reference": ("reference", "exact", "full"), "alternative": ("alternative", "exact", "full"),
         "mutation": ("mutation", "truthful", "full"), "weak_pin": ("reference", "wide", "full"),
         "public_only": ("mutation", "truthful", "value")}
PINS = {"server": "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9",
        "boogie": "d5c8bb87daac2646d29af778b689841838f657c6880b56dd0b79cc28265bdd82",
        "z3": "c28f5598836fe6312ed4b25a98525fb58e2800d4c4f8117a1daeb04e6327686c",
        "rustc": "f8d033fd72e878ec60493788c8bffec2e6c154dcab6f0cb4c145af8ada26a7ed"}
ID = r"[0-9a-f]{64}"
CALLER = re.compile(r'\{ let left = (?P<first>call\("(?P<provider>' + ID + r')", "(?P<required>' + ID
                    + r')", p, x\)); let right = (?P<second>call\("(?P=provider)", "(?P=required)", p, y\));'
                    r' return 16 \* left \+ right; \}')


def digest(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def require(names, ensure):
    return [{"kind": "requires", "predicate": f"0 <= {name} <= 1"} for name in names] + [
        {"kind": "ensures", "predicate": ensure},
    ]


def claims(variant, mode, pair_claim):
    provider = "result == 4 * p + 2 + s" if variant == "mutation" else "result == 4 * p + 2"
    if mode == "wide":
        required = "result == 4 * p + 2 or result == 4 * p + 3"
    else:
        required = provider
    result = "result == 68 * p + 34"
    if pair_claim == "value":
        result = " or ".join(f"result == 68 * p + {tag}" for tag in (34, 35, 50, 51))
    return {"provider_contract": require("ps", provider), "required": require("ps", required),
            "pair_contract": require("pxy", result)}


def contract(name, rules):
    return {"op": "put_contract", "id": name, "rules": rules}


def author(client, name, variant, mode, pair_claim):
    from mcp_e2e import apply_request, local

    package = client.call("create_package", {"name": "pob022_" + name, "language_version": "2.5.8.1.1"})
    expected = claims(variant, mode, pair_claim)
    operations = [{"op": "set_version", "version": "1", "expected_version": None},
                  *(contract(label, rules) for label, rules in expected.items()),
                  {"op": "put_function", "id": "provider", "signature": "(p: I64, s: I64) -> I64",
                   "canonical_body": BODIES[variant], "provided_contract": local("provider_contract")}]
    initial = client.call("apply_change_set", apply_request(package["workspace_id"], 0, "provider", operations))
    pins = initial["identities"]
    pair = BODIES["pair"].replace("{{provider}}", pins["provider"]).replace("{{required}}", pins["required"])
    operations = [
        {"op": "put_function", "id": "pair", "signature": "(p: I64, x: I64, y: I64) -> I64",
         "canonical_body": pair, "provided_contract": pins["pair_contract"]},
        {"op": "put_interface", "id": "api", "name": "pair", "public_contract": pins["pair_contract"]},
        {"op": "bind", "interface": local("api"), "implementation": local("pair"), "expected_implementation": None},
        {"op": "put_export", "interface": local("api"), "declaration": {"abi": "linux-x86_64-sysv",
                                                                       "symbol": "llmlang_c_pob022_pair"}},
    ]
    changed = client.call("apply_change_set", apply_request(package["workspace_id"], initial["revision"], "pair", operations))
    return changed, pins | changed["identities"], expected, pair


def inspect(client, address, ids, contracts, variant, pair):
    """Bind the exact repeated calls, types, selected source and approved declaration."""
    result = client.call("inspect_spg", address)
    tables = result["tables"]
    provider, caller = (tables["functions"][ids[name]] for name in ("provider", "pair"))
    assert provider["canonicalBody"] == BODIES[variant] and caller["canonicalBody"] == pair
    assert provider["providedContractHash"] == ids["provider_contract"]
    assert caller["providedContractHash"] == ids["pair_contract"] == tables["interfaces"][ids["api"]]["publicContractHash"]
    binding, = tables["bindings"].values()
    assert binding["interfaceHash"] == ids["api"] and binding["implHash"] == ids["pair"]
    for name, predicates in contracts.items():
        stored = sorted((row["kind"], row["predicate"]["expression"]) for row in tables["contract_rules"].values()
                        if row["contractHash"] == ids[name])
        assert stored == sorted((rule["kind"], rule["predicate"]) for rule in predicates)
    positions = CALLER.fullmatch(pair)
    assert positions and positions["provider"] == ids["provider"] and positions["required"] == ids["required"]
    edges = [row for row in result["call_graph"]["edges"] if row["caller"] == ids["pair"]]
    assert {(edge["callee"], edge["required_contract_hash"]) for edge in edges} == {(ids["provider"], ids["required"])}
    signatures = [tables["function_signatures"][row["functionSignatureHash"]]["functionSignatureContent"]
                  for row in (provider, caller)]
    assert signatures == ["(p: I64, s: I64) -> I64", "(p: I64, x: I64, y: I64) -> I64"]
    return {"ids": ids, "caller_body": pair, "provider_body": provider["canonicalBody"], "edges": edges,
            "signatures": signatures, "predicates": contracts,
            "call_spans": [positions.span(site) for site in ("first", "second")]}


def oracle(variant, source_oracle):
    """Compare independent synthetic observation pairs with the archived bounded verdict."""
    finite = {tuple(values): verdict for values, verdict in source_oracle["trace_isolation"](variant)}
    results = []
    for p, x, y in product((0, 1), repeat=3):
        left, right = (p, 2 + x), (p, 2 + y)
        if variant != "mutation":
            left = right = (p, 2)
        equal = left == right
        full = equal and left == (p, 2)
        assert finite[p, x, y] == full
        results.append({"input": (p, x, y), "left": left, "right": right, "full": full, "equal": equal,
                        "packed": 16 * (4 * left[0] + left[1]) + (4 * right[0] + right[1])})
    return results


def native(client, snapshot, expected):
    modes = {}
    for name, optimize in (("O0", False), ("O3", True)):
        build = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64",
                                              "artifact_kind": "c_shared", "optimize": optimize})
        path = Path(build["artifact"])
        try:
            assert build["verification_status"] == "unchecked"
            library = ctypes.CDLL(str(path))
            routine = library.llmlang_c_pob022_pair
            routine.argtypes, routine.restype = (ctypes.c_int64,) * 3, ctypes.c_int64
            rows = []
            for row in expected:
                value = routine(*row["input"])
                assert value == row["packed"], (name, row, value)
                rows.append([*row["input"], value])
            modes[name] = {"elf_sha256": digest(path), "elf_bytes": path.stat().st_size, "status": build["verification_status"],
                           "header_sha256": digest(Path(build["header"])), "rows": rows}
        finally:
            path.unlink()
    return modes


def measure(client, wire, source_oracle):
    from mcp_e2e import read_object, scope

    cases = {}
    for name, (variant, mode, pair_claim) in CASES.items():
        changed, ids, predicates, pair = author(client, name, variant, mode, pair_claim)
        subject = inspect(client, {"workspace_id": changed["workspace_id"]}, ids, predicates, variant, pair)
        expected = oracle(variant, source_oracle)
        request = scope(changed)
        preview = client.call("verify_workspace", request)
        report = preview["report"]["report"]
        accepted = name in ("reference", "alternative", "public_only")
        permissible = {"UNKNOWN", "REJECTED"} if name == "weak_pin" else {("VERIFIED" if accepted else "REJECTED")}
        assert preview["report"]["ok"] == accepted and report["status"] in permissible, report
        caller, = [row for row in report["checks"] if report["identities"][row["function"]]["implementation_hash"] == ids["pair"]]
        assert caller["refinement"] == "verified" and caller["body"] == ("verified" if accepted else "error"), caller
        assert digest(wire / (report["boogie_source_sha256"] + ".bpl")) == report["boogie_source_sha256"]
        uri = f"llmlang://workspace/{request['workspace_id']}/object"
        runs = []
        for run_id in preview["run_ids"]:
            row = read_object(client, f"{uri}/verification_runs/{run_id}")["row"]
            obligation = read_object(client, f"{uri}/verification_obligations/{row['obligation_hash']}")["row"]
            runs.append({"status": row["status"], "obligation": obligation})
        runs.sort(key=lambda row: row["obligation"]["obligation_hash"])
        links = [row for row in runs if row["obligation"]["kind"] == "call_compatibility"]
        allowed = {"VERIFIED"} if accepted else {"UNKNOWN", "VERIFIED"}
        assert len(links) == 1 and links[0]["status"] in allowed, (name, links)
        assert links[0]["obligation"]["callee_impl_hash"] == ids["provider"]
        assert links[0]["obligation"]["caller_required_contract_hash"] == ids["required"]
        witnesses = [item for item in caller.get("body_counterexamples", []) if item["status"] == "confirmed-source"]
        assert bool(witnesses) == (name == "mutation"), caller
        for witness in witnesses:
            match, = [row for row in expected if row["input"] == tuple(witness["arguments"][key] for key in "pxy")]
            assert not match["full"] and match["packed"] == witness["observed_outcome"]["value"]
        final = client.call("commit_workspace", request, succeeds=accepted)
        gate = "published" if accepted else final["code"]
        assert gate == ("published" if accepted else "VerificationFailed")
        observations = None
        if accepted:
            stored = inspect(client, {"snapshot_id": final["snapshot_id"]}, ids, predicates, variant, pair)
            assert subject == stored
            observations = native(client, final["snapshot_id"], expected)
        cases[name] = {"subject": subject, "proof": report, "runs": runs, "gate": gate,
                       "oracle": expected, "native": observations}
    assert cases["reference"]["subject"]["ids"]["provider"] == cases["weak_pin"]["subject"]["ids"]["provider"]
    assert cases["mutation"]["subject"]["caller_body"] == cases["public_only"]["subject"]["caller_body"]
    return cases


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for label in ("checkout", "server", "boogie", "z3", "wire"):
        parser.add_argument(label, type=lambda raw: Path(raw).resolve())
    args = parser.parse_args()
    root = args.checkout
    rustc = Path(shutil.which(os.environ.get("RUSTC", "rustc"))).resolve(strict=True)
    tools = {name: digest(rustc if name == "rustc" else getattr(args, name)) for name in PINS}
    assert tools == PINS, tools
    paths = (CAPTURE, f"{BENCH}/cases/POB-022.json", f"{BENCH}/extended_oracles.py", f"{SUITE}/mcp_e2e.py",
             f"{SUITE}/mcp_test_daemon.py", "draft/build/server/mcp_client.py", "draft/src/server/boogie_lower.rs",
             "draft/src/server/verification_runs.rs")
    sources = {}
    for path in paths:
        original = subprocess.check_output(["git", "-C", root, "show", f'{CONFIG["baseline"]}:{path}'])
        assert original == (root / path).read_bytes()
        sources[path] = sha256(original).hexdigest()
    assert not subprocess.check_output(["git", "-C", root, "diff", "--name-only", CONFIG["server_source"],
                                       CONFIG["baseline"], "--", "draft/src/server", "draft/src/library",
                                       "draft/build/server/Cargo.lock"])
    sys.path.insert(0, str(root / SUITE))
    from mcp_e2e import server, shutdown_suite_daemons

    model = runpy.run_path(str(root / BENCH / "extended_oracles.py"))
    args.wire.mkdir()
    environment = {"BOOGIE": str(root / CAPTURE), "LLMLANG_REAL_BOOGIE": str(args.boogie),
                   "LLMLANG_BPL_CAPTURE": str(args.wire), "Z3": str(args.z3), "LC_ALL": "C", "RUSTC": str(rustc)}
    with TemporaryDirectory(prefix="llmlang-pob022-") as scratch:
        try:
            with patch.dict(os.environ, environment), server(args.server, Path(scratch) / "catalog") as client:
                measured = measure(client, args.wire, model)
        finally:
            shutdown_suite_daemons()
    print(json.dumps({"baseline": CONFIG["baseline"], "tools": tools, "sources": sources,
                      "python": platform.python_version(), "system": [platform.release(), platform.machine()],
                      "runner_sha256": digest(Path(__file__)), "protocol_sha256": digest(PLAN),
                      "bodies_sha256": digest(BODY_PATH), "profiles": measured}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
