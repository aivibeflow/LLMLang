"""Qualify the T04 seeded helper defects through the real LLMLang verifier."""

import argparse
import ctypes
from hashlib import sha256
import json
from pathlib import Path
import platform
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
sys.path.insert(0, str(ROOT / "agent-test-tasks"))
from mcp_e2e import apply_request, local, scope, server, shutdown_suite_daemons
import t04_mutations

BASELINE = "cb0d4a8fe10c58e0796f80296d5b7fb58d871dd8"
VARIANTS = {
    "reference": ("gross / 12", 3000),
    "nearest_half_up": ("(gross + 6) / 12", 3000),
    "early_cap": ("gross / 12", 2999),
}
EXACT = (
    "member or gross >= 1000 or result == 0",
    "member or gross < 1000 or result == 100",
    "not member or gross >= 1000 or (12 * result <= gross and gross < 12 * (result + 1))",
    "not member or gross < 1000 or gross >= 1212 or result == 100",
    "not member or gross < 1212 or gross >= 3000 or (12 * result <= gross and gross < 12 * (result + 1))",
    "not member or gross < 3000 or result == 250",
)
WEAK = ("0 <= result <= 250",)
EXAMPLES = ((999, 1, True), (1000, 1, True), (1200, 1, True), (1212, 1, True),
            (1506, 2, True), (1506, 2, False))


def sha(path):
    return sha256(path.read_bytes()).hexdigest()


def helper_body(variant):
    """Keep the ordinary offer fixed and vary the two seeded member rules."""
    quotient, cutoff = VARIANTS[variant]
    return f"""{{
        if member == false {{
            if gross >= 1000 {{ return 100; }}
            return 0;
        }}
        if gross >= {cutoff} {{ return 250; }}
        let offer = {quotient};
        if gross >= 1000 {{ if offer < 100 {{ return 100; }} }}
        return offer;
    }}"""


def public_function(label, signature, body, contract):
    """Create a typed function and exact exported C entry for testing."""
    return [
        {"op": "put_function", "id": label, "signature": signature,
         "canonical_body": body, "provided_contract": contract},
        {"op": "put_interface", "id": f"{label}_api", "name": label, "public_contract": contract},
        {"op": "bind", "interface": local(f"{label}_api"), "implementation": local(label),
         "expected_implementation": None},
        {"op": "put_export", "interface": local(f"{label}_api"),
         "declaration": {"abi": "linux-x86_64-sysv", "symbol": f"llmlang_c_t04_{label}"}},
    ]


def create(client, variant, contract):
    """Author the helper over its full approved input domain."""
    package = f"t04_{variant}_{contract}"
    w = client.call("create_package", {"name": package, "language_version": "2.5.8.1.1"})
    post = EXACT if contract == "exact" else WEAK
    ops = [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "goal", "rules": [
            {"kind": "requires", "predicate": "0 <= gross <= 40000"},
            *({"kind": "ensures", "predicate": predicate} for predicate in post),
        ]},
        *public_function("rebate", "(gross: I64, member: Bool) -> I64", helper_body(variant), local("goal")),
    ]
    return client.call("apply_change_set", apply_request(w["workspace_id"], w["revision"], "helper", ops))


def get_quote_and_rebate(client, edited):
    """Publish the admitted weak helper and its exact pinned quote caller."""
    h = edited["identities"]
    quote = f'{{ let gross = unit * quantity; return gross - call("{h["rebate"]}", "{h["goal"]}", gross, member); }}'
    ops = [
        {"op": "put_contract", "id": "quote_domain", "rules": [
            {"kind": "requires", "predicate": "0 <= unit <= 2000 and 1 <= quantity <= 20"},
        ]},
        *public_function("quote", "(unit: I64, quantity: I64, member: Bool) -> I64", quote, local("quote_domain")),
    ]
    final = client.call("apply_change_set", apply_request(
        edited["workspace_id"], edited["revision"], "caller", ops))
    committed = client.call("commit_workspace", scope(final))
    build = client.call("build_package", {"snapshot_id": committed["snapshot_id"], "target": "linux-x86_64",
                                          "artifact_kind": "c_shared", "optimize": False})
    library = ctypes.CDLL(build["artifact"])
    quote, rebate = library.llmlang_c_t04_quote, library.llmlang_c_t04_rebate
    quote.argtypes, rebate.argtypes = (ctypes.c_int64, ctypes.c_int64, ctypes.c_bool), (ctypes.c_int64, ctypes.c_bool)
    quote.restype = rebate.restype = ctypes.c_int64
    return quote, rebate, committed["snapshot_id"]


