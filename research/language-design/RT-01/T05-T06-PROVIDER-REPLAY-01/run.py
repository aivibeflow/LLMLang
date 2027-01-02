"""Qualify public T05/T06 pricing dependencies through two unchanged consumers."""

import argparse
import ctypes
from hashlib import sha256
from itertools import product
import json
import os
from pathlib import Path
import platform
import re
import shutil
import struct
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
T04 = HERE.parent / "T04-NATIVE-QUALIFICATION-01/run.py"
sys.path.insert(0, str(T04.parent))
from run import EXACT, WEAK, helper_body, t04_mutations
from mcp_e2e import apply_request, local, read_object, scope, server, shutdown_suite_daemons

VERSION = "2.5.8.1.1"
REBATE_DOMAIN = "0 <= gross <= 40000"
QUOTE_DOMAIN = "0 <= unit <= 2000 and 1 <= quantity <= 20"
REBATE_SIGNATURE = "(gross: I64, member: Bool) -> I64"
QUOTE_SIGNATURE = "(unit: I64, quantity: I64, member: Bool) -> I64"
ALTERNATIVE = """{
    if member {
        if gross >= 3000 { return 250; }
        if gross < 1000 { return gross / 12; }
        if gross < 1212 { return 100; }
        return gross / 12;
    }
    if gross < 1000 { return 0; }
    return 100;
}"""
NAMES = {"base": "1", "equivalent": "2", "positive_gross": "3", "weaker": "4"}
CONSUMERS = {
    "checkout": ("quote", QUOTE_SIGNATURE, QUOTE_DOMAIN,
                 "{ let gross = unit * quantity; let rebate = pricing::rebate(gross, member); return gross - rebate; }"),
    "receipt": ("rebate_due", REBATE_SIGNATURE, REBATE_DOMAIN, "{ return pricing::rebate(gross, member); }"),
}


def change(client, work, label, operations, *, succeeds=True):
    """Use an exact workspace revision for staging each operation."""
    return client.call("apply_change_set", apply_request(work["workspace_id"], work["revision"], label, operations),
                       succeeds=succeeds)


def declaration(package, name, signature, body, pre, post):
    """Author an interface, its exact implementation, and a hosted C entry."""
    contract = local("contract")
    interface = local("interface")
    return [
        {"op": "put_contract", "id": "contract", "rules": [
            {"kind": "requires", "predicate": pre},
            *({"kind": "ensures", "predicate": rule} for rule in post),
        ]},
        {"op": "put_function", "id": "function", "signature": signature, "provided_contract": contract,
         "canonical_body": body},
        {"op": "put_interface", "id": "interface", "name": f"{package}.{name}", "public_contract": contract},
        {"op": "bind", "interface": interface, "implementation": local("function"), "expected_implementation": None},
        {"op": "put_export", "interface": interface,
         "declaration": {"abi": "linux-x86_64-sysv", "symbol": f"llmlang_c_{package}_{name}"}},
    ]


def edition(package_version, expected=None):
    """Use the exact package version selected for this candidate."""
    return {"op": "set_version", "version": package_version, "expected_version": expected}


def select(version, expected=None):
    """Pin pricing to one concrete dependency version."""
    return {"op": "pin_dependency", "name": "pricing", "version": version, "expected_version": expected}


def provider(client, name):
    """Publish a provider against the contract it actually exposes."""
    work = client.call("create_package", {"name": "pricing", "language_version": VERSION})
    body = ALTERNATIVE if name == "equivalent" else helper_body("reference")
    lower = "1 <= gross <= 40000" if name == "positive_gross" else REBATE_DOMAIN
    post = WEAK if name == "weaker" else EXACT
    edited = change(client, work, f"provider-{name}", [edition(NAMES[name]),
                    *declaration("pricing", "rebate", REBATE_SIGNATURE, body, lower, post)])
    published = client.call("commit_workspace", scope(edited))
    return published, edited["identities"]


def caller_post(package):
    """Translate the rebate relation into the checkout net or receipt result."""
    if package == "receipt":
        return EXACT
    substitutions = {"gross": "(unit * quantity)", "result": "(unit * quantity - result)"}
    return tuple(re.sub(r"\b(gross|result)\b", lambda item: substitutions[item[0]], rule) for rule in EXACT)


def pinned_body(body, pins):
    """Materialize the exact implementation and required contract selected for the call."""
    return body.replace("pricing::rebate(", f'call("{pins["function"]}", "{pins["contract"]}", ')


def consumer(client, package, pricing, pins=None, *, succeeds=True):
    """Stage the first version with a qualified or explicit cross-package call."""
    name, signature, pre, body = CONSUMERS[package]
    work = client.call("create_package", {"name": package, "language_version": VERSION})
    if pins is not None:
        body = pinned_body(body, pins)
    return change(client, work, f"create-{package}", [
        edition("1"), select(pricing),
        *declaration(package, name, signature, body, pre, caller_post(package)),
    ], succeeds=succeeds)


