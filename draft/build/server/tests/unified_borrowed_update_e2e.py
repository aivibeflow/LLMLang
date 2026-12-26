"""An exact local append provider, a complete mutable reborrow and a post-call update."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from unified_cycle_e2e import verify, publish
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply, binding, digest, public_function
from unified_stdlib_byte_sequence_e2e import (
    PACKAGE, UPDATE, UPDATE_RULE, BUILD, clean_git_package, fixture, operations,
)
from unified_stdlib_vector_e2e import run_native_witness
from unified_owned_byte_vec_e2e import COPY_CONTRACT, MOVE, PLAIN, SIGNATURES, copy_function


def inspect(client):
    return client.call("inspect_spg", {"package_name": PACKAGE, "mode": "raw"})["tables"]


def author(client):
    _, signature, source = fixture("append_byte", UPDATE)
    leaf = operations("append_byte", signature, source, UPDATE_RULE)
    # The leaf is private. The export must bring its provider into the selected graph.
    ws = apply(client, create(client, PACKAGE), "leaf", [
        *leaf[:2], COPY_CONTRACT, *copy_function(PACKAGE), PLAIN,
        *public_function(PACKAGE, "move_bytes", SIGNATURES["move"], MOVE),
    ])
    writer, required = (ws["identities"][name] for name in ("append_byte", "append_byte_rule"))
    body = f"""{{
        let written = call("{writer}", "{required}", &mut dst[..], prefix, 0u8);
        if written != prefix {{ dst[prefix] += byte; }}
        written
    }}"""
    def edits(text):
        return operations("append_with_loan", signature, text, UPDATE_RULE)

    ws = apply(client, ws, "borrow", edits(body))
    pin = ws["identities"]["append_with_loan"]
    print("staged", pin, writer)
    other = body.replace("written", "next").replace("+= byte", "= dst[prefix] + byte")
    same = apply(client, ws, "expanded", edits(other)[:2])
    assert same["identities"]["append_with_loan"] == pin
    ws = same
    for key, original, replacement in [
        ("shared", "&mut dst[..]", "&dst[..]"),
        ("partial", "dst[..]", "dst[..prefix]"),
        ("alias", "prefix, 0u8", "prefix, dst[prefix]"),
        ("extent", "written != prefix", "prefix <= slice::len(dst)"),
        ("past_end", "dst[prefix]", "dst[written]"),
        ("early", "if written != prefix", "if written == prefix"),
        ("overflow", "0u8", "1u8"),
        ("width", "0u8", "0u16"),
        ("stale", required, "1" * 64),
        ("absent", writer, "2" * 64),
        ("chain", writer, pin),
        ("uninitialized", "let written", "let mut dst: [U8; 4]; let written"),
        ("moved", "&mut dst[..]", "dst"),
        ("wrong_result", "\n        written\n", "\n        prefix\n"),
    ]:
        changed = body.replace(original, replacement)
        assert changed != body
        error = apply(client, ws, key, edits(changed)[:2], succeeds=False)
        assert error["code"] in ("ValidationFailed", "InvalidArguments"), error
        assert client.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})["revision"] == ws["revision"]
    proof = verify(client, ws)["report"]["report"]
    assert proof["status"] == "VERIFIED", proof
    checks = proof["sequence_checks"]
    provider, = [row for row in checks if row["kind"] == "body_conformance" and row["implementation_hash"] == writer]
    consumer, = [row for row in checks if row["kind"] == "body_conformance" and row["implementation_hash"] == pin]
    assert provider["status"] == consumer["status"] == "VERIFIED"
    assert consumer["byte_update_provider"] == {k: provider[k] for k in ("implementation_hash", "contract_hash", "rule_hash")}
    pub = publish(client, ws)
    tables = inspect(client)
    row = tables["functions"][pin]
    params = ["MutSequence<U8>", "usize", "u8"]
    call = dict(kind="direct_call", reference=dict(impl_hash=writer, required_contract_hash=required),
                signature=dict(parameters=params, result="usize", argument_roles=["exclusive", "value", "value"]),
                arguments=[binding(0), binding(1), dict(kind="integer", ty="u8", value="0")])
    element = dict(base=binding(0), index=binding(1))
    assign = dict(kind="assign", place=dict(kind="element", **element),
                  value=dict(kind="checked_arithmetic", operator="add",
                             left=dict(kind="index", **element), right=binding(2)))
    expected = dict(encoding_version=1, body=dict(parameters=params, result="usize", statements=[
        dict(kind="let", id=3, ty="usize", initializer=call),
        dict(kind="if", condition=dict(kind="compare", operator="not_equal", left=binding(3), right=binding(1)),
             then_branch=[assign], else_branch=[]),
        dict(kind="return", value=binding(3))]))
    assert row["semanticBody"] == expected, row
    print("published", pub["version_hash"], row["bodyHash"])
    assert "let written" in row["canonicalBody"]
    assert digest("llmlang-semantic-ast/v1", row["semanticBody"]) == row["bodyHash"]
    assert digest("llmlang-implementation/v2", {"function_signature_hash": row["functionSignatureHash"],
                "body_hash": row["bodyHash"], "provided_contract_hash": row["providedContractHash"]}) == pin
    return pub, tables


def exercise(binary, root):
    packages = []
    for store in ("file", "sqlite"):
        with session(binary, root / ("author-" + store), store) as client:
            pub, tables = author(client)
            packages.append((pub["version_hash"], tables, clean_git_package(root / ("git-" + store), pub)))
    # Independent authors can have distinct verification histories. Restore each one exactly.
    assert packages[0][1].keys() == packages[1][1].keys()
    assert {k for k, v in packages[0][1].items() if packages[1][1][k] != v} <= {"verification_runs"}
    assert packages[0][0] == packages[1][0] and packages[0][1]["functions"] == packages[1][1]["functions"]
    for store, (version, tables, package) in zip(("sqlite", "file"), packages):
        state = root / store
        with session(binary, state, store) as client:
            restored = client.call("import_package", {"path": str(package)})
            assert restored["verification_status"] == "unchecked" and restored["version_hash"] == version
        with session(binary, state, store) as client:
            assert inspect(client) == tables
            ws = client.call("open_workspace", {"package_name": PACKAGE})
            pin, = [key for key, row in tables["functions"].items() if "let written" in row["canonicalBody"]]
            _, signature, _ = fixture("append_byte", UPDATE)
            replay = operations("append_with_loan", signature, tables["functions"][pin]["canonicalBody"], UPDATE_RULE)
            ws = apply(client, ws, "replay", replay[:2])
            assert ws["identities"]["append_with_loan"] == pin
            assert verify(client, ws)["report"]["report"]["status"] == "VERIFIED"
            for level in (0, 3):
                built = client.call("build_package", {**BUILD, "optimize": bool(level), "expected_version_hash": version})
                assert "stdlib.append_byte" not in built["exports"]
                symbol = built["exports"]["stdlib.append_with_loan"]
                copy = built["exports"]["stdlib.copy"]
                move = built["exports"]["stdlib.move_bytes"]
                run_native_witness(root, built, level, "alias", f"""
