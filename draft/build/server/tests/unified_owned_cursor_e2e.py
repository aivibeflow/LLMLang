"""Ordinary owned byte exits, cold named replay and native cursor lifetimes."""

import argparse
import json
from pathlib import Path
from tempfile import TemporaryDirectory

from bootstrap_fallible_output_e2e import SIGNATURE, SOURCE, TARGET
from bootstrap_ordinary_validator_boundary_e2e import refuse_edit
from mcp_e2e import local
from unified_bootstrap_guard_projector_e2e import current_spelling
from unified_compound_text_e2e import archived, stock_body
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from unified_first_block_e2e import package_tables
from unified_size_spelling_e2e import apply, digest, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_stdlib_vector_e2e import run_native_witness

PACKAGE = "owned_cursor"
POPS = '(output: "&mut Allocation<U8>") -> Option<U8>'
CURSOR = "(bytes: Allocation<U8>) -> Iterator<U8>"
FORWARD = "{ iterator::into_iter(bytes) }"
REVERSE = """{
    let mut remaining: Allocation<U8> = bytes;
    iterator::from_fn(move || -> Option<U8> {
        allocation::pop(&mut remaining)
    })
}"""
ARRAY = "{ let data: [U8; 3] = [4u8, 255u8, 0u8]; iterator::into_iter(data) }"
CASES = {
    "array": ("() -> Iterator<U8>", ARRAY, "into_iter"),
    "pop": (POPS, "{ allocation::pop(output) }", "allocation_pop"),
    "forward": (CURSOR, FORWARD, "into_iter"),
    "vector": ("(items: ByteVec) -> Iterator<U8>", "{ iterator::into_iter(items) }", "into_iter"),
    "reverse": (CURSOR, REVERSE, "from_fn"),
}

EXPECTED_BODIES = {
    "array": "ad18c67dd64a340c33bbe5e64db510ebe0c2ae28349e063dd4dc3d11ca66570e",
    "pop": "65683ea7397c6031edaa6ab0e59124147e1f463b24fa67339152c79e627f3bd3",
    "forward": "609be2b984a49cb6601fa9ea61a9e0241782b1c6810c085c90105de5a76ecfa8",
    "vector": "284385dee1bce6b1775bd47f67a4e0ebbe3ccc6f389d1e05f9f5919f1abdd216",
    "reverse": "75c8c84b97a18dad29b2ece13edc166b5f15033505276718bc515c8e6d4962c6"
}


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
    for namespace, operation, name in (
        ("iterator", "into_iter", "forward"),
        ("iterator", "from_fn", "reverse"),
        ("allocation", "pop", "reverse"),
        ("allocation", "pop", "pop"),
    ):
        shadow = create(client, namespace)
        changes = operations(operation, *CASES[name][:2])
        changes[1]["name"] = f"{namespace}.{operation}"
        refuse_edit(client, shadow, f"shadow-{name}-{operation}", [plain, *changes],
                    f"unshadowed {namespace}::{operation}")
    claim = {"op": "put_contract", "id": "claim",
             "rules": [{"kind": "ensures", "predicate": False}]}
    refuse_edit(client, workspace, "claim", [claim, *operations("bad", CURSOR, FORWARD, "claim")],
                "empty provided contract")
    renamed = REVERSE.replace("remaining", "pending")
    alternate = create(client, PACKAGE)
    alternate_row = apply(client, alternate, "renamed", [plain, *operations("reverse", CURSOR, renamed)])
    pin = alternate_row["identities"]["reverse"]
    tables = client.call("inspect_spg", {"workspace_id": alternate["workspace_id"]})["tables"]
    assert tables["functions"][pin]["canonicalBody"] == renamed
    portable = operations("bad", CURSOR, FORWARD)
    for key in TARGET:
        del portable[0][key]
    refuse_edit(client, workspace, "portable", [plain, *portable], "Linux x86-64")
    for key, signature, body in (
        ("size", "() -> Iterator<U8>", ARRAY.replace("U8; 3", "U8; 2")),
        ("unsized", "() -> Iterator<U8>", ARRAY.replace(": [U8; 3]", "")),
        ("inferred", "() -> Iterator<U8>", ARRAY.replace("4u8", "4")),
        ("next", CURSOR, "{ iterator::next(bytes) }"),
        ("generic", "<T>(bytes: Allocation<T>) -> Iterator<T>", FORWARD),
        ("wrong-element", CURSOR.replace("Iterator<U8>", "Iterator<U16>"), FORWARD),
        ("method", CURSOR, "{ bytes.into_iter() }"),
        ("borrow", CURSOR, "{ iterator::into_iter(&bytes) }"),
        ("twice", CURSOR, "{ let a = iterator::into_iter(bytes); iterator::into_iter(bytes) }"),
        ("implicit", CURSOR, REVERSE.replace(" -> Option<U8>", "")),
        ("loan", CURSOR, REVERSE.replace("move ", "")),
        ("wrong", CURSOR, REVERSE.replace("&mut remaining", "&mut bytes")),
        ("extra", CURSOR, REVERSE.replace("allocation::pop", "allocation::pop(&mut remaining); allocation::pop")),
        ("nonexclusive", POPS, "{ allocation::pop(&output) }"),
    ):
        refuse_edit(client, workspace, key, [plain, *operations("bad", signature, body)])
    signature, source, contract = stock_body("b2328050")
    rules = [{"kind": row["kind"], "predicate": row["predicate"]["expression"]}
             for row in archived("contract_rules") if row["contractHash"] == contract]
    changes = [plain, *operations("reserve", SIGNATURE, SOURCE),
               {"op": "put_contract", "id": "append_contract", "rules": rules},
               *operations("append", current_spelling(signature), current_spelling(source), "append_contract")]
    for name, (signature, source, _) in CASES.items():
        changes.extend(operations(name, signature, source))
    staged = apply(client, workspace, "owned-cursors", changes)
    assert staged["identities"]["reverse"] == pin
    checked = verify(client, staged)
    checks = checked["report"]["report"]["sequence_checks"]
    assert len([check for check in checks if check["implementation_hash"] == staged["identities"]["append"]
                and check["status"] == "VERIFIED"]) == 2
    return publish(client, staged), {name: staged["identities"][name] for name in ("reserve", "append", *CASES)}