def observe(client, workspace):
    """Retain body and exact call proof facts without publication timestamps."""
    raw = client.call("verify_workspace", scope(workspace))["report"]["report"]
    return {key: raw[key] for key in ("status", "checks", "calls")}


def manifest(publication):
    """Return the exact published direct package-version selection."""
    return json.loads((Path(publication["package_path"]) / "manifest.json").read_text())


def commit(client, work, pricing):
    """Check the published manifest's actual direct dependency."""
    result = client.call("commit_workspace", scope(work))
    assert manifest(result)["dependencies"] == {"pricing": pricing}, result
    local_function, = json.loads((Path(result["package_path"]) / "functions.json").read_text())
    assert local_function["implHash"] == work["identities"]["function"]
    return result


def stage(client, package, old, candidate_version, pins=None):
    """Open the unchanged published consumer and stage a fresh dependency selection."""
    base, previous = old
    work = client.call("open_workspace", {"snapshot_id": base["snapshot_id"]})
    operations = [edition(candidate_version, "1"), select(candidate_version, "1")]
    if pins is not None:
        _, signature, _, body = CONSUMERS[package]
        uri = f'llmlang://workspace/{work["workspace_id"]}/object/functions/{previous["function"]}'
        object_row = read_object(client, uri)
        operations.extend([
            {"op": "put_function", "id": "function", "signature": signature,
             "canonical_body": pinned_body(body, pins), "provided_contract": previous["contract"],
             "previous": previous["function"], "expected_hash": object_row["content_hash"]},
            {"op": "bind", "interface": previous["interface"], "implementation": local("function"),
             "expected_implementation": previous["function"]},
            {"op": "remove_object", "table": "functions", "identity": previous["function"],
             "expected_hash": object_row["content_hash"]},
        ])
    return change(client, work, "stage-pricing", operations, succeeds=pins is not None)


def check_call(proof, caller, callee):
    """Require the only observed call to name the expected provider and contract."""
    call, = proof["calls"]
    assert call == {"caller_impl_hash": caller, "callee_impl_hash": callee["function"],
                    "required_contract_hash": callee["contract"]}, proof


def abi(client, publication, package, optimize, minimum_gross=0):
    """Enumerate every public input of one independently built package."""
    is_checkout = package == "checkout"
    entry = CONSUMERS[package][0] if package in CONSUMERS else "rebate"
    library = client.call("build_package", {"snapshot_id": publication["snapshot_id"],
                          "target": "linux-x86_64", "artifact_kind": "c_shared", "optimize": optimize})
    function = getattr(ctypes.CDLL(library["artifact"]), f"llmlang_c_{package}_{entry}")
    function.restype = ctypes.c_int64
    function.argtypes = (ctypes.c_int64,) * (2 if is_checkout else 1) + (ctypes.c_bool,)
    inputs = product(range(2001), range(1, 21), (False, True)) if is_checkout else product(range(minimum_gross, 40001), (False, True))
    digest = sha256()
    for count, sample in enumerate(inputs, 1):
        gross = sample[0] * sample[1] if is_checkout else sample[0]
        rebate = t04_mutations.expected_rebate(gross, sample[-1])
        expected = gross - rebate if is_checkout else rebate
        observed = function(*sample)
        assert observed == expected, (package, sample, observed, expected)
        digest.update(struct.pack(">q", observed))
    return {"cases": count, "result_words_sha256": digest.hexdigest()}


def clean(client, pricing, consumers):
    """Replay exported packages in a fresh catalog, including removal of the dependency."""
    missing = {package: client.call("import_package", {"path": publication["package_path"]}, succeeds=False)
               for package, publication in consumers.items()}
    for package, refusal in missing.items():
        version = pricing["version"]
        assert refusal == {"code": "MissingDependency", "message": f"unavailable pricing at {version}"}, (package, refusal)
    source = {"pricing": pricing, **consumers}
    resolved = {package: client.call("import_package", {"path": original["package_path"]})
                for package, original in source.items()}
    native = {package: {level: abi(client, package_snapshot, package, level == "O3") for level in ("O0", "O3")}
              for package, package_snapshot in resolved.items()}
    return native, missing


def check_unconfirmed(package, proof):
    """Confirm the rendered body agreed with the independent oracle at reported weak-contract models."""
    current, = (row for row in proof["checks"] if row.get("body_counterexamples"))
    witnesses = current["body_counterexamples"]
    assert current["body"] == "error"
    for witness in witnesses:
        inputs = witness["arguments"]
        gross = inputs["unit"] * inputs["quantity"] if package == "checkout" else inputs["gross"]
        rebate = t04_mutations.expected_rebate(gross, inputs["member"])
        result = gross - rebate if package == "checkout" else rebate
        assert witness["status"] == "unconfirmed" and witness["observed_outcome"] == {"error": None, "value": result}