def audit(quote, rebate):
    """Compare every bounded native input to the frozen independent decision table."""
    def checks(inputs, function, oracle):
        examined, failures, first = 0, 0, None
        for sample in inputs:
            examined += 1
            found, wanted = function(*sample), oracle(*sample)
            if found != wanted:
                failures += 1
                if first is None:
                    first = [*sample, wanted, found]
        return {"cases": examined, "mismatches": failures, "first": first}
    def expected_quote(unit, quantity, member):
        gross = unit * quantity
        return gross - t04_mutations.expected_rebate(gross, member)

    product = t04_mutations.product
    return {
        "examples": checks(EXAMPLES, quote, expected_quote),
        "all_quote": checks(product(range(2001), range(1, 21), (False, True)), quote, expected_quote),
        "all_rebate": checks(product(range(40001), (False, True)), rebate, t04_mutations.expected_rebate),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda p: Path(p).resolve())
    parser.add_argument("--scratch", type=Path, default=Path("/tmp"))
    options = parser.parse_args()
    rows = {}
    with TemporaryDirectory(dir=options.scratch, prefix="llmlang-t04-") as root:
        try:
            with server(options.server, Path(root) / "state") as client:
                for variant in VARIANTS:
                    for strength in ("exact", "weak"):
                        edit = create(client, variant, strength)
                        outcome = client.call("verify_workspace", scope(edit))
                        expected = strength == "weak" or variant == "reference"
                        assert outcome["report"]["ok"] == expected, (variant, strength, outcome)
                        row = {"identities": edit["identities"], "verification": outcome["report"]}
                        if strength == "weak":
                            quote, rebate, snapshot = get_quote_and_rebate(client, edit)
                            row["snapshot"], row["native"] = snapshot, audit(quote, rebate)
                            reference = t04_mutations.measure(variant)
                            for actual, archived in (("examples", "examples"), ("all_quote", "quote"),
                                                     ("all_rebate", "rebate")):
                                assert row["native"][actual]["cases"] == reference[archived]["total"]
                                assert row["native"][actual]["mismatches"] == reference[archived]["failures"]
                            prior = rows[f"{variant}/exact"]["verification"]["report"]["checks"]
                            witnesses = [witness for check in prior for witness in check.get("body_counterexamples", [])]
                            assert bool(witnesses) == (variant != "reference")
                            row["native_counterexamples"] = []
                            for witness in witnesses:
                                args = witness["arguments"]
                                actual = rebate(args["gross"], args["member"])
                                wanted = t04_mutations.expected_rebate(args["gross"], args["member"])
                                assert witness["status"] == "confirmed-source"
                                assert actual == witness["observed_outcome"]["value"] and actual != wanted
                                row["native_counterexamples"].append({**args, "actual": actual, "expected": wanted})
                        else:
                            publication = client.call("commit_workspace", scope(edit), succeeds=expected)
                            assert expected or publication["code"] == "VerificationFailed"
                            if not expected:
                                state = client.call("inspect_workspace", {"workspace_id": edit["workspace_id"]})
                                assert state["revision"] == edit["revision"] and state["snapshot_id"] is None
                            row["publication"] = "admitted" if expected else publication["code"]
                        rows[f"{variant}/{strength}"] = row
        finally:
            shutdown_suite_daemons()
    print(json.dumps({
        "schema": "llmlang-t04-real-qualification/1", "baseline": BASELINE, "kernel": platform.release(),
        "python": platform.python_version(), "server_sha256": sha(options.server),
        "source_sha256": {p.name: sha(p) for p in (Path(__file__), ROOT / "agent-test-tasks/t04_mutations.py")},
        "exact_clauses": EXACT, "weak_clauses": WEAK, "rows": rows,
    }, indent=2))


if __name__ == "__main__":
    main()