def records(client, pins):
    functions = package_tables(client, PACKAGE)["functions"]
    for name, (_, source, kind) in CASES.items():
        row = functions[pins[name]]
        assert row["canonicalBody"].split() == source.split(), row
        body = row["semanticBody"]["body"]
        assert body["statements"][-1]["value"]["kind"] == kind, body
        if kind == "from_fn":
            pull = body["statements"][-1]["value"]["pull"]
            assert pull["captures"] == [{"id": 1, "mode": "owned"}]
            assert pull["parameters"] == [] and pull["result"] == "Option<U8>"
            assert pull["statements"] == [{"kind": "return", "value": {
                "kind": "allocation_pop", "owner": {"kind": "binding", "id": 1},
            }}]
        assert row["bodyHash"] == EXPECTED_BODIES[name]
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
        assert pins[name] == digest("llmlang-implementation/v2", {
            "function_signature_hash": row["functionSignatureHash"], "body_hash": row["bodyHash"],
            "provided_contract_hash": row["providedContractHash"], **TARGET,
        })
    return functions


def replay(client, work, archive, committed, pins, rows):
    assert not client.call("inspect_spg", {})["packages"]
    restored = client.call("import_package", {"path": str(archive)})
    assert restored["version_hash"] == committed["version_hash"]
    assert restored["imports"] == committed["imports"]
    assert records(client, pins) == rows
    witness = (Path(__file__).with_name("fixtures") / "owned_cursor_driver.rs").read_text()
    for name, pin in pins.items():
        witness = witness.replace(f"__{name}_symbol", f"llmlang_source_{pin}")
    stale = client.call("build_package", {
        "package_name": PACKAGE, "target": "linux-x86_64", "expected_version_hash": "f" * 64,
    }, succeeds=False)
    assert stale["code"] == "MissingDependency", stale
    outputs = {}
    for level in (0, 3):
        artifact = client.call("build_package", {
            "package_name": PACKAGE, "target": "linux-x86_64", "optimize": level == 3,
            "expected_version_hash": committed["version_hash"], "expected_imports": committed["imports"],
        })
        assert artifact["exports"] == {f"{PACKAGE}.{name}": f"llmlang_source_{pin}" for name, pin in pins.items()}
        run_native_witness(work, artifact, level, PACKAGE, witness)
        moved = f"""
fn main() {{
    let owner = llmlang_native::llmlang_source_{pins["reserve"]}(1, 7).unwrap().unwrap();
    let cursor = llmlang_native::llmlang_source_{pins["forward"]}(owner);
    let duplicate = llmlang_native::llmlang_source_{pins["reverse"]}(owner);
}}
"""
        run_native_witness(work, artifact, level, "moved", moved, expected_error="E0382")
        outputs[f"O{level}"] = artifact["build_inputs"]["generated_source_sha256"]
    assert records(client, pins) == rows
    return outputs


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("the replay requires Python assertions")
    server = args.server.resolve(strict=True)
    with TemporaryDirectory(prefix="owned-cursor-") as directory:
        work = Path(directory)
        with session(server, work / "author", shutdown_timeout=60) as client:
            committed, pins = author(client)
            row = records(client, pins)
            archive = clean_git_package(work / "archive", committed)
        outputs = {}
        for backend in ("file", "sqlite"):
            with session(server, work / backend, backend, shutdown_timeout=60) as client:
                outputs[backend] = replay(client, work / backend, archive, committed, pins, row)
        assert outputs["file"] == outputs["sqlite"], outputs
        print(json.dumps({"version_hash": committed["version_hash"], "pins": pins,
                          "bodies": {name: row[pins[name]]["bodyHash"] for name in CASES},
                          "native": outputs}, indent=2))


if __name__ == "__main__":
    main()
