"""Check byte vector ownership and exact generic and direct requirements via MCP."""

import argparse
from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory

from framing_identity_reference import IDENTITY, VECTORS
from mcp_e2e import local
from unified_compound_text_e2e import archived, stock_body
from unified_framing_vector_e2e import (
    BUILD, FRAMING, PLAIN, SHA, apply, author_providers, clean_git_package, create,
    digest, function, public_function, publish, raw, run_native_witness, session, source, verify,
)


def providers(client):
    builtin, _, specs, pins = author_providers(client)
    signature, body, contract = stock_body(VECTORS["stdlib.push_value"])
    rules = [{"kind": row["kind"], "predicate": row["predicate"]["expression"]}
             for row in archived("contract_rules") if row["contractHash"] == contract]
    changes = public_function("stdlib", "push_value", signature, body)
    for change in (changes[0], changes[2]):
        change.update(arch="x86_64", os="linux")
    changes[0]["provided_contract"] = changes[1]["public_contract"] = local("push")
    workspace = client.call("open_workspace", {"package_name": "stdlib"})
    staged = apply(client, workspace, "checked-push", [
        {"op": "put_contract", "id": "push", "rules": rules}, *changes,
    ])
    verify(client, staged)
    stdlib = publish(client, staged)
    pins["push_value"] = staged["identities"]["push_value"]
    requirements = vector_requirements(stdlib, specs, signature, rules)
    return builtin, stdlib, requirements, pins


def vector_requirements(stdlib, specs, signature, rules):
    requirements = [{"op": "put_import", "library": "stdlib", "type": "native_package",
                     "version": stdlib["version_hash"]}]
    for name, _, declaration, _, predicate in specs:
        requirements += [
            {"op": "put_contract", "id": name, "rules": [{"kind": "ensures", "predicate": predicate}]},
            {"op": "put_interface", "id": name + "_api", "name": f"stdlib.{name}",
             "signature": declaration, "public_contract": local(name)},
        ]
    requirements += [{"op": "put_contract", "id": "push", "rules": rules},
                     {"op": "put_interface", "id": "push_api", "name": "stdlib.push_value",
                      "signature": signature, "public_contract": local("push")}]
    return requirements


def author(client):
    builtin, stdlib, requirements, pins = providers(client)
    _, signature, body = source(FRAMING, SHA)
    project = apply(client, create(client, FRAMING), "raw-transform", [
        PLAIN, *public_function(FRAMING, "transform", signature, body.replace("Usize", "USize")),
    ])
    leaf = project["identities"]["transform"]
    old, signature, archived_body = source(FRAMING, IDENTITY)
    active = archived_body.replace(SHA, leaf).replace("Usize", "USize")
    apply(client, project, "missing-stdlib", [
        PLAIN, *function("identity", signature, active),
    ], succeeds=False)
    wrong = {**requirements[-1], "signature": requirements[-1]["signature"].replace("value: T", "value: U64")}
    assert wrong != requirements[-1]
    apply(client, project, "wrong-push", [
        *requirements[:-1], wrong, PLAIN, *function("identity", signature, active),
    ], succeeds=False)
    project = apply(client, project, "exact-providers", requirements)
    for label, before, after in (
        ("stale-direct", leaf, SHA),
        ("alias", "input, material", "input, input"),
        ("borrowed-destination", "push_value(output,", "push_value(domain,"),
        ("alphabet", "abcdef", "abcde"),
        ("wide-index", " & 15", " & 31"),
        ("return-borrow", "\n    output\n", "\n    material\n"),
    ):
        mutant = active.replace(before, after)
        assert mutant != active, label
        error = apply(client, project, label, [PLAIN, *function("identity", signature, mutant)], succeeds=False)
        assert error["code"] in ("InvalidArguments", "ValidationFailed"), error
    staged = apply(client, project, "checked-identity", [PLAIN, *function("identity", signature, active)])
    verify(client, staged)
    package = publish(client, staged)
    records = raw(client, FRAMING)
    pin = staged["identities"]["identity"]
    row = records[pin]
    assert pin == "ebd96af206276e6b92ec1bd12fa335fd88fe8f97918aa6f93a0aae4bc4ca0fb2"
    assert row["bodyHash"] == "e052d307abf25f6659bbf62769fcf6ded12638daefde2d361be8d4967c897b7c"
    assert pin == digest("llmlang-implementation/v2", {
        "function_signature_hash": old["functionSignatureHash"], "provided_contract_hash": old["providedContractHash"],
        "body_hash": row["bodyHash"], "arch": "x86_64", "os": "linux",
    })
    assert row["canonicalTextVersion"] == 1 and "let mut digest" in row["canonicalBody"]
    assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
    assert [ref["qualified_interface"] for ref in row["packageReferences"]] == list(VECTORS)
    assert leaf in row["canonicalBody"]
    for field in ("providedContractHash", "functionSignatureHash"):
        assert row[field] == old[field]
    print("identity", pin, row["bodyHash"], flush=True)
    return (builtin, stdlib, package), records, pins


def witness(work, built, level):
    symbol = built["exports"][f"{FRAMING}.identity"]
    cases = []
    for domain, material in [(b"", b""), (b"a", b"bc"), (b"ab", b"c"), (b"\xff\0", bytes(range(256)))]:
        expected = sha256(domain + b"\x002.5.8.1.1\0" + material).hexdigest()
        cases.append(f'assert_eq!(llmlang_native::{symbol}(&{list(domain)}, &{list(material)}).unwrap(), b"{expected}");')
    run_native_witness(work, built, level, "byte_builder", f"""
fn main() {{
    {''.join(cases)}
    assert!(llmlang_native::{symbol}(&[], &vec![0; 6291968]).unwrap().is_empty());
}}
""")


def exercise(server, work):
    target = {**BUILD, "package_name": FRAMING}
    with session(server, work / "author") as client:
        packages, records, pins = author(client)
        inputs = {level: client.call("build_package", {
            **target, "optimize": bool(level), "expected_version_hash": packages[-1]["version_hash"],
        })["build_inputs"] for level in (0, 3)}
    checkouts = [(p, clean_git_package(work / p["package_name"], p)) for p in packages]
    for backend in ("file", "sqlite"):
        with session(server, work / backend, backend) as client:
            client.call("import_package", {"path": str(checkouts[-1][1])}, succeeds=False)
            for p, checkout in checkouts:
                restored = client.call("import_package", {"path": str(checkout)})
                assert restored["version_hash"] == p["version_hash"]
            assert raw(client, FRAMING) == records
            for level, receipt in inputs.items():
                built = client.call("build_package", {
                    **target, "optimize": bool(level), "expected_build_inputs": receipt,
                })
                assert built["build_inputs"] == receipt
                selected = {binding["impl_hash"] for binding in receipt["bindings"]}
                assert {pins[name.split(".")[1]] for name in VECTORS} <= selected, receipt
                witness(work, built, level)
                print(f"{backend} O{level} checked identity and failure path", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory() as root:
        exercise(args.server.resolve(strict=True), Path(root))
