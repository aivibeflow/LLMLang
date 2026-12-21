"""Verify, restore, and exercise ordinary fallible output storage on Linux."""

import argparse
import json
from pathlib import Path
from tempfile import TemporaryDirectory

from bootstrap_ordinary_validator_boundary_e2e import refuse_edit
from mcp_e2e import local
from renderer_append_reservation_e2e import RUSTC_VERSION
from unified_bootstrap_guard_projector_e2e import current_spelling
from unified_compound_text_e2e import archived, stock_body
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from unified_first_block_e2e import package_tables
from unified_size_spelling_e2e import apply, digest, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_stdlib_vector_e2e import run_native_witness
from unified_utf8_transfer_e2e import DIRECT, SIGNATURE as CONVERT

PACKAGE = "bootstrap_fallible_output"
TARGET = {"arch": "x86_64", "os": "linux"}
SIGNATURE = '(bytes: USize, allocation_error: U8) -> {"result":["Allocation<U8>","U8"]}'
SOURCE = """{
    let reserved: Option<Allocation<U8>> = allocation::try_values(bytes);
    match reserved {
        Some(output) => Ok(output),
        None => Err(allocation_error),
    }
}"""


def operations(name, signature, source, contract="plain"):
    function, interface, binding = public_function(PACKAGE, name, signature, source)
    return [
        {**function, **TARGET, "provided_contract": local(contract)},
        {**interface, "public_contract": local(contract)},
        {**binding, **TARGET},
    ]


def author(client):
    workspace = create(client, PACKAGE)
    plain = {"op": "put_contract", "id": "plain", "rules": []}
    for name, before, after in (
        ("fatal", "allocation::try_values(bytes)", "allocation::values(bytes)"),
        ("lost-error", "Err(allocation_error)", "Err(0_u8)"),
        ("wrong-capacity", "try_values(bytes)", "try_values(bytes + 1)"),
        ("ignored-denial", "None => Err(allocation_error),", ""),
    ):
        mutated = SOURCE.replace(before, after, 1)
        assert mutated != SOURCE
        refuse_edit(client, workspace, name, [plain, *operations("reserve", SIGNATURE, mutated)],
                    "expected fallible byte reservation")
    signature, source, contract = stock_body("b2328050")
    rules = [{"kind": row["kind"], "predicate": row["predicate"]["expression"]}
             for row in archived("contract_rules") if row["contractHash"] == contract]
    staged = apply(client, workspace, "fallible-byte-output", [
        plain,
        *operations("reserve", SIGNATURE, SOURCE),
        {"op": "put_contract", "id": "append_contract", "rules": rules},
        *operations("append", current_spelling(signature), current_spelling(source), "append_contract"),
        *operations("convert", CONVERT, DIRECT),
    ])
    checked = verify(client, staged)
    verified = checked["report"]["report"]["sequence_checks"]
    assert len([check for check in verified if check["implementation_hash"] == staged["identities"]["append"]
                and check["status"] == "VERIFIED"]) == 2, checked
    committed = publish(client, staged)
    return committed, {name: staged["identities"][name] for name in ("reserve", "append", "convert")}


def check_record(client, pin):
    row = package_tables(client, PACKAGE)["functions"][pin]
    assert row["canonicalTextVersion"] == 1
    for fragment in ("reserved: Option<Allocation<U8>>", "try_values(bytes)",
                     "Some(output) => Ok(output)", "None => Err(allocation_error)"):
        assert fragment in row["canonicalBody"], row
    body = row["semanticBody"]["body"]
    assert body["statements"][0]["initializer"] == {
        "kind": "allocation_try_values", "capacity": {"kind": "binding", "id": 0},
    }, body
    arms = body["statements"][1]["arms"]
    assert [arm["pattern"]["kind"] for arm in arms] == ["some", "none"]
    assert [arm["statements"] for arm in arms] == [
        [{"kind": "return", "value": {"kind": "ok", "operand": {"kind": "binding", "id": 3}}}],
        [{"kind": "return", "value": {"kind": "err", "operand": {"kind": "binding", "id": 1}}}],
    ]
    assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
    assert pin == digest("llmlang-implementation/v2", {
        "function_signature_hash": row["functionSignatureHash"], "body_hash": row["bodyHash"],
        "provided_contract_hash": row["providedContractHash"], **TARGET,
    })
    return row


def replay(client, work, archive, committed, pins, row):
    assert not client.call("inspect_spg", {})["packages"]
    restored = client.call("import_package", {"path": str(archive)})
    expected = {key: committed[key] for key in ("version_hash", "imports")}
    assert {key: restored[key] for key in expected} == expected
    assert check_record(client, pins["reserve"]) == row
    before = package_tables(client, PACKAGE)
    fixture = Path(__file__).with_name("fixtures") / "bootstrap_fallible_output_driver.rs"
    witness = fixture.read_text()
    for name, pin in pins.items():
        witness = witness.replace(f"__{name}_symbol", f"llmlang_source_{pin}")
    outputs = {}
    for level in (0, 3):
        artifact = client.call("build_package", {
            "package_name": PACKAGE, "target": "linux-x86_64", "optimize": level == 3,
            "expected_version_hash": expected["version_hash"], "expected_imports": expected["imports"],
        })
        assert artifact["exports"] == {f"{PACKAGE}.{name}": f"llmlang_source_{pin}" for name, pin in pins.items()}
        assert artifact["build_inputs"]["optimize"] == (level == 3)
        assert artifact["build_inputs"]["rustc"] == RUSTC_VERSION
        run_native_witness(work, artifact, level, PACKAGE, witness)
        outputs[f"O{level}"] = artifact["build_inputs"]["generated_source_sha256"]
    assert package_tables(client, PACKAGE) == before
    return outputs


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("the replay requires Python assertions")
    server = args.server.resolve(strict=True)
    with TemporaryDirectory(prefix="bootstrap-fallible-output-") as directory:
        work = Path(directory)
        with session(server, work / "author", shutdown_timeout=60) as client:
            committed, pins = author(client)
            row = check_record(client, pins["reserve"])
            archive = clean_git_package(work / "archive", committed)
        outputs = {}
        for backend in ("file", "sqlite"):
            with session(server, work / backend, backend, shutdown_timeout=60) as client:
                outputs[backend] = replay(client, work / backend, archive, committed, pins, row)
        assert outputs["file"] == outputs["sqlite"], outputs
        print(json.dumps({"version_hash": committed["version_hash"], "pins": pins, "native": outputs}, indent=2))


if __name__ == "__main__":
    main()