def experiment(binary, scratch):
    """Compare an isolated baseline, each staged candidate and clean import/builds."""
    clean_inputs = {}
    with server(binary, scratch / "initial") as client:
        vendors = {name: provider(client, name) for name in NAMES}
        qualified = consumer(client, "checkout", "1", succeeds=False)
        assert qualified["code"] == "ValidationFailed" and "expected a floating-point operand" in qualified["message"]
        qualified = {"code": qualified["code"], "detail": "expected a floating-point operand",
                     "routed_to": "floating contract validation"}
        active, first = {}, {}
        for package in CONSUMERS:
            work = consumer(client, package, "1", vendors["base"][1])
            proof = observe(client, work)
            ids = work["identities"]
            assert proof["status"] == "VERIFIED", (package, proof)
            check_call(proof, ids["function"], vendors["base"][1])
            active[package] = (commit(client, work, "1"), ids)
            first[package] = proof
        clean_inputs["base"] = (vendors["base"][0], {p: data[0] for p, data in active.items()})
        stale, candidates = {}, {}
        for package in CONSUMERS:
            refused = stage(client, package, active[package], "2")
            assert refused["code"] == "ValidationFailed" and refused["message"] == "missing callee contract", refused
            stale[package] = refused
        for name in ("equivalent", "positive_gross", "weaker"):
            version = NAMES[name]
            staged = {p: stage(client, p, base, version, vendors[name][1]) for p, base in active.items()}
            row = {}
            for package, work in staged.items():
                proof = observe(client, work)
                caller = work["identities"]["function"]
                check_call(proof, caller, vendors[name][1])
                expected = {"equivalent": "VERIFIED", "positive_gross": "REJECTED", "weaker": "UNKNOWN"}
                assert proof["status"] == expected[name], (name, package, proof)
                if name == "weaker":
                    check_unconfirmed(package, proof)
                row[package] = proof
            if name == "equivalent":
                published = {p: commit(client, work, version) for p, work in staged.items()}
                clean_inputs[name] = (vendors[name][0], published)
            else:
                for package, work in staged.items():
                    result = client.call("commit_workspace", scope(work), succeeds=False)
                    assert result["code"] == "VerificationFailed", (name, package, result)
                    row[package]["publication"] = result["code"]
                    assert manifest(active[package][0])["dependencies"] == {"pricing": "1"}
            candidates[name] = row

    native, missing = {}, {}
    for name, (pricing, consumers) in clean_inputs.items():
        with server(binary, scratch / f"clean-{name}") as client:
            native[name], missing[name] = clean(client, pricing, consumers)
    assert native["base"] == native["equivalent"]
    for name, lower in (("positive_gross", 1), ("weaker", 0)):
        with server(binary, scratch / f"clean-{name}") as client:
            pricing = client.call("import_package", {"path": vendors[name][0]["package_path"]})
            native[name] = {"pricing": {level: abi(client, pricing, "pricing", level == "O3", lower)
                                       for level in ("O0", "O3")}}
    assert native["weaker"]["pricing"] == native["base"]["pricing"]

    weak_expected = t04_mutations.expected_rebate(1212, True)
    assert weak_expected == 101
    incompatibility = {"positive_gross": {"valid_caller_gross": 0, "provider_minimum": 1},
                       "weaker": {"gross": 1212, "member": True, "provider_permits": 0,
                                  "required_rebate": weak_expected, "required_net": 1212 - weak_expected}}
    return {"qualified_checkout": qualified, "providers": {name: entry[1] for name, entry in vendors.items()},
            "base": first, "candidates": candidates, "stale_pin": stale, "native": native,
            "missing_dependency": missing, "incompatibility": incompatibility}


def main():
    """Stage the real publication graph in an isolated Toolchain server."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda arg: Path(arg).resolve(strict=True))
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-pricing-replay-") as temp:
        try:
            rows = experiment(args.server, Path(temp))
        finally:
            shutdown_suite_daemons()
    print(json.dumps({
        "python": platform.python_version(),
        "architecture": platform.machine(),
        "language_version": VERSION,
        "binary_sha256": {label: sha256(path.read_bytes()).hexdigest() for label, path in (
            ("llmlang-server", args.server), ("rustc", Path(shutil.which("rustc")).resolve()),
            ("boogie", Path(os.environ["BOOGIE"])), ("z3", Path(os.environ["Z3"])),
        )},
        "source_sha256": {str(path.relative_to(ROOT)): sha256(path.read_bytes()).hexdigest()
                          for path in (Path(__file__), T04, ROOT / "agent-test-tasks/t04_mutations.py",
                                       ROOT / "agent-test-tasks/examples/T05-shared-pricing-package.md",
                                       ROOT / "agent-test-tasks/examples/T06-replace-the-pricing-provider.md",
                                       ROOT / "draft/build/server/tests/mcp_e2e.py")},
        "results": rows,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
