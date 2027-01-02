"""Preflight the first three public pricing tasks through the real Toolchain."""

import argparse
import ctypes as c
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import platform
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
TESTS = ROOT / "draft/build/server/tests"
sys.path.insert(0, str(TESTS))
from mcp_e2e import apply_request, local, scope, server, shutdown_suite_daemons

TARGET = "linux-x86_64"
PARAMETERS = "(u: I64, q: I64) -> I64"
DOMAIN = ("0 <= u <= 2000", "1 <= q <= 20")
EXACT = ("result == u * q",)
DISCOUNT = ("u * q >= 1000 or result == u * q",
            "u * q < 1000 or result == u * q - 100")
REBATE = ("gross >= 1000 or result == 0", "gross < 1000 or result == 100")
MODULES = {
    "T01": ("reference", "plus_one", "narrow_domain"),
    "T02": ("reference", "strict_cutoff"),
    "T03": ("reference", "unused_helper", "wrong_argument"),
}


def contract(label, requires, ensures):
    """Describe explicit domain and exact possible outcomes for one body."""
    return {"op": "put_contract", "id": label, "rules": [
        {"kind": kind, "predicate": clause} for kind, clauses in (("requires", requires), ("ensures", ensures))
        for clause in clauses
    ]}


def function(label, signature, source, goal, exported=False):
    """Author a typed body with an optional independent C ABI observation."""
    operations = [{"op": "put_function", "id": label, "signature": signature,
                   "canonical_body": source, "provided_contract": goal}]
    if exported:
        iface = local(f"{label}_api")
        operations.extend([
            {"op": "put_interface", "id": f"{label}_api", "name": label, "public_contract": goal},
            {"op": "bind", "interface": iface, "implementation": local(label), "expected_implementation": None},
            {"op": "put_export", "interface": iface,
             "declaration": {"abi": "linux-x86_64-sysv", "symbol": f"llmlang_c_{label}"}},
        ])
    return operations


def expected(task, u, q):
    """Compute the independent business rule over the full public rectangle."""
    gross = u * q
    if task != "T01" and gross >= 1000:
        return gross - 100
    return gross


def author(client, task, case):
    """Build a standalone reference or one public seeded discriminator."""
    workspace = client.call("create_package", {"name": f"{task.lower()}_{case}", "language_version": "2.5.8.1.1"})
    quote_body = "{ return u * q; }"
    invariants = EXACT if task == "T01" else DISCOUNT
    precondition = ("0 <= u <= 2000", "1 <= q < 20") if case == "narrow_domain" else DOMAIN
    operations = [{"op": "set_version", "version": "1", "expected_version": None},
                  contract("quote_contract", precondition, invariants)]
    helper_keys = None
    if task != "T01":
        comp = ">" if case == "strict_cutoff" else ">="
        quote_body = f"{{ let gross = u * q; if gross {comp} 1000 {{ return gross - 100; }} return gross; }}"
    if case == "plus_one":
        quote_body = "{ return u * q + 1; }"
    if task == "T03":
        operations.extend([
            contract("rebate_contract", ["0 <= gross <= 40000"], REBATE),
            *function("rebate", "(gross: I64) -> I64", "{ if gross >= 1000 { return 100; } return 0; }",
                      local("rebate_contract")),
        ])
        helper = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "helper", operations))
        workspace = helper
        helper_keys = helper["identities"]
        operations = []
        if case != "unused_helper":
            arg = "u" if case == "wrong_argument" else "gross"
            quote_body = (f'{{ let gross = u * q; return gross - '
                          f'call("{helper_keys["rebate"]}", "{helper_keys["rebate_contract"]}", {arg}); }}')
    goal = (helper_keys["quote_contract"] if helper_keys else local("quote_contract"))
    operations.extend(function("quote", PARAMETERS, quote_body, goal, exported=True))
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], workspace["revision"],
                                                           "quote", operations))
    return edited, helper_keys, quote_body