fn main() {{
    let mut data = [1u8; 3];
    let active = &mut data[..];
    llmlang_native::{symbol}(&mut data[..], 0, 1).unwrap();
    assert_eq!(active[0], 1);
}}
""", expected_error="E0499")
                run_native_witness(root, built, level, "loan", f"""
fn main() {{
    for len in 0..=8usize {{
        for index in (0u64..=9).chain([u64::MAX]) {{
            for byte in 0..=255u8 {{
                let source = [40, 255, 128, 7, 0, byte.wrapping_add(1), byte, 99, 71, 29];
                let mut data = llmlang_native::{copy}(&source).unwrap();
                let address = data.as_ptr();
                let capacity = data.capacity();
                assert_ne!(address, source.as_ptr());
                let mut expected = source;
                let next = if index < len as u64 {{
                    expected[1 + index as usize] = byte;
                    index + 1
                }} else {{ index }};
                assert_eq!(llmlang_native::{symbol}(&mut data[1..1+len], index, byte).unwrap(), next);
                let moved = llmlang_native::{move}(data).unwrap();
                assert_eq!(moved, expected);
                assert_eq!(moved.as_ptr(), address);
                assert_eq!(moved.capacity(), capacity);
            }}
        }}
    }}
}}
""")
            print(store, "cross-restored and executed O0/O3")


if __name__ == "__main__":
    with TemporaryDirectory() as temp:
        exercise(Path(sys.argv[1]).resolve(), Path(temp))
