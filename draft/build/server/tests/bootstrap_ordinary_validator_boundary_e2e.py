"""Publish and cold-restore the exact named validator through ordinary MCP."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import shutil
import struct
from tempfile import TemporaryDirectory

from bootstrap_first_block_validator_leaves_e2e import (
    COMPONENT, DEPENDENCIES, EMPTY_CONTRACT, OWNER, PLAIN, PROVIDERS, STDLIB, TARGET,
    VALIDATOR, VALIDATOR_SOURCE, archive_files, archived_body, restore,
)
from bootstrap_spg_framing_e2e import MAGIC, independent_decoder
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from unified_first_block_e2e import open_workspace, package_tables
from unified_size_spelling_e2e import apply, digest, public_function
from unified_stdlib_vector_e2e import run_native_witness

ORDINARY_BODY = "8ebbc4d8c335ad8faf328f61436dca7c9d82c61b9781c724b5cee4140f768e65"
IMPLEMENTATION = "5534422dc4fc447b61e081b87a6bd5ca230683d5b72977663e695602c36a616a"
RECORD = "e538d5f69793d0e283a3dc3625f1fa288fecf4eea3c8d63a54f5886965da511f"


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


def operations(signature, source, target):
    changes = public_function(OWNER, "validator", signature, source)
    changes[0].update(target, provided_contract=EMPTY_CONTRACT)
    changes[1]["public_contract"] = EMPTY_CONTRACT
    changes[2].update(target)
    return changes


def refuse_edit(client, workspace, name, changes, reason=None):
    address = {"workspace_id": workspace["workspace_id"]}
    before = client.call("inspect_workspace", address)
    raw = client.call("inspect_spg", {**address, "mode": "raw"})["tables"]
    error = apply(client, workspace, name, changes, succeeds=False)
    if reason:
        assert reason in error["message"], error
    assert client.call("inspect_workspace", address) == before
    assert client.call("inspect_spg", {**address, "mode": "raw"})["tables"] == raw
    return error


def named_row(tables):
    row = tables["functions"][IMPLEMENTATION]
    assert row["bodyHash"] == ORDINARY_BODY
    assert row["implHash"] == digest("llmlang-implementation/v2", {
        "function_signature_hash": row["functionSignatureHash"], "body_hash": ORDINARY_BODY,
        "provided_contract_hash": EMPTY_CONTRACT, **TARGET,
    })
    text = row["canonicalBody"]
    assert isinstance(text, str), row
    for name in ("input", "callee_arity", "minimum", "maximum", "signed_ordinal", "block_start", "kinds"):
        assert name in text, name
    return row


def checked_subject(receipts):
    assert set(receipts) == {IMPLEMENTATION}, receipts
    receipt = receipts[IMPLEMENTATION]
    assert receipt["status"] == "CHECKED_LINKED_RUST", receipt
    subject = receipt["subject"]
    assert subject["implementation_hash"] == IMPLEMENTATION and subject["body_hash"] == ORDINARY_BODY
    assert subject["target"] == TARGET and subject["named_record_digest"] == RECORD
    assert subject["provided_contract_hash"] == EMPTY_CONTRACT
    assert subject["selected_exports"] == [f"{OWNER}.validator"]
    assert all(len(subject[key]) == 64 and int(subject[key], 16) for key in (
        "provider_rust", "rust_sha256", "validator_item", "source_correspondence",
    ))
    cap, layout, stride, reader = (PROVIDERS[name][1] for name in ("capacity", "layout", "stride", "signed_read"))
    edges = {caller: {call["callee_impl_hash"] for call in calls} for caller, calls in subject["resolved_calls"]}
    assert edges == {IMPLEMENTATION: {cap, layout, stride, reader},
                     cap: set(), layout: {stride, reader}, stride: set(), reader: set()}
    return receipt


def author(client, catalog, receipt, owner, *, stdlib=STDLIB):
    signature, portable, ordinary = candidates()
    untouched = create(client, OWNER)
    missing = refuse_edit(client, untouched, "missing-provider", [PLAIN, *operations(signature, ordinary, TARGET)])
    assert missing["code"] in ("ValidationFailed", "InvalidArguments"), missing

    restore(client, catalog, receipt, owner=owner)
    old = package_tables(client, OWNER)
    assert len(old["functions"]) == 26
    assert all(active in old["functions"] for _, active in PROVIDERS.values())
    workspace = open_workspace(client, OWNER)
    for name, source, target in (
        ("portable", portable, {}),
        ("stale-reader", ordinary.replace(*reversed(PROVIDERS["signed_read"])), TARGET),
        ("wrong-ordinal-guard", ordinary.replace("ordinal > 2_147_483_647", "ordinal > 2_147_483_648"), TARGET),
        ("ordinary-portable", ordinary, {}),
    ):
        refuse_edit(client, workspace, name, operations(signature, source, target))
    refuse_edit(client, workspace, "no-selected-linkage", operations(signature, ordinary, TARGET)[:1])

    workspace = apply(client, workspace, "linked-validator", operations(signature, ordinary, TARGET))
    assert workspace["identities"]["validator"] == IMPLEMENTATION, workspace
    address = {"workspace_id": workspace["workspace_id"]}
    staged = named_row(client.call("inspect_spg", {**address, "mode": "raw"})["tables"])
    assert package_tables(client, OWNER) == old
    verified = verify(client, workspace)
    evidence = checked_subject(verified["report"]["report"]["ordinary_frame_validator"])
    committed = publish(client, workspace)
    assert checked_subject(committed["ordinary_frame_validator"]) == evidence
    current = package_tables(client, OWNER)
    assert current["functions"] == {**old["functions"], IMPLEMENTATION: staged}
    assert committed["version_hash"] != COMPONENT and committed["imports"] == {"stdlib:native_package": stdlib}
    return committed, named_row(current), evidence


def bad_record(archive, destination):
    """Corrupt the exact validator block, leaving the other records untouched."""
    shutil.copytree(archive, destination)
    path = destination / "functions.dump"
    data = bytearray(path.read_bytes())
    decode = independent_decoder()
    offset = len(MAGIC)
    blocks = []
    while offset < len(data):
        compressed, _ = struct.unpack_from("<II", data, offset)
        end = offset + 40 + compressed
        payload = decode(MAGIC + data[offset:end])
        if IMPLEMENTATION.encode() in payload:
            assert b"block_start" in payload and b"signed_ordinal" in payload
            material = ["llmlang-ordinary-validator-preflight-record/v1", list(payload)]
            assert sha256(json.dumps(material, separators=(",", ":")).encode()).hexdigest() == RECORD
            blocks.append(end - 1)
        offset = end
    assert offset == len(data) and len(blocks) == 1
    data[blocks[0]] ^= 1
    path.write_bytes(data)


def witness(work, compiled, level):
    def frame(profile, *records):
        return [76, 83, ord(profile), 0] + [byte for record in records for byte in record]

    c = [ord("c"), 0, 0, 0, 0]
    call = [ord("C"), 0, 0, 1, 0]
    p = [ord("+"), 0, 1, 0, 0]
    test = [ord("t"), 1, 0, 0, 0]
    branch = [c, test, [ord("b"), 1, 5, 0, 0], c, [ord("r"), 3, 0, 0, 0]]
    cases = [(frame("1", *([c] * count)), 0, True) for count in (1, 2, 255, 256)]
    cases += [(data[:-1], arity, False) for data, arity, _ in cases]
    cases += [
        (frame("1", c, c, p), 0, True),
        (frame("X", test, c, p), 0, False),
        (frame("X", c, test, p), 0, False),
        (frame("W", c, c, call), 2, True),
        (frame("W", c, c, call), 1, False),
        (frame("W", c, call), 2, False),
        (frame("X", *branch, [ord("i"), 0, 0, 0, 0]), 0, True),
        (frame("X", *branch, [ord("i"), 3, 0, 0, 0]), 0, False),
        (frame("W", [ord("A"), 5, 6, 0, 0], c), 0, False),
        (frame("1", [ord("?"), 0, 0, 0, 0]), 0, False),
    ]
    symbol = compiled["exports"][f"{OWNER}.validator"]
    assert symbol == f"llmlang_source_{IMPLEMENTATION}"
    asserts = "\n".join(
        f"assert_eq!(validate(&{data!r}, {arity}), Ok({str(expected).lower()}));"
        for data, arity, expected in cases
    )
    run_native_witness(work, compiled, level, "ordinary-validator", f"""
