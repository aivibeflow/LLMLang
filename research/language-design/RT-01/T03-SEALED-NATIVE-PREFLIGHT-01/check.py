"""Organizer-only native T03 helper, exact call, and omission qualification."""

import argparse
import ctypes
from hashlib import file_digest, sha256
from itertools import product
import json
from pathlib import Path
import platform
import runpy
import stat
from tempfile import TemporaryDirectory


HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
BODIES = json.loads((HERE / "bodies.json").read_bytes())
BASE = runpy.run_path(str(HERE.parent / "PRICING-PILOT-PREFLIGHT-01/run.py"))
apply_request, local, scope = (BASE[key] for key in ("apply_request", "local", "scope"))
contract, function = (BASE[key] for key in ("contract", "function"))
SIGNATURE = BASE["PARAMETERS"]


def encode(data):
    return json.dumps(data, sort_keys=True, ensure_ascii=True, separators=(",", ":")).encode()


def sha(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def key(case):
    return f'{case["axis"]}/{case["starter"]}'


def inclusive(pair):
    return range(pair[0], pair[1] + 1)


def instantiate(label, values):
    text = BODIES[label]["canonicalBody"]
    for field, value in values.items():
        text = text.replace(f"@{field}@", str(value))
    return text


def helper_source(policy):
    shape = policy["shape"]
    branches = instantiate(shape, policy) if shape != "low" else ""
    return instantiate("helper", policy | {"branches": branches})


def declared(case, policy=None):
    inputs = ("u", "q") if policy is None else (("gross", "q") if policy["shape"] == "quantity" else ("gross",))
    return [f"{minimum} <= {parameter} <= {maximum}"
            for parameter in inputs
            for minimum, maximum in (case[parameter] if parameter != "gross" else policy["gross"],)]


def ensures(policy, argument, *, quote=False):
    def result(rebate):
        return f"result == u * q - {rebate}" if quote else f"result == {rebate}"

    threshold = policy["threshold"]
    amount = policy["amount"]
    unreachable = f"{argument} < {threshold}"
    requirements = [f"{argument} >= {threshold} or {result(0)}"]
    shape = policy["shape"]
    if shape == "low":
        return requirements + [f"{unreachable} or {result(amount)}"]
    if shape == "band":
        upper = policy["upper"]
        return requirements + [f"{argument} <= {upper} or {result(0)}",
                               f"{unreachable} or {argument} > {upper} or {result(amount)}"]
    if shape == "tier":
        higher = f"{argument} >= {policy['upper']}"
        lower = f"{argument} < {policy['upper']}"
    else:
        higher = f"q >= {policy['quantity']}"
        lower = f"q < {policy['quantity']}"
    return requirements + [f"{unreachable} or {higher} or {result(amount)}",
                           f"{unreachable} or {lower} or {result(policy['bonus'])}"]


def change(client, work, label, operations):
    edited = client.call("apply_change_set", apply_request(
        work["workspace_id"], work["revision"], label, operations))
    assert edited["revision"] == work["revision"] + 1
    return edited


def check_verify(client, work):
    response = client.call("verify_workspace", scope(work))
    report = response["report"]["report"]
    assert response["report"]["ok"] and report["status"] == "VERIFIED", report
    return report


def publish(client, work):
    result = client.call("commit_workspace", scope(work))
    assert result["revision"] == work["revision"]
    return result


def signature(policy):
    if policy["shape"] == "quantity":
        return "(gross: I64, q: I64) -> I64"
    return "(gross: I64) -> I64"


def helper_ops(name, case, policy):
    goal = f"{name}_contract"
    return [contract(goal, declared(case, policy), ensures(policy, "gross")),
            *function(name, signature(policy), helper_source(policy), local(goal))]


def call_source(kind, policy, pins, *, argument="gross"):
    arguments = f"{argument}, q" if policy["shape"] == "quantity" else argument
    return instantiate(kind, {"implementation": pins[0], "contract": pins[1], "args": arguments})


def quote_ops(name, case, policy, pins):
    description = f"{name}_contract"
    items = ensures(policy, "u * q", quote=True) if policy else ["result == u * q"]
    body = call_source("quote", policy, pins) if policy else BODIES["gross"]["canonicalBody"]
    return [contract(description, declared(case), items),
            *function(name, SIGNATURE, body, local(description), exported=True)]


def resolved_call(caller, helper, requirement):
    return {"caller_impl_hash": caller, "callee_impl_hash": helper, "required_contract_hash": requirement}


def spg_edge(call):
    return dict(caller=call["caller_impl_hash"], callee=call["callee_impl_hash"],
                required_contract_hash=call["required_contract_hash"])


def resource(client, snapshot, table, identifier):
    uri = f"llmlang://snapshot/{snapshot}/object/{table}/{identifier}"
    content, = client.request("resources/read", uri=uri)["contents"]
    assert content["uri"] == uri
    return json.loads(content["text"])["row"]


def select(work, name):
    found, = [item for item in work["exports"] if item["name"] == name]
    return found["impl_hash"]


def starter(client, initial, case):
    policy, pins = None, None
    setup = [{"op": "set_version", "version": "1", "expected_version": None}]
    if case["starter"] == "legacy_helper":
        policy = case["prior"]
        ready = change(client, initial, "starter-helper", [
            *setup, *helper_ops("legacy_rebate", case, policy),
        ])
        pins = [ready["identities"][name] for name in ("legacy_rebate", "legacy_rebate_contract")]
        initial, setup = ready, []
    work = change(client, initial, "starter-quote", [*setup, *quote_ops("quote", case, policy, pins)])
    report = check_verify(client, work)
    identity = work["identities"]["quote"]
    if pins:
        assert resolved_call(identity, *pins) in report["calls"]
    snapshot = publish(client, work)["snapshot_id"]
    reopened = client.call("open_workspace", {"snapshot_id": snapshot})
    assert reopened["base_snapshot"] == snapshot and reopened["revision"] == 0
    assert select(reopened, "quote") == identity
    source = call_source("quote", policy, pins) if pins else BODIES["gross"]["canonicalBody"]
    assert resource(client, snapshot, "functions", identity)["canonical_body"] == source
    return reopened, snapshot, identity, source


def candidate(client, sequence, case):
    package = client.call("create_package", {
        "name": f"t03_native_{sequence:02d}", "language_version": "2.5.8.1.1",
    })
    prior, base_snapshot, previous_impl, previous_body = starter(client, package, case)
    ready = change(client, prior, "both-helpers", [
        {"op": "set_version", "version": "2", "expected_version": "1"},
        *helper_ops("rebate", case, case["revised"]),
        *helper_ops("omission_rebate", case, case["prior"]),
    ])
    helper_ids = ready["identities"]
    reference = [helper_ids[name] for name in ("rebate", "rebate_contract")]
    omission = [helper_ids[name] for name in ("omission_rebate", "omission_rebate_contract")]
    quote = quote_ops("quote", case, case["revised"], reference)
    quote[3]["expected_implementation"] = previous_impl
    updated = change(client, ready, "exact-exports", [
        *quote,
        *quote_ops("omission_quote", case, case["prior"], omission),
        *function("rebate_probe", signature(case["revised"]), call_source("probe", case["revised"], reference),
                  reference[1], exported=True),
        *function("omission_probe", signature(case["prior"]), call_source("probe", case["prior"], omission),
                  omission[1], exported=True),
    ])
    ids = updated["identities"]
    report = check_verify(client, updated)
    publication = publish(client, updated)
    snapshot = publication["snapshot_id"]
    imported = client.call("import_package", {"path": publication["package_path"]})
    assert imported["snapshot_id"] == snapshot
    opened = client.call("open_workspace", {"snapshot_id": snapshot})
    spg = client.call("inspect_spg", {"snapshot_id": snapshot})["call_graph"]["edges"]
    expected_exports = {"quote", "omission_quote", "rebate_probe", "omission_probe"}
    assert {entry["name"] for entry in opened["exports"]} == expected_exports
    assert resource(client, base_snapshot, "functions", previous_impl)["canonical_body"] == previous_body
    binding = {}
    for name, kind, policy, pins in (
        ("quote", "quote", case["revised"], reference),
        ("omission_quote", "quote", case["prior"], omission),
        ("rebate_probe", "probe", case["revised"], reference),
        ("omission_probe", "probe", case["prior"], omission),
    ):
        implementation = ids[name]
        assert select(opened, name) == implementation
        seen_source = resource(client, snapshot, "functions", implementation)["canonical_body"]
        expected = call_source(kind, policy, pins)
        assert seen_source == expected
        edge = resolved_call(implementation, *pins)
        assert [row for row in report["calls"] if row["caller_impl_hash"] == implementation] == [edge]
        assert [row for row in spg if row["caller"] == implementation] == [spg_edge(edge)]
        helper = resource(client, snapshot, "functions", pins[0])
        assert helper["canonical_body"] == helper_source(policy) and helper["provided_contract_hash"] == pins[1]
        binding[name] = {"edge": edge, "source": seen_source, "helper_source": helper["canonical_body"]}
    built = client.call("build_package", {"snapshot_id": snapshot, "target": BASE["TARGET"],
                                         "artifact_kind": "c_shared", "optimize": False})
    return Path(built["artifact"]), binding, (snapshot, ids, reference)


def reject_argument(client, case, publication):
    snapshot, ids, pins = publication
    reopened = client.call("open_workspace", {"snapshot_id": snapshot})
    invalid_source = call_source("quote", case["revised"], pins, argument="u")
    work = change(client, reopened, "unit-instead-of-gross", [
        {"op": "set_version", "version": "3", "expected_version": "2"},
        *function("wrong_quote", SIGNATURE, invalid_source, ids["quote_contract"]),
        {"op": "bind", "interface": ids["quote_api"], "implementation": local("wrong_quote"),
         "expected_implementation": ids["quote"]},
    ])
    check = client.call("verify_workspace", scope(work))
    assert check["report"]["ok"] is False and check["report"]["report"]["status"] == "REJECTED", check
    denied = client.call("commit_workspace", scope(work), succeeds=False)
    assert denied["code"] == "VerificationFailed", denied
    assert any(row["kind"] == "callee-precondition" for row in check["failures"]), check
    return {"source": invalid_source, "verification": check, "commit_refusal": denied}


def oracle(gross, q, policy):
    """Take the effective middle or upper amount from independent decision predicates."""
    qualifies = gross >= policy["threshold"]
    if policy["shape"] == "band":
        qualifies = qualifies and gross <= policy["upper"]
    upgrade = ((policy["shape"] == "tier" and gross >= policy["upper"]) or
               (policy["shape"] == "quantity" and q >= policy["quantity"]))
    return (policy["bonus"] if upgrade else policy["amount"]) * qualifies


def abi(library, name, arity):
    symbol = getattr(library, f"llmlang_c_{name}")
    symbol.argtypes, symbol.restype = (ctypes.c_int64,) * arity, ctypes.c_int64
    return symbol


def exercise(artifact, case):
    library = ctypes.CDLL(str(artifact))
    current, prior = case["revised"], case["prior"]
    quote, omission = (abi(library, name, 2) for name in ("quote", "omission_quote"))
    probe = abi(library, "rebate_probe", 2 if current["shape"] == "quantity" else 1)
    missing = abi(library, "omission_probe", 1)
    quote_rows, helper_rows = [], []
    for u, q in product(inclusive(case["u"]), inclusive(case["q"])):
        gross = u * q
        revised, old = gross - oracle(gross, q, current), gross - oracle(gross, q, prior)
        assert (quote(u, q), omission(u, q)) == (revised, old)
        if revised != old:
            quote_rows.append([u, q, revised, old])
    q_values = inclusive(case["q"]) if current["shape"] == "quantity" else (case["q"][0],)
    new_calls, old_calls, refused = 0, 0, 0
    for gross, q in product(inclusive(current["gross"]), q_values):
        revised = oracle(gross, q, current)
        assert (probe(gross, q) if current["shape"] == "quantity" else probe(gross)) == revised
        new_calls += 1
        if gross not in inclusive(prior["gross"]):
            refused += 1
            helper_rows.append([gross, q, revised, None])
            continue
        old = oracle(gross, q, prior)
        assert missing(gross) == old
        old_calls += 1
        if revised != old:
            helper_rows.append([gross, q, revised, old])
    assert helper_rows and bool(quote_rows) == (case["axis"] != "gross_domain")
    assert bool(refused) == (case["axis"] == "gross_domain")
    return {"quote_coordinates_per_arm": len(inclusive(case["u"])) * len(inclusive(case["q"])),
            "reference_helper_calls": new_calls, "omission_helper_calls": old_calls,
            "direct_domain_refusals": refused, "quote_differences": len(quote_rows),
            "direct_differences": len(helper_rows),
            "quote_witness_sha256": sha256(encode(quote_rows)).hexdigest(),
            "direct_witness_sha256": sha256(encode(helper_rows)).hexdigest()}


def run(binary, root, cases):
    results = {}
    with TemporaryDirectory(prefix="native-", dir=root) as temp:
        try:
            with BASE["server"](binary, Path(temp)) as client:
                for sequence, case in enumerate(cases, 1):
                    artifact, binding, publication = candidate(client, sequence, case)
                    try:
                        observation = exercise(artifact, case)
                        wrong = reject_argument(client, case, publication) if sequence == 1 else None
                        results[key(case)] = {"native_observation": observation, "exact_bindings": binding,
                                              "wrong_operand": wrong, "artifact_sha256": sha(artifact)}
                    finally:
                        artifact.unlink()
        finally:
            BASE["shutdown_suite_daemons"]()
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--private-root", type=Path, required=True)
    args = parser.parse_args()
    binary = args.server.resolve(strict=True)
    root = args.private_root.resolve(strict=True)
    assert sha(binary) == PROTOCOL["server_sha256"]
    assert root.is_relative_to(Path("/tmp")) and not root.is_relative_to(HERE.parents[3])
    assert stat.S_IMODE(root.stat().st_mode) == 0o700
    manifest = root / "frozen.json"
    assert stat.S_IMODE(manifest.stat().st_mode) == 0o600
    records = json.loads(manifest.read_bytes())
    cases = [record["case"] for record in records]
    assert len(cases) == 10 and {key(case) for case in cases} == {
        f"{axis}/{condition}" for axis in PROTOCOL["axes"] for condition in PROTOCOL["starters"]}
    assert all(case["u"][0] > 2000 and case["revised"]["gross"][0] > 45000 for case in cases)
    observations = run(binary, root, cases)
    (root / "checked.json").write_text(json.dumps(observations, indent=2, sort_keys=True) + "\n")
    commitments = {entry["id"]: sha256(b"llmlang-t03-case-v1\0" + bytes.fromhex(entry["salt"]) +
                                       encode({k: v for k, v in entry.items() if k != "salt"})).hexdigest()
                   for entry in records}
    print(json.dumps({
        "cohort": "T03-sealed-preparation", "cases": len(cases),
        "native_reference_and_omission_checks_passed": len(observations),
        "python": platform.python_version(), "server_sha256": sha(binary),
        "coverage": "five policy axes and both starter classes; disjoint full public quote and direct helper rectangles",
        "algorithm": "SHA-256 of ASCII llmlang-t03-case-v1, one NUL, 32-byte salt, then compact sorted ASCII JSON record without salt",
        "commitments": commitments,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
