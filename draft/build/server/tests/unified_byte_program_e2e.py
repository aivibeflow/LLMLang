"""Publish and replay typed byte transforms and direct callers through MCP."""

import argparse
from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory

from unified_framing_vector_e2e import (
    BUILD, CHECK_DIGEST, FRAMING, PLAIN, SHA, apply, clean_git_package, create,
    digest, public_function, publish, raw, run_native_witness, session, source, verify,
)


COPY = """{
    if slice::len(input) != 8 || slice::len(output) != 8 { return false; }
    let mut cursor: USize = 0;
    while cursor < 8 {
        output[cursor] = input[7 - cursor];
        cursor += 1;
    }
    true
}"""


def author(client):
    project = create(client, FRAMING)
    original, signature, old = source(FRAMING, SHA)
    body = old.replace(": Usize", ": USize")
    assert body != old
    for label, before, after in (
        ("old-size", ": USize", ": Usize"),
        ("output-range", "len(output) != 32", "len(output) != 31"),
        ("overshift", "x << 25", "x << 32"),
        ("stride", "position += 64", "position += 63"),
        ("counter", "byte += 1", "byte += 0"),
        ("word-overflow", "length > 6291968", "length > 9223372036854775807"),
        ("shared-write", "output[byte] =", "input[byte] ="),
        ("wrong-width", "value: U8", "value: U32"),
        ("array-range", "lane < 64", "lane < 65"),
    ):
        mutant = body.replace(before, after, 1)
        assert mutant != body
        error = apply(client, project, label, [
            PLAIN, *public_function(FRAMING, "transform", signature, mutant),
        ], succeeds=False)
        assert error["code"] in ("InvalidArguments", "ValidationFailed"), (label, error)
    staged = apply(client, project, "two-transforms", [
        PLAIN, *public_function(FRAMING, "transform", signature, body),
        *public_function(FRAMING, "reverse", signature, COPY),
    ])
    leaf = staged["identities"]["transform"]
    reverse = staged["identities"]["reverse"]
    _, check_signature, archived = source(FRAMING, CHECK_DIGEST)
    caller = archived.replace(SHA, leaf)
    assert archived != caller
    for label, bad in (
        ("old-pin", archived),
        ("wrong-contract", caller.replace(original["providedContractHash"], "0" * 64)),
        ("shared-output", caller.replace("&mut actual", "&actual")),
        ("short-view", caller.replace("actual[..]", "actual[1..]")),
        ("alias", caller.replace("input, &mut actual", "actual, &mut actual")),
    ):
        assert bad != caller
        error = apply(client, staged, label, [
            PLAIN, *public_function(FRAMING, "matches", check_signature, bad),
        ], succeeds=False)
        assert error["code"] in ("InvalidArguments", "ValidationFailed"), (label, error)
    staged = apply(client, staged, "exact-caller", [
        PLAIN, *public_function(FRAMING, "matches", check_signature, caller),
    ])
    verify(client, staged)
    package = publish(client, staged)
    records = raw(client, FRAMING)
    caller_pin = staged["identities"]["matches"]
    assert set(records) == {leaf, reverse, caller_pin}
    for pin, row in records.items():
        ast = row["semanticBody"]
        assert row["canonicalTextVersion"] == 1 and row["implHash"] == pin
        assert row["providedContractHash"] == original["providedContractHash"]
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", ast)
        assert pin == digest("llmlang-implementation/v2", {
            "function_signature_hash": row["functionSignatureHash"], "body_hash": row["bodyHash"],
            "provided_contract_hash": row["providedContractHash"],
        })
        assert ast["body"]["kind"] == "checked_byte_program"
        print({leaf: "transform", reverse: "reverse", caller_pin: "matches"}[pin], pin, row["bodyHash"], flush=True)
    assert leaf == "1860f6b1025b983962c2cd3b745da0d0bdd7ced47e9f19ed3254f76c28ec868c"
    assert records[leaf]["bodyHash"] == "5e7b58221b8c51756ada095f0315a4b91274cffa63ee50cd66c441903c9a42d5"
    assert caller_pin == "7d816a69d277abd47511c8aa0049d757e293013e51927fe5171fb1b8a71189f8"
    assert records[caller_pin]["bodyHash"] == "e5b3052a243d48944db55976ab8599b52540b4429bd3a468660432e18d592121"
    assert records[leaf]["functionSignatureHash"] == original["functionSignatureHash"]
    assert "let padded_length" in records[leaf]["canonicalBody"]
    assert "let mut cursor: USize" in records[reverse]["canonicalBody"]
    assert leaf in records[caller_pin]["canonicalBody"]
    return package, records


def witness(work, built, level):
    cases = []
    for length in (*range(130), 255, 256, 4096, 6291968):
        data = (bytes(range(256)) * (length // 256 + 1))[:length]
        cases.append(f"({length}, {list(sha256(data).digest())})")
    transform, matches, reverse = (built["exports"][f"{FRAMING}.{name}"]
                                   for name in ("transform", "matches", "reverse"))
    run_native_witness(work, built, level, "checked_bytes", f"""
fn main() {{
    let input = (0..6291969).map(|n| n as u8).collect::<Vec<_>>();
    for (length, expected) in [{','.join(cases)}] {{
        let source = &input[..length];
        let mut storage = [33u8; 34];
        assert!(llmlang_native::{transform}(source, &mut storage[1..33]).unwrap());
        assert_eq!(&storage[1..33], &expected);
        assert_eq!((storage[0], storage[33]), (33, 33));
        assert!(llmlang_native::{matches}(source, &expected).unwrap());
        assert!(!llmlang_native::{matches}(source, &expected[..31]).unwrap());
    }}
    let mut dst = [55u8; 32];
    assert!(!llmlang_native::{transform}(&input, &mut dst).unwrap());
    assert!(!llmlang_native::{transform}(&[], &mut dst[..31]).unwrap());
    assert_eq!(dst, [55; 32]);
    assert!(llmlang_native::{reverse}(&input[..8], &mut dst[..8]).unwrap());
    assert_eq!(&dst[..8], &[7,6,5,4,3,2,1,0]);
}}
""")


def exercise(server, work):
    target = {**BUILD, "package_name": FRAMING}
    with session(server, work / "author") as client:
        package, records = author(client)
        inputs = {level: client.call("build_package", {
            **target, "optimize": bool(level), "expected_version_hash": package["version_hash"],
        })["build_inputs"] for level in (0, 3)}
    checkout = clean_git_package(work / "published", package)
    for backend in ("file", "sqlite"):
        with session(server, work / backend, backend) as client:
            restored = client.call("import_package", {"path": str(checkout)})
            assert restored["version_hash"] == package["version_hash"]
            assert raw(client, FRAMING) == records
            for level, receipt in inputs.items():
                built = client.call("build_package", {
                    **target, "optimize": bool(level), "expected_build_inputs": receipt,
                })
                assert built["build_inputs"] == receipt
                witness(work, built, level)
                print(f"{backend} O{level} checked 134 digest cases, caller and reverse", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory() as root:
        exercise(args.server.resolve(strict=True), Path(root))
