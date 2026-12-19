"""Qualify ten exposed T04 development variants with exact native differential checks."""

import argparse
import ctypes as c
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import platform
import runpy
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
BASE = HERE.parent / "T04-NATIVE-QUALIFICATION-01/run.py"
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from mcp_e2e import apply_request, local, read_object, scope, server, shutdown_suite_daemons

EXPORT = runpy.run_path(str(BASE))["public_function"]
DEFAULT = {"divisor": 12, "rounding": 0, "threshold": 1000, "cap": 250, "amount": 100, "prefer_member": False}
EDITS = {"divisor": 13, "rounding": 6, "threshold": 2050, "cap": 247, "prefer_member": True}
HELPERS = tuple(product(range(40001), (False, True)))
QUOTES = tuple(product(range(2001), range(1, 21), (False, True)))


def digest(data):
    """Hash exact fixture bytes or one stable record."""
    blob = data if isinstance(data, bytes) else json.dumps(data, sort_keys=True).encode()
    return sha256(blob).hexdigest()


def table(policy):
    """Generate independent decision intervals by offer thresholds rather than division."""
    cuts = {0, 40001, policy["threshold"]}
    for index in range(1, policy["cap"] + 1):
        cuts.add(index * policy["divisor"] - policy["rounding"])
    thresholds = sorted(cuts)
    answer = [[0, 0] for _ in range(40001)]
    for start, end in zip(thresholds, thresholds[1:]):
        available = [(0, 0)]
        if start >= policy["threshold"]:
            available.append((policy["amount"], 1))
        no_member = max(available)
        for amount in range(1, policy["cap"] + 1):
            if amount * policy["divisor"] - policy["rounding"] <= start:
                available.append((amount, 2))
        best = max(amount for amount, _ in available)
        tags = [tag for amount, tag in available if amount == best]
        member = (best, max(tags) if policy["prefer_member"] else min(tags))
        for gross in range(start, end):
            answer[gross] = [4 * no_member[0] + no_member[1], 4 * member[0] + member[1]]
    return answer


def choose_fixture(field, replacement, profile, reachable):
    """Find a business-changing corner visible or invisible at the quote input boundary."""
    original = DEFAULT
    if field == "prefer_member" and profile == "helper-only":
        original = DEFAULT | {"amount": 201}
    current = original | {field: replacement}
    baseline, revised = table(original), table(current)
    policy_changes = [sample for sample in HELPERS if baseline[sample[0]][sample[1]] != revised[sample[0]][sample[1]]]
    witness = next((gross, member) for gross, member in policy_changes
                   if (gross in reachable) == (profile == "reachable"))
    return original, current, revised, witness, policy_changes


def native_body(rules, bad=None):
    """Render the candidate offer, a deterministic tie tag and an optional single-input fault."""
    member_test = ">=" if rules["prefer_member"] else ">"
    control = ""
    if bad:
        gross, member, wrong = bad
        control = (f"if gross == {gross} {{ "
                   f"if member == {str(member).lower()} {{ return {wrong}; }} }}")
    ordinary = rules["amount"] * 4 + 1
    capped = rules["cap"] * 4 + 2
    assert 0 < rules["amount"] < rules["cap"]
    return f"""{{
        {control}
        if member == false {{
            if gross >= {rules['threshold']} {{ return {ordinary}; }}
            return 0;
        }}
        let offer = (gross + {rules['rounding']}) / {rules['divisor']};
        if offer >= {rules['cap']} {{ return {capped}; }}
        if gross >= {rules['threshold']} {{
            if offer {member_test} {rules['amount']} {{ return offer * 4 + 2; }}
            return {ordinary};
        }}
        if offer > 0 {{ return offer * 4 + 2; }}
        return 0;
    }}"""