def inspect_native(client, publication, task):
    """Exhaustively observe every admitted public quote at the actual C ABI."""
    output = client.call("build_package", {
        "snapshot_id": publication["snapshot_id"], "target": TARGET, "artifact_kind": "c_shared", "optimize": False,
    })
    library = c.CDLL(output["artifact"])
    quote = library.llmlang_c_quote
    quote.argtypes, quote.restype = (c.c_int64, c.c_int64), c.c_int64
    n = 0
    for u, q in product(range(2001), range(1, 21)):
        observed = quote(u, q)
        assert observed == expected(task, u, q), (task, u, q, observed)
        n += 1
    return n


def helper_probe(client, edit, keys):
    """Publish a separate verification-only test adapter around the exact private helper."""
    probe_body = f'{{ return call("{keys["rebate"]}", "{keys["rebate_contract"]}", gross); }}'
    extended = client.call("apply_change_set", apply_request(edit["workspace_id"], edit["revision"], "test-probe",
        function("test_probe", "(gross: I64) -> I64", probe_body, keys["rebate_contract"], exported=True)))
    published = client.call("commit_workspace", scope(extended))
    output = client.call("build_package", {"snapshot_id": published["snapshot_id"], "target": TARGET,
                                           "artifact_kind": "c_shared", "optimize": False})
    library = c.CDLL(output["artifact"])
    test = library.llmlang_c_test_probe
    test.argtypes, test.restype = (c.c_int64,), c.c_int64
    for gross in range(40001):
        assert test(gross) == (100 if gross >= 1000 else 0), gross
    return 40001


def one(client, task, case):
    """Keep contract conformance and independent scope evidence separate."""
    edited, helper, body = author(client, task, case)
    reply = client.call("verify_workspace", scope(edited))
    proof = reply["report"]["report"]
    ok = reply["report"]["ok"]
    assert ok == (case in ("reference", "narrow_domain", "unused_helper")), (task, case, proof)
    result = {"case": case, "status": proof["status"], "canonical_body": body,
              "identities": edited["identities"], "quote_results_checked": 0}
    if not ok:
        assert proof["status"] == "REJECTED", (task, case, proof)
        denied = client.call("commit_workspace", scope(edited), succeeds=False)
        assert denied["code"] == "VerificationFailed", denied
        witnesses = [row for check in proof["checks"] for row in check.get("body_counterexamples", [])
                     if row["status"] == "confirmed-source"]
        assert witnesses, proof
        result["witnesses"] = witnesses
        return result

    if case == "narrow_domain":
        assert proof["status"] == "VERIFIED"
        result["independent_domain_refusal"] = {"witness": {"u": 100, "q": 20}}
        return result
    if helper:
        links = [(row["caller_impl_hash"], row["callee_impl_hash"], row["required_contract_hash"])
                 for row in proof["calls"]]
        needed = (edited["identities"]["quote"], helper["rebate"], helper["rebate_contract"])
        if case == "unused_helper":
            assert not links
            result["independent_structure_refusal"] = True
        else:
            assert links == [needed], (links, needed)
            result["private_helper_pins"] = needed
            # Opening a new workspace below leaves the production-shaped publication intact.
            published = client.call("commit_workspace", scope(edited))
            result["quote_results_checked"] = inspect_native(client, published, task)
            separate = client.call("open_workspace", {"snapshot_id": published["snapshot_id"]})
            revised = client.call("apply_change_set", apply_request(separate["workspace_id"], separate["revision"],
                "test-version", [{"op": "set_version", "version": "test", "expected_version": separate["version"]}]))
            result["direct_helper_results_checked"] = helper_probe(client, revised, helper)
            return result
    saved = client.call("commit_workspace", scope(edited))
    result["quote_results_checked"] = inspect_native(client, saved, task)
    return result


def main():
    """Run bounded public reference and negative cases without any participant samples."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda arg: Path(arg).resolve(strict=True))
    options = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-pricing-pilot-") as tmp:
        try:
            with server(options.server, Path(tmp) / "state", timeout=160) as client:
                results = {task: [one(client, task, case) for case in cases] for task, cases in MODULES.items()}
        finally:
            shutdown_suite_daemons()
    print(json.dumps({"python": platform.python_version(),
                      "server_sha256": sha256(options.server.read_bytes()).hexdigest(),
                      "runner_sha256": sha256(Path(__file__).read_bytes()).hexdigest(),
                      "results": results}, indent=2))


if __name__ == "__main__":
    main()
