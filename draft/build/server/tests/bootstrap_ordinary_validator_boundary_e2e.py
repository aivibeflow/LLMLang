"""Check the exact validator refusal against an ordinary cold MCP catalog."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
from tempfile import TemporaryDirectory

from bootstrap_first_block_validator_leaves_e2e import (
    COMPONENT, EMPTY_CONTRACT, OWNER, PROVIDERS, STDLIB, TARGET, VALIDATOR,
    VALIDATOR_BODY_HASH, VALIDATOR_SOURCE, archive_files, archived_body, build, restore,
)
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import session
from unified_first_block_e2e import open_workspace, package_tables
from unified_size_spelling_e2e import apply, digest, public_function

ORDINARY_BODY = "8ebbc4d8c335ad8faf328f61436dca7c9d82c61b9781c724b5cee4140f768e65"
RECORD = "e538d5f69793d0e283a3dc3625f1fa288fecf4eea3c8d63a54f5886965da511f"
PROOF_GAP = {
    "status": "REFUSED",
    "code": "ValidationFailed",
    "message": "the frame validator requires checked ordinary package linkage and named publication evidence",
}


def candidates():
    signature, portable = archived_body(VALIDATOR)
    for old, active in PROVIDERS.values():
        portable = portable.replace(old, active)
    assert sha256(portable.encode()).hexdigest() == VALIDATOR_SOURCE

    capacity = ', '.join(f'"{pin}"' for pin in (PROVIDERS["capacity"][1], EMPTY_CONTRACT))
    original = f"""match (
        call({capacity}, 9_i32, size),
        call({capacity}, size, 1284_i32),
    ) {{
        (Ok(1), Ok(1)) => (),
        _ => return false,
    }}"""
    ordered = f"""let minimum = call({capacity}, 9_i32, size);
    let maximum = call({capacity}, size, 1284_i32);
    if minimum != 1_i32 {{ return false; }}
    if maximum != 1_i32 {{ return false; }}"""
    assert portable.count(original) == 1
    ordinary = portable.replace(original, ordered, 1)

    stride = ', '.join(f'"{pin}"' for pin in (PROVIDERS["stride"][1], EMPTY_CONTRACT))
    original = f"""let offset = match call({stride}, index as I32) {{
            Ok(value) if value >= 0 => value as USize,
            _ => return false,
        }};"""
    guarded = f"""let ordinal = index;
        if ordinal > 2_147_483_647 {{ return false; }}
        let signed_ordinal = ordinal as I32;
        let signed = call({stride}, signed_ordinal);
        if signed < 0_i32 {{ return false; }}
        let offset = signed as USize;"""
    assert ordinary.count(original) == 1 and ordinary.count("input, offset as I32);") == 1
    ordinary = ordinary.replace(original, guarded, 1).replace("input, offset as I32);", "input, signed);", 1)
    return signature, portable, ordinary


def check_body(client, workspace, name, signature, source, target, tables):
    before = client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})
    operations = public_function(OWNER, "validator", signature, source)
    function, interface, binding = operations
    function.update(target, provided_contract=EMPTY_CONTRACT)
    interface["public_contract"] = EMPTY_CONTRACT
    binding.update(target)
    error = apply(client, workspace, name, operations, succeeds=False)
    address = {"workspace_id": workspace["workspace_id"]}
    assert client.call("inspect_workspace", address) == before
    assert client.call("inspect_spg", {**address, "mode": "raw"})["tables"] == tables
    return error


def exercise(client, catalog, receipt, owner):
    assert client.call("inspect_spg", {})["packages"] == []
    restore(client, catalog, receipt, owner=owner)
    published = package_tables(client, OWNER)
    assert len(published["functions"]) == 26
    assert all(active in published["functions"] for _, active in PROVIDERS.values())

    signature, portable, ordinary = candidates()
    workspace = open_workspace(client, OWNER)
    tables = client.call("inspect_spg", {"workspace_id": workspace["workspace_id"], "mode": "raw"})["tables"]
    source_cases = (
        ("portable", portable, {}, VALIDATOR_BODY_HASH),
        ("linux-ordinary", ordinary, TARGET, ORDINARY_BODY),
        ("stale-reader", ordinary.replace(*reversed(PROVIDERS["signed_read"])), TARGET, None),
        ("wrong-ordinal-guard", ordinary.replace("ordinal > 2_147_483_647", "ordinal > 2_147_483_648"), TARGET, None),
        ("ordinary-portable", ordinary, {}, None),
    )
    results = {}
    for label, source, target, body_hash in source_cases:
        error = check_body(client, workspace, label, signature, source, target, tables)
        result = error.get("verification", {}).get("frame_validator", {})
        if body_hash is None:
            assert not result, error
            results[label] = {"code": error["code"], "message": error["message"]}
            continue
        assert (error["code"], error["message"]) == (
            "InvalidArguments", "frame validator whole-body verification is required",
        ), error
        assert result["body_hash"] == body_hash and result["signature"] == signature
        assert result["status"] == "REQUIRES_WHOLE_BODY_VERIFICATION"
        assert result["provided_contract_hash"] == EMPTY_CONTRACT
        assert result["target"] == {"arch": "", "os": "", **target}
        expected_pins = [PROVIDERS[key][1] for key in ("capacity", "capacity", "layout", "stride", "signed_read")]
        assert [row["implementation_hash"] for row in result["call_sites"]] == expected_pins
        assert all(row["required_contract_hash"] == EMPTY_CONTRACT for row in result["call_sites"])
        assert len(result["providers"]) == 4
        assert {row["implementation_hash"] for row in result["providers"]} == set(expected_pins)
        for row in result["providers"]:
            provider = published["functions"][row["implementation_hash"]]
            assert row["body_hash"] == provider["bodyHash"]
            assert row["function_signature_hash"] == provider["functionSignatureHash"]
            assert row["provided_contract_hash"] == provider["providedContractHash"] == EMPTY_CONTRACT
        results[label] = {"body_hash": body_hash, "message": error["message"], "target": result["target"]}
        if label == "linux-ordinary":
            boundary = result["whole_body_boundary"]
            projection = boundary["projection"]
            assert projection["status"] == "PROJECTED" and projection["schema_version"] == 1
            assert len(projection["digest"]) == 64 and int(projection["digest"], 16)
            assert projection["entry"]["source"] == "/body/statements/0"
            assert projection["entry"]["value"]["op"] == "entry_length"
            loan = projection["entry"]["value"]["loan"]
            assert loan["shared_argument"] == 0 and loan["usize_bits"] == 64
            assert loan["element"] == "u8" and loan["borrow"] == "shared"
            assert loan["binding"] == projection["entry"]["id"]
            narrowing = projection["entry_narrowing"]
            assert narrowing["source"] == "/body/statements/2/initializer"
            assert narrowing["obligation"]["length"] == loan
            assert narrowing["obligation"]["fallthrough"]["guard_result"] is False
            assert narrowing["interval"] == {"minimum": 0, "maximum": 2147483647}
            assert [loop["statement"] for loop in projection["loops"]] == [
                "/body/statements/23", "/body/statements/23/body/24/then_branch/0",
            ]
            assert all(loop["guard"] == "less" and loop["checked_increment"] == 1
                       for loop in projection["loops"])
            assert len(projection["dispatch"]["arms"]) == 25
            assert projection["dispatch"]["final_return"] == "/body/statements/24"
            counts = projection["obligation_sites"]
            assert counts["provider_conformance_and_return"] == 5
            assert counts["read_bounds"] + counts["write_bounds"] == 26
            assert counts["checked_arithmetic"] == 17 and counts["conversion_range"] == 9
            assert counts["boolean_outcome"] == 14
            assert all(counts[f"loop_{kind}"] == 2
                       for kind in ("initialization", "preservation", "exit", "decrease"))
            source_vcs = projection["source_verification"]
            assert source_vcs["status"] == "CHECKED_SOURCE"
            assert len(source_vcs["digest"]) == 64 and int(source_vcs["digest"], 16)
            deductions = source_vcs["deductions"]
            assert deductions["scope"] == "typed source safety and normal Boolean return"
            assert deductions["premise"] == "well_formed_shared_u8_slice_with_64_bit_usize_extent"
            evidence = projection["correspondence"]
            assert evidence["status"] == "CHECKED_ORDERED_CORRESPONDENCE"
            assert len(evidence["digest"]) == 64 and int(evidence["digest"], 16)
            assert evidence["entry_and_record_geometry"] == "CHECKED"
            assert evidence["checked"]["calls"] == 5
            assert evidence["checked"]["obligations"] == sum(counts.values())
            transition = projection["dispatch_transition"]
            assert transition["status"] == "CHECKED_CONDITIONAL_TRANSITIONS"
            assert len(transition["digest"]) == 64 and int(transition["digest"], 16)
            assert len(transition["law_source_digest"]) == 64 and int(transition["law_source_digest"], 16)
            assert transition["checked"]["record_origin"] == "/body/statements/23/body/3/initializer"
            assert transition["checked"]["checked_ordered_arms"] == 25
            dispatch = "/body/statements/23/body/22/statements"
            assert transition["checked"]["checked_payloads"] == [
                f"{dispatch}/{arm}" for arm in range(1, 26)
            ]
            assert transition["checked"]["continuation"] == "/body/statements/23/body/24"
            composition = projection["entry_composition"]
            assert composition["status"] == "CHECKED_ENTRY_COMPOSITION"
            for key in ("digest", "law_source_digest"):
                assert len(composition[key]) == 64 and int(composition[key], 16)
            initial = composition["checked"]
            assert initial["shared_input"] == 0 and initial["entry"] == "/body/statements/23"
            assert initial["header_reads"] == [2, 2, 2, 2, 2, 0, 1, 2, 3, 3, 3]
            assert initial["visible_values_at_entry"] == 0 and not initial["active_scope_at_entry"]
            assert initial["cells_per_array"] == 256 and initial["layout_edges"] == 256
            assert initial["record_offsets"] == 32896 and initial["exit"] == "/body/statements/24"
            rust = projection["rust_emission"]
            assert rust["status"] == "CHECKED_CANDIDATE_ITEM"
            for key in ("digest", "item_digest"):
                assert len(rust[key]) == 64 and int(rust[key], 16)
            assert rust["checked"]["provider_calls"] == 5
            assert rust["checked"]["stores"] == 3
            assert rust["checked"]["loops"] == 2
            assert rust["checked"]["returns"] == 14
            expected = [
                ([0, 8], [0, 1], 5),
                ([9, 1284], [1, 1], None),
                ([1285, 2**31 - 1], [1, 0], 6),
                ([2**31, 2**64 - 1], None, 1),
            ]
            assert deductions["entry_partitions"] == [
                {
                    "length": length,
                    "continues": reject_at is None,
                    "ordered_capacity_results": values,
                    "returned": None if reject_at is None else {
                        "source": f"/body/statements/{reject_at}/then_branch/0",
                        "value": False,
                    },
                }
                for length, values, reject_at in expected
            ]
            record_counts = range(1, 257)
            assert deductions["layout_continuations"] == len(record_counts)
            assert deductions["record_entries"] == sum(record_counts)
            assert deductions["layout"]["oracle_cases"] == 258 * 1286
            assert deductions["source_calls_replayed"] == [
                "/body/statements/15/condition/left",
                "/body/statements/23/body/3/initializer",
                "/body/statements/23/body/6/initializer",
                "/body/statements/3/initializer",
                "/body/statements/4/initializer",
            ]
            assert deductions["possible_stores"] == [
                "/body/statements/23/body/22/statements/10/then_branch/0",
                "/body/statements/23/body/24/then_branch/0/body/0",
                "/body/statements/23/body/25",
            ]
            assert projection["dispatch"]["final_return"] in deductions["possible_returns"]
            assert boundary["proof"] == PROOF_GAP
            assert boundary["storage"]["status"] == "REFUSED" and "comparison-only" in boundary["storage"]["message"]
            assert result["canonical_record_digest"] == RECORD
            residual = result["vir_prefix"]["first_unprojected_statement"]
            assert residual == "/body/statements/16"
            assert result["implementation_hash"] == digest("llmlang-implementation/v2", {
                "function_signature_hash": result["function_signature_hash"], "body_hash": ORDINARY_BODY,
                "provided_contract_hash": EMPTY_CONTRACT, **TARGET,
            })
            results[label].update(boundary=boundary, implementation_hash=result["implementation_hash"],
                                  canonical_record_digest=RECORD, structural_residual=residual,
                                  providers=result["providers"], call_sites=result["call_sites"])

    # Verification and commit are still usable for the original workspace.
    verify(client, workspace)
    previous = publish(client, workspace)
    assert previous["version_hash"] == COMPONENT and previous["imports"] == {"stdlib:native_package": STDLIB}
    assert package_tables(client, OWNER)["functions"] == published["functions"]
    outputs = {}
    for level in (0, 3):
        compiled = build(client, level)
        assert f"{OWNER}.validator" not in compiled["exports"]
        assert all(binding["impl_hash"] != results["linux-ordinary"]["implementation_hash"]
                   for binding in compiled["build_inputs"]["bindings"])
        outputs[f"O{level}"] = compiled["build_inputs"]["generated_source_sha256"]
    return {"attempts": results, "verified_and_committed_owner": COMPONENT, "native_source": outputs}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("catalog", type=Path, help="first-block dependency receipt with its 26-row compiler archive")
    parser.add_argument("--leaves", type=Path, help="separately retained 26-row validator-provider receipt")
    args = parser.parse_args()
    if not __debug__:
        parser.error("the replay requires Python assertions")
    catalog = args.catalog.resolve(strict=True)
    receipt = json.loads((catalog / "replay.json").read_text())
    assert receipt["schema"] == "llmlang-first-block-regeneration/v1" and receipt["target"] == TARGET
    owner = None
    if args.leaves:
        leaves = args.leaves.resolve(strict=True)
        leaf_receipt = json.loads((leaves / "replay.json").read_text())
        assert leaf_receipt["schema"] == "llmlang-first-block-validator-leaves/v1"
        assert leaf_receipt["target"] == TARGET
        assert leaf_receipt["provider_pins"] == {name: pin for name, (_, pin) in PROVIDERS.items()}
        archive = leaves / "packages" / OWNER / "@unified"
        publication = leaf_receipt["publication"]
        assert archive_files(archive) == publication["archive_files"]
        owner = (archive, publication)
    else:
        publication = receipt["publications"][OWNER]
    assert publication["version_hash"] == COMPONENT
    with TemporaryDirectory(prefix="ordinary-validator-boundary-") as work:
        observations = {}
        for backend in ("file", "sqlite"):
            with session(args.server.resolve(strict=True), Path(work) / backend, backend, shutdown_timeout=60) as client:
                observations[backend] = exercise(client, catalog, receipt, owner)
    assert observations["file"] == observations["sqlite"]
    print(json.dumps(observations, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
