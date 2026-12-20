"""Independently compare both seeded ordinary bindings and local publication histories."""

import argparse
from hashlib import sha256
import json
from pathlib import Path


def canonical(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def digest(value):
    return sha256(canonical(value)).hexdigest()


def inspect(raw):
    ordinary = raw["ordinary"]
    assert ordinary["native"]["values"] == [[0, 2], [1, 3], [2, 4]]
    sites = ordinary["ordered_sites"]
    statement = ordinary["stored_caller"]["canonicalBody"].encode()
    role_hashes = {"shared": ordinary["provided_leaf_obligation"]["obligation_hash"]}
    for site in sites:
        row = site["obligation"]
        left, right = site["byte_offsets"]
        spell = f'call("{row["calleeImplHash"]}", "{row["callerRequiredContractHash"]}", {site["argument"]})'
        assert statement[left:right] == spell.encode()
        assert row["callerImplHash"] == ordinary["ids"]["caller"]
        binding = {
            "kind": row["kind"], "caller_impl_hash": row["callerImplHash"], "callee_impl_hash": row["calleeImplHash"],
            "caller_required_contract_hash": row["callerRequiredContractHash"],
            "verification_context_hash": row["verificationContextHash"],
        }
        assert digest(["llmlang-verification-obligation/v1", binding]) == row["obligationHash"]
        role_hashes[site["slot"]] = row["obligationHash"]
    assert len(set(role_hashes.values())) == 3
    assert sites[0]["obligation"]["calleeImplHash"] == sites[1]["obligation"]["calleeImplHash"]
    assert sites[0]["byte_offsets"][1] < sites[1]["byte_offsets"][0]
    for key, row in raw["receipts"].items():
        role, issuer = key.split("-")
        proof = raw["proofs"][issuer]
        assert row["scope"] == role_hashes[role] and row["root"] == f"ExactTwoEdges.{role}"
        assert (row["module"], row["checker"]) == (proof["module_sha256"], proof["tool_sha256"])

    views = {}
    for policy in ("closed-only", "conditional-draft"):
        rows = raw["cases"][policy]
        for key, row in rows.items():
            history = row["history"]
            if history:
                [entry] = history
                [seq, scope, _, parent, evidence] = entry
                assert (seq, scope, parent) == (1, raw["scope"], 0)
                selected = "B" if key == "rotated_current" else "A"
                expected_roles = [["first", raw["receipts"]["first-A"]],
                                  ["second", raw["receipts"][f"second-{selected}"]],
                                  ["shared", raw["receipts"]["shared-A"]]]
                assert evidence == digest(expected_roles)
            for qualifier, outcome in (("preview", row["preview_closure"]), ("final", row["closure"])):
                if outcome == "closed":
                    expected = "closed-evidence"
                elif policy == "closed-only":
                    expected = "hidden"
                else:
                    expected = "disputed-draft" if outcome == "conflict-second" else "conditional-draft"
                assert row[f"{qualifier}_display"] == expected
        views[policy] = {"scenarios": len(rows), "published": sum(r["publication"] == "published" for r in rows.values()),
                         "current_history": sum(r["applicable_history"] for r in rows.values())}
    return {"role_hashes": role_hashes, "policy_counts": views}


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("first", type=Path)
    cli.add_argument("second", type=Path)
    args = cli.parse_args()
    raw = [json.loads(path.read_bytes()) for path in (args.first, args.second)]
    first, second = map(inspect, raw)
    assert first == second
    exact_publications = [receipt["ordinary"].pop("snapshot") for receipt in raw]
    assert all(len(key) == 64 for key in exact_publications)
    assert raw[0] == raw[1]
    print(json.dumps({"selection": first, "exact_publications": exact_publications,
                      "raw_sha256": [sha256(path.read_bytes()).hexdigest() for path in (args.first, args.second)]},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