use llmlang_native::{symbol} as validate;
fn main() {{
{asserts}
}}
""")
    return {"accepted": sum(expected for _, _, expected in cases),
            "rejected": sum(not expected for _, _, expected in cases)}


def replay(client, catalog, receipt, published, archive, corrupt, row, evidence, work):
    assert client.call("inspect_spg", {})["packages"] == []
    for name in DEPENDENCIES:
        package = catalog / "packages" / name / "@unified"
        prior = receipt["publications"][name]
        assert archive_files(package) == prior["archive_files"]
        actual = client.call("import_package", {"path": str(package)})
        assert all(actual[key] == prior[key] for key in ("version_hash", "imports"))

    before = client.call("inspect_spg", {})
    client.call("import_package", {"path": str(corrupt)}, succeeds=False)
    after = client.call("inspect_spg", {})
    assert before == after, (before, after)
    restored = client.call("import_package", {"path": str(archive)})
    assert all(restored[key] == published[key] for key in ("version_hash", "imports"))
    restored_evidence = checked_subject(restored["ordinary_frame_validator"])
    assert restored_evidence == evidence, (restored_evidence, evidence)
    assert named_row(package_tables(client, OWNER)) == row
    output = {}
    for level in (0, 3):
        compiled = client.call("build_package", {
            "package_name": OWNER, "target": "linux-x86_64", "optimize": level == 3,
            "expected_version_hash": published["version_hash"], "expected_imports": published["imports"],
        })
        linked = checked_subject(compiled["ordinary_frame_validator"])
        assert compiled["build_inputs"]["optimize"] == (level == 3)
        assert linked == evidence, (linked, evidence)
        assert linked["subject"]["rust_sha256"] == compiled["build_inputs"]["generated_source_sha256"]
        output[f"O{level}"] = {"evidence": linked["digest"], **witness(work, compiled, level)}
    return output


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
    server = args.server.resolve(strict=True)
    with TemporaryDirectory(prefix="ordinary-validator-publication-") as temporary:
        work = Path(temporary)
        with session(server, work / "author", shutdown_timeout=60) as client:
            published, row, evidence = author(client, catalog, receipt, owner)
        print(f"Committed named validator in {published['version_hash']}", flush=True)
        archive = Path(published["package_path"])
        corrupt = work / "corrupt" / OWNER / "@unified"
        bad_record(archive, corrupt)
        def cold(backend):
            state = work / backend
            with session(server, state, backend, shutdown_timeout=60) as client:
                observed = replay(client, catalog, receipt, published, archive,
                                  corrupt, row, evidence, state)
            print(f"Restored and executed the validator through {backend}", flush=True)
            return backend, observed

        with ThreadPoolExecutor(max_workers=2) as pool:
            observations = dict(pool.map(cold, ("file", "sqlite")))
        assert observations["file"] == observations["sqlite"]
        print(json.dumps({"version": published["version_hash"], "linked": evidence, "builds": observations},
                         indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