def build(client, label, rules, bad):
    """Compile actual typed package bodies and bind the quote to the exact helper."""
    work = client.call("create_package", {"name": label, "language_version": "2.5.8.1.1"})
    body = native_body(rules, bad)
    edit = client.call("apply_change_set", apply_request(work["workspace_id"], 0, "helper", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "helper_scope", "rules": [
            {"kind": "requires", "predicate": "0 <= gross <= 40000"},
            {"kind": "ensures", "predicate": "0 <= result <= 2000"},
        ]},
        *EXPORT("rebate", "(gross: I64, member: Bool) -> I64", body, local("helper_scope")),
    ]))
    ids = edit["identities"]
    subject = f"llmlang://workspace/{edit['workspace_id']}/object/functions/{ids['rebate']}"
    assert read_object(client, subject)["row"]["canonical_body"] == body
    quote = (f'{{ let gross = unit * quantity; let offer = call("{ids["rebate"]}", "{ids["helper_scope"]}", gross, member); '
             'let rebate = offer / 4; return (gross - rebate) * 4 + (offer - rebate * 4); }')
    complete = client.call("apply_change_set", apply_request(work["workspace_id"], edit["revision"], "quote", [
        {"op": "put_contract", "id": "quote_scope", "rules": [
            {"kind": "requires", "predicate": "0 <= unit <= 2000 and 1 <= quantity <= 20"},
        ]},
        *EXPORT("quote", "(unit: I64, quantity: I64, member: Bool) -> I64", quote, local("quote_scope")),
    ]))
    report = client.call("verify_workspace", scope(complete))["report"]["report"]
    assert report["status"] == "VERIFIED", report
    calls = [(row["caller_impl_hash"], row["callee_impl_hash"], row["required_contract_hash"])
             for row in report["calls"]]
    assert calls == [(complete["identities"]["quote"], ids["rebate"], ids["helper_scope"])]
    published = client.call("commit_workspace", scope(complete))
    output = client.call("build_package", {"snapshot_id": published["snapshot_id"], "target": "linux-x86_64",
                                         "artifact_kind": "c_shared", "optimize": False})
    lib = c.CDLL(output["artifact"])
    helper, caller = lib.llmlang_c_t04_rebate, lib.llmlang_c_t04_quote
    helper.argtypes = [c.c_int64, c.c_bool]
    caller.argtypes = [c.c_int64, c.c_int64, c.c_bool]
    helper.restype = caller.restype = c.c_int64
    return helper, caller, {"helper_impl": ids["rebate"], "quote_impl": complete["identities"]["quote"],
                            "helper_source_sha256": digest(body.encode()), "scope": report["status"]}


def compare(helper, quote, reference):
    """Compare both complete domains and retain the first observable deviation."""
    wrong_helper = []
    wrong_quote = []
    for gross, member in HELPERS:
        expected = reference[gross][member]
        result = helper(gross, member)
        if result != expected:
            wrong_helper.append([gross, member, expected, result])
    for unit, quantity, member in QUOTES:
        gross = unit * quantity
        rebate, tag = divmod(reference[gross][member], 4)
        expected = (gross - rebate) * 4 + tag
        found = quote(unit, quantity, member)
        if found != expected:
            wrong_quote.append([unit, quantity, member, expected, found])
    return {"helper": {"checked": len(HELPERS), "differences": len(wrong_helper), "first": wrong_helper[:1]},
            "quote": {"checked": len(QUOTES), "differences": len(wrong_quote), "first": wrong_quote[:1]}}


def main():
    """Run all deterministic public development cells with a named independent oracle."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    rows = {}
    reachable = {unit * quantity for unit, quantity, _ in QUOTES}
    with TemporaryDirectory(prefix="llmlang-t04-calibration-") as directory:
        try:
            with server(args.server, Path(directory) / "server") as client:
                for field, profile in product(EDITS, ("reachable", "helper-only")):
                    base, rules, reference, witness, changes = choose_fixture(field, EDITS[field], profile, reachable)
                    gross, member = witness
                    bad = (gross, member, table(base)[gross][member])
                    label = f"variant_{field}_{profile.replace('-', '_')}"
                    rec = {"base": base, "variant": rules, "changed_inputs": len(changes),
                           "control": bad, "quote_reachability": gross in reachable}
                    for kind, fault in (("reference", None), ("fault", bad)):
                        helper, quote, subject = build(client, f"{label}_{kind}", rules, fault)
                        result = compare(helper, quote, reference)
                        assert result["helper"]["differences"] == int(fault is not None)
                        assert bool(result["quote"]["differences"]) == (fault is not None and profile == "reachable")
                        rec[kind] = {"subject": subject, "observations": result}
                    rows[f"{field}/{profile}"] = rec
        finally:
            shutdown_suite_daemons()
    print(json.dumps({
        "python": platform.python_version(), "server_sha256": digest(args.server.read_bytes()),
        "source_sha256": digest(Path(__file__).read_bytes()), "author_fixture_sha256": digest(BASE.read_bytes()),
        "helper_inputs": len(HELPERS), "quote_inputs": len(QUOTES), "public_development_only": True, "rows": rows,
    }, indent=2))


if __name__ == "__main__":
    main()
