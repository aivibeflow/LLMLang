"""Independently compare exact stored layout, receiver, observer proof and native values."""
import argparse
import json
from pathlib import Path
import re


VALUES = {"left": 0x1234, "right": 0x4321}
MISSING_MODEL = "exact field operations require an admitted state and cleanup model"


def parameter(signature):
    matched = re.fullmatch(r"\(receiver: (\{.*\})\) -> U16", signature["function_signature_content"])
    assert matched, signature
    return json.loads(matched[1])


def check_storage(storage):
    record = storage["structure"]["canonical_declaration"]
    assert record["fields"] == [{"name": field, "type": "U16"} for field in VALUES]
    geometry = {}
    for layout, data in storage["layouts"].items():
        descriptor = data["layout"]["layout_descriptor"]
        expected = ({} if layout == "host" else {field: {"byte_order": "net"} for field in VALUES})
        assert descriptor.get("fields", {}) == expected
        assert descriptor["size"] == descriptor["array_stride"] == 4
        assert descriptor["alignment"] == 2 and descriptor["field_offsets"] == [0, 2]
        assert data["layout"]["struct_impl_hash"] == storage["structure"]["struct_impl_hash"]
        assert data["kind"]["layout_hash"] == data["layout"]["layout_hash"]
        geometry[layout] = data["kind"]
    assert geometry["host"]["layout_hash"] != geometry["network"]["layout_hash"]
    assert geometry["host"]["type_hash"] != geometry["network"]["type_hash"]
    return record


def summarize(raw):
    result = {}
    for layout, row in raw["layouts"].items():
        record = check_storage(row["storage"])
        noncopy = row["noncopy"]
        control_record = check_storage(noncopy["storage"])
        assert record["copy_policy"] == "copyable"
        assert control_record == {**record, "copy_policy": "forbidden"}
        assert noncopy["identities"]["pair"] != row["types"]["pair"]
        assert row["reserved"] == {"code": "ValidationFailed",
                                   "message": "exact field operations require a regular synchronous Linux x86-64 function"}
        wrong_layout = row["wrong_layout"]
        other = "network" if layout == "host" else "host"
        assert parameter(wrong_layout["offered_receiver"]) == {"type_hash": row["types"][f"{other}_type"]}
        for refused in (wrong_layout, noncopy):
            assert refused["stage"] == "apply_change_set"
            assert refused["error"] == {"code": "ValidationFailed", "message": MISSING_MODEL}

        good = {}
        for provider, expected in VALUES.items():
            type_hash = row["types"][f"{layout}_type"]
            layout_hash = row["types"][f"{layout}_layout"]
            assert parameter(row["signatures"][provider]) == {"type_hash": type_hash}
            proof = row["proofs"][provider]
            assert proof["type_hash"] == proof["root_type_hash"] == type_hash
            assert proof["layout_hash"] == proof["root_layout_hash"] == layout_hash
            assert proof["struct_impl_hash"] == proof["root_struct_impl_hash"] == row["types"]["pair"]
            assert proof["contract_hash"] == row["types"]["invariant"]
            assert proof["callee_impl_hash"] == row["types"][provider]
            assert proof["required_contract_hash"] == row["types"]["plain"]
            assert proof["status"] == "VERIFIED" and proof["check_boundary"] == "observation"
            assert proof["reads"] == [[provider]] and proof["state"] == VALUES
            builds = row["native"][provider]
            assert [(build["optimize"], build["value"], build["verification"]) for build in builds] == [
                (False, expected, "unchecked"), (True, expected, "unchecked"),
            ]
            assert all(len(build["elf_sha256"]) == 64 for build in builds)
            good[provider] = {"exact_call": proof["callee_impl_hash"], "reads": proof["reads"], "logical_value": expected}
        assert row["proofs"]["left"]["implementation_hash"] != row["proofs"]["right"]["implementation_hash"]
        assert len(set(row["version_snapshots"])) == 2
        failure = row["bad_unread"]
        bad = failure["evidence"]
        good_left = row["proofs"]["left"]
        assert failure["kind"] == "state-invariant-on-observation"
        assert bad["status"] == "REJECTED"
        assert bad["reads"] == [["left"]] and bad["state"] == {"left": VALUES["left"], "right": 0}
        assert all(bad[key] == good_left[key] for key in ("contract_hash", "callee_impl_hash",
                                                        "type_hash", "layout_hash", "rule_hash"))
        result[layout] = {"declaration": row["types"]["pair"], "selected_type": row["types"][f"{layout}_type"],
                          "selected_layout": row["types"][f"{layout}_layout"], "providers": good,
                          "invalid_unread_field": failure["kind"], "wrong_layout_disposition": wrong_layout["stage"],
                          "noncopy_disposition": noncopy["stage"]}
    assert result["host"]["declaration"] == result["network"]["declaration"]
    assert result["host"]["selected_type"] != result["network"]["selected_type"]
    assert result["host"]["selected_layout"] != result["network"]["selected_layout"]
    return result


if __name__ == "__main__":
    arg = argparse.ArgumentParser(description=__doc__)
    arg.add_argument("receipts", type=Path, nargs=2)
    args = arg.parse_args()
    first, second = [summarize(json.loads(path.read_text())) for path in args.receipts]
    assert first == second
    print(json.dumps(first, sort_keys=True, indent=2))
