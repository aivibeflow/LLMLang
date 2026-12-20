"""Run the T04 sealed tagged-reference and masked omission on the native Toolchain."""

import argparse
import ctypes
from hashlib import file_digest, sha256
from itertools import groupby, product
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
HELPER = "(gross: I64, member: Bool) -> I64"
QUOTE = "(unit: I64, quantity: I64, member: Bool) -> I64"


def compact(value):
    return json.dumps(value, sort_keys=True, ensure_ascii=True, separators=(",", ":")).encode()


def sha(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def key(case):
    return f'{case["field"]}/{case["profile"]}'


def inclusive(pair):
    return range(pair[0], pair[1] + 1)


def render(name, **fields):
    template = BODIES[name]["canonicalBody"]
    for field, value in fields.items():
        template = template.replace(f"@{field}@", str(value))
    return template


def helper(policy, omission=None):
    control = ""
    if omission:
        control = render("omission", gross=omission["gross"],
                         member=str(omission["member"]).lower(), code=omission["old_code"])
    return render(
        "tagged_helper", omission=control, threshold=policy["threshold"], divisor=policy["divisor"],
        rounding=policy["rounding"], cap=policy["cap"], amount=policy["amount"],
        ordinary_code=4 * policy["amount"] + 1, member_cap_code=4 * policy["cap"] + 2,
        comparison=">=" if policy["prefer_member"] else ">",
    )


def helper_table(case, policy):
    """Form interval-labeled offers without using the executable quotient."""
    answers = {}
    for gross in inclusive(case["gross"]):
        ordinary = [(policy["amount"], 1)] if gross >= policy["threshold"] else []
        candidates = [(0, 0), *ordinary]
        quantities = [amount for amount in range(1, policy["cap"] + 1)
                      if amount * policy["divisor"] - policy["rounding"] <= gross]
        member = [(amount, 2) for amount in quantities]
        for eligible in (False, True):
            choices = candidates + (member if eligible else [])
            amount = max(value for value, _ in choices)
            ties = [tag for value, tag in choices if value == amount]
            tag = max(ties) if policy["prefer_member"] else min(ties)
            answers[gross, eligible] = 4 * amount + tag
    return answers


def intervals(case, table):
    """Use exact, disjoint tagged range clauses per Boolean argument."""
    result = []
    for member in (False, True):
        ignore = "not member" if member else "member"
        sequence = groupby(inclusive(case["gross"]), key=lambda value: table[value, member])
        for expected, span in sequence:
            values = list(span)
            lo, hi = values[0], values[-1]
            result.append(f"{ignore} or gross < {lo} or gross > {hi} or result == {expected}")
    return result


def domain(case, *, helper_scope=False):
    def bound(pair, parameter):
        return f"{pair[0]} <= {parameter} <= {pair[1]}"
    if helper_scope:
        return [bound(case["gross"], "gross")]
    return [bound(case["u"], "unit"), bound(case["q"], "quantity")]


def apply(client, work, name, ops):
    changed = client.call("apply_change_set", apply_request(
        work["workspace_id"], work["revision"], name, ops))
    assert changed["revision"] == work["revision"] + 1
    return changed


def verify_commit(client, work):
    verification = client.call("verify_workspace", scope(work))["report"]
    assert verification["ok"] and verification["report"]["status"] == "VERIFIED", verification
    publication = client.call("commit_workspace", scope(work))
    assert publication["revision"] == work["revision"]
    return publication, verification["report"]


def row(client, snapshot, table, identifier):
    uri = f"llmlang://snapshot/{snapshot}/object/{table}/{identifier}"
    content, = client.request("resources/read", uri=uri)["contents"]
    assert content["uri"] == uri
    return json.loads(content["text"])["row"]


def choice(view, name):
    export, = [entry for entry in view["exports"] if entry["name"] == name]
    return export["impl_hash"]


def starter(client, initial, case):
    policy = case["previous"]
    threshold, amount = policy["threshold"], policy["amount"]
    initial_helper = render("legacy_helper", threshold=threshold, amount=amount)
    selected = apply(client, initial, "ordinary-helper", [
        {"op": "set_version", "version": "1", "expected_version": None},
        contract("ordinary_goal", domain(case, helper_scope=True), [
            f"gross >= {threshold} or result == 0", f"gross < {threshold} or result == {amount}",
        ]),
        *function("ordinary", "(gross: I64) -> I64", initial_helper, local("ordinary_goal")),
    ])
    helper_id, required = (selected["identities"][name] for name in ("ordinary", "ordinary_goal"))
    base_quote = render("legacy_quote", helper=helper_id, contract=required)
    quote = apply(client, selected, "ordinary-quote", [
        contract("quote_goal", domain(case), []),
        *function("quote", "(unit: I64, quantity: I64) -> I64", base_quote, local("quote_goal"), exported=True),
    ])
    quote_id = quote["identities"]["quote"]
    publication, report = verify_commit(client, quote)
    edge = {"caller_impl_hash": quote_id, "callee_impl_hash": helper_id, "required_contract_hash": required}
    assert edge in report["calls"]
    snapshot = publication["snapshot_id"]
    work = client.call("open_workspace", {"snapshot_id": snapshot})
    assert work["revision"] == 0 and work["base_snapshot"] == snapshot
    assert choice(work, "quote") == quote_id
    assert row(client, snapshot, "functions", quote_id)["canonical_body"] == base_quote
    return work, snapshot, quote_id, base_quote


def candidate(client, number, case, exact, omitted):
    initial = client.call("create_package", {"name": f"t04_sealed_{number:02d}", "language_version": "2.5.8.1.1"})
    work, baseline, quote_id, base_source = starter(client, initial, case)
    finalized_helpers = apply(client, work, "tagged-helpers", [
        {"op": "set_version", "version": "2", "expected_version": "1"},
        contract("reference_goal", domain(case, helper_scope=True), intervals(case, exact)),
        *function("rebate", HELPER, helper(case["revised"]), local("reference_goal")),
        contract("omission_goal", domain(case, helper_scope=True), intervals(case, omitted)),
        *function("omission_rebate", HELPER, helper(case["revised"], case["omission"]), local("omission_goal")),
    ])
    ids = finalized_helpers["identities"]
    references, ops = {}, []
    for name, goal, target, role in (
        ("quote", "reference_goal", "rebate", "tagged_quote"),
        ("omission_quote", "omission_goal", "omission_rebate", "tagged_quote"),
        ("quote_probe", "reference_goal", "rebate", "tagged_probe"),
        ("omission_probe", "omission_goal", "omission_rebate", "tagged_probe"),
    ):
        source = render(role, helper=ids[target], contract=ids[goal])
        if role == "tagged_quote":
            quote_goal = f"{name}_scope"
            ops.append(contract(quote_goal, domain(case), []))
            exports = function(name, QUOTE, source, local(quote_goal), exported=True)
        else:
            exports = function(name, HELPER, source, ids[goal], exported=True)
        if name == "quote":
            exports[2]["expected_implementation"] = quote_id
        ops.extend(exports)
        references[name] = (source, ids[target], ids[goal])
    authored = apply(client, finalized_helpers, "four-bound-projections", ops)
    publication, report = verify_commit(client, authored)
    snapshot = publication["snapshot_id"]
    assert client.call("import_package", {"path": publication["package_path"]})["snapshot_id"] == snapshot
    reopened = client.call("open_workspace", {"snapshot_id": snapshot})
    assert {item["name"] for item in reopened["exports"]} == references.keys()
    assert row(client, baseline, "functions", quote_id)["canonical_body"] == base_source
    spg = client.call("inspect_spg", {"snapshot_id": snapshot})["call_graph"]["edges"]
    rule_keys = client.call("inspect_spg", {"snapshot_id": snapshot, "table": "contract_rules"})[
        "tables"]["contract_rules"]
    declared = [row(client, snapshot, "contract_rules", key) for key in rule_keys]
    for role, table in (("reference_goal", exact), ("omission_goal", omitted)):
        constraints = {kind: sorted(rule["predicate"] for rule in declared
                                    if rule["kind"] == kind and rule["contract_hash"] == ids[role])
                       for kind in ("requires", "ensures")}
        assert constraints == {"requires": sorted(domain(case, helper_scope=True)),
                               "ensures": sorted(intervals(case, table))}
    bindings = {}
    for role, (source, target, goal) in references.items():
        impl = authored["identities"][role]
        assert choice(reopened, role) == impl
        assert row(client, snapshot, "functions", impl)["canonical_body"] == source
        edge = {"caller_impl_hash": impl, "callee_impl_hash": target, "required_contract_hash": goal}
        assert [call for call in report["calls"] if call["caller_impl_hash"] == impl] == [edge]
        assert [call for call in spg if call["caller"] == impl] == [
            {"caller": impl, "callee": target, "required_contract_hash": goal}]
        bindings[role] = {"edge": edge, "source": source}
    reference_body = row(client, snapshot, "functions", ids["rebate"])
    control_body = row(client, snapshot, "functions", ids["omission_rebate"])
    assert reference_body["canonical_body"] == helper(case["revised"])
    assert control_body["canonical_body"] == helper(case["revised"], case["omission"])
    assert reference_body["provided_contract_hash"] == ids["reference_goal"]
    assert control_body["provided_contract_hash"] == ids["omission_goal"]
    assert ids["rebate"] != ids["omission_rebate"] and ids["reference_goal"] != ids["omission_goal"]
    built = client.call("build_package", {"snapshot_id": snapshot, "target": BASE["TARGET"],
                                         "artifact_kind": "c_shared", "optimize": False})
    return Path(built["artifact"]), bindings


def abi(library, name, quote=False):
    call = getattr(library, f"llmlang_c_{name}")
    call.argtypes = (ctypes.c_int64, ctypes.c_int64, ctypes.c_bool) if quote else (ctypes.c_int64, ctypes.c_bool)
    call.restype = ctypes.c_int64
    return call


def net_code(gross, offer):
    rebate, tag = divmod(offer, 4)
    return 4 * (gross - rebate) + tag


def exercise(binary, case, exact, omitted):
    library = ctypes.CDLL(str(binary))
    direct, bad_direct = abi(library, "quote_probe"), abi(library, "omission_probe")
    quote, bad_quote = abi(library, "quote", True), abi(library, "omission_quote", True)
    direct_diff, quote_diff = [], []
    for (gross, member), wanted in exact.items():
        answer, negative = direct(gross, member), bad_direct(gross, member)
        assert answer == wanted and negative == omitted[gross, member]
        if answer != negative:
            direct_diff.append([gross, member, answer, negative])
    inputs = list(product(inclusive(case["u"]), inclusive(case["q"]), (False, True)))
    for unit, quantity, member in inputs:
        gross = unit * quantity
        answer, negative = quote(unit, quantity, member), bad_quote(unit, quantity, member)
        assert answer == net_code(gross, exact[gross, member])
        assert negative == net_code(gross, omitted[gross, member])
        if answer != negative:
            quote_diff.append([unit, quantity, member, answer, negative])
    assert len(direct_diff) == 1 and len(quote_diff) == int(case["profile"] == "reachable")
    masked_price = direct_diff[0][2] // 4 == direct_diff[0][3] // 4
    assert masked_price == (case["field"] == "prefer_member")
    return {"helper_calls_per_arm": len(exact), "quote_calls_per_arm": len(inputs),
            "direct_differences": direct_diff, "quote_differences": quote_diff,
            "tie_masked_by_amount_only": masked_price}


def run(binary, root, cases):
    results = {}
    with TemporaryDirectory(prefix="native-", dir=root) as folder:
        try:
            with BASE["server"](binary, Path(folder)) as client:
                for index, case in enumerate(cases, 1):
                    frozen = case["omission"]
                    coordinate = frozen["gross"], frozen["member"]
                    reference = helper_table(case, case["revised"])
                    older = helper_table(case, case["previous"])
                    assert frozen["old_code"] == older[coordinate] != reference[coordinate]
                    control = reference | {coordinate: older[coordinate]}
                    artifact, bindings = candidate(client, index, case, reference, control)
                    try:
                        results[key(case)] = {"native": exercise(artifact, case, reference, control),
                                              "exact_bindings": bindings, "artifact_sha256": sha(artifact)}
                    finally:
                        artifact.unlink()
        finally:
            BASE["shutdown_suite_daemons"]()
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--private-root", required=True, type=Path)
    args = parser.parse_args()
    binary, root = args.server.resolve(strict=True), args.private_root.resolve(strict=True)
    assert sha(binary) == PROTOCOL["server_sha256"]
    assert root.is_relative_to(Path("/tmp")) and not root.is_relative_to(HERE.parents[3])
    assert stat.S_IMODE(root.stat().st_mode) == 0o700
    manifest = root / "frozen.json"
    assert stat.S_IMODE(manifest.stat().st_mode) == 0o600
    records = json.loads(manifest.read_bytes())
    cases = [entry["case"] for entry in records]
    assert len(cases) == 10 and {key(case) for case in cases} == {
        f"{field}/{profile}" for field, profile in product(PROTOCOL["axes"], PROTOCOL["profiles"])}
    assert all(case["u"][0] > 2000 and case["gross"][0] > 40000 for case in cases)
    audited = run(binary, root, cases)
    (root / "checked.json").write_text(json.dumps(audited, indent=2, sort_keys=True) + "\n")
    commitments = {entry["id"]: sha256(b"llmlang-t04-case-v1\0" + bytes.fromhex(entry["salt"]) +
                                       compact({k: v for k, v in entry.items() if k != "salt"})).hexdigest()
                   for entry in records}
    print(json.dumps({
        "cohort": "T04-sealed-preparation", "cases": len(cases),
        "native_reference_and_omission_checks_passed": len(audited),
        "coverage": "five policy axes and both reachability profiles; disjoint quote and direct helper domains",
        "server_sha256": sha(binary), "python": platform.python_version(),
        "algorithm": "SHA-256 of ASCII llmlang-t04-case-v1, one NUL, 32-byte salt, then compact sorted ASCII JSON record without salt",
        "commitments": commitments,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
