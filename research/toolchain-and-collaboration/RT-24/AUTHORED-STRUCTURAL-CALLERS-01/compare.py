"""Check the historical provider targets and the exact joins in two retained replays."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import re

EXPECTED = {
    "split": {"prior_42": (42, "public_a", 0), "migrated_legacy": (43, "public_legacy", 1),
              "migrated_modern": (44, "public_modern", 1)},
    "merge": {"prior_43": (43, "public_legacy", 0), "prior_44": (44, "public_modern", 0),
              "migrated_left": (45, "public_joined", 1), "migrated_right": (45, "public_joined", 1)},
}
NATIVE = {"default": "expected ordinary main with an ADR-032 signature",
          "c_shared": "package has no selected C exports"}


def examine(data):
    assert data["producer_removed_before_recovery"]
    assert set(data["histories"]) == set(EXPECTED)
    assert set(data["strict_public_refinement"]) == {"split"}
    assert len(data["old_caller_refusals"]["split"]) == len(data["old_caller_refusals"]["merge"]) == 2
    expected_refinement = data["strict_public_refinement"]["split"]
    assert expected_refinement["code"] == "VerificationFailed"
    assert (expected_refinement["old_literal"], expected_refinement["new_literal"]) == (42, 43)
    assert expected_refinement["old_public"] != expected_refinement["new_provided"]
    counted, blobs, native_denials = [], 0, 0
    results = {}
    for group, roles in EXPECTED.items():
        rows = data["histories"][group]
        assert len(rows) == 3
        parent = None
        for row in rows:
            assert row["parent"] == parent
            parent = row["generation"]["commit"]
            assert row["mapping"] == row["recovered"]
            assert row["verification"] == "VERIFIED" and row["import_verification"] == "unchecked"
            assert len(row["files"]) == 47
            counted.append(row)
            blobs += len(row["files"])
        old, structural, successor = [row["mapping"] for row in rows]
        assert old["callers"] == structural["callers"]
        assert structural["selected"] == successor["selected"]
        assert structural["callers"].items() <= successor["callers"].items()
        assert len(successor["callers"]) == len(roles)
        assert set(successor["explicit_caller_bindings"]) == set(roles)
        outcomes = {}
        for name, (value, provider, provider_generation) in roles.items():
            row = successor["explicit_caller_bindings"][name]
            exported = (old, structural)[provider_generation]["selected"][provider]
            assert exported["canonicalBody"] == "{ return %d; }" % value
            edge = row["edge"]
            assert successor["callers"][edge["caller"]] == edge
            assert edge["callee"] == exported["implementation"]
            assert row["required_literal"] == row["callee_literal"] == value
            obligation = row["compatibility_obligation"]
            assert obligation["kind"] == "call_compatibility"
            assert (obligation["callerImplHash"], obligation["calleeImplHash"],
                    obligation["callerRequiredContractHash"]) == tuple(
                        edge[key] for key in ("caller", "callee", "required_contract_hash"))
            assert row["stored_status"] == ["VERIFIED"]
            ids = re.findall(r'"([0-9a-f]{64})"', row["caller_body"])
            assert ids == [edge["callee"], edge["required_contract_hash"]]
            if name.startswith("migrated_"):
                assert row["public_contract"] == edge["required_contract_hash"]
                assert edge["caller"] not in structural["callers"]
            outcomes[name] = row
        assert len({row["edge"]["caller"] for row in outcomes.values()}) == len(roles)
        refusals = data["old_caller_refusals"][group]
        for refusal in refusals:
            original = structural["callers"][refusal["original_caller"]]
            assert refusal["required_contract"] == original["required_contract_hash"]
            assert refusal["proposed_callee"] in {row["implementation"] for row in structural["selected"].values()}
            assert refusal["code"] == "VerificationFailed" and refusal["kinds"] == ["provider-guarantee"]
        if group == "split":
            assert expected_refinement["old_public"] == outcomes["prior_42"]["public_contract"]
            assert expected_refinement["new_provided"] == outcomes["migrated_legacy"]["public_contract"]
            assert expected_refinement["target"] == outcomes["migrated_legacy"]["edge"]["callee"]
        legacy = data["legacy_c_export_refusals"][group]
        assert legacy == {"code": "ValidationFailed", "message": "C exports require an edition with native C ABI declarations",
                          "original_revision_still_accepted": True}
        for kind, message in NATIVE.items():
            assert set(rows[-1]["native"][kind]) == {"0", "3"}
            for denial in rows[-1]["native"][kind].values():
                assert denial == {"code": "InvalidArguments", "message": message}
                native_denials += 1
        results[group] = {"callers": outcomes, "native_build_refusals": rows[-1]["native"]}
    matrix = [[a["mapping"] == b["recovered"] for b in counted] for a in counted]
    for i, row in enumerate(matrix):
        assert row == [i == j for j in range(len(counted))]
    assert data["crossed_mapping_matrix"] == matrix
    return {"recovered_callers": results, "cold_imports_per_seed": len(counted),
            "payload_blob_checks_per_seed": blobs, "crossed_mappings_per_seed": len(counted) ** 2 - len(counted),
            "native_build_refusals_per_seed": native_denials}


def compare(first, second):
    result = examine(first)
    assert result == examine(second)
    for field in ("baseline", "server_sha256", "inputs", "git", "python", "strict_public_refinement",
                  "legacy_c_export_refusals", "old_caller_refusals", "public_commit_schema"):
        assert first[field] == second[field]
    varying = {}
    for family in EXPECTED:
        varying[family] = []
        for a, b in zip(first["histories"][family], second["histories"][family], strict=True):
            assert a["files"].keys() == b["files"].keys()
            files = sorted(key for key in a["files"] if a["files"][key] != b["files"][key])
            varying[family].append({"name": a["generation"]["name"], "file_names": files,
                                    "snapshot_differs": a["mapping"]["snapshot"] != b["mapping"]["snapshot"],
                                    "commit_differs": a["generation"]["commit"] != b["generation"]["commit"]})
    return result | {"cross_run_material_differences": varying}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("first", type=Path)
    parser.add_argument("second", type=Path)
    args = parser.parse_args()
    first, second = args.first.read_bytes(), args.second.read_bytes()
    result = compare(json.loads(first), json.loads(second))
    print(json.dumps(result | {"receipts_sha256": [sha256(source).hexdigest() for source in (first, second)]},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
