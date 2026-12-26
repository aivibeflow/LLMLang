"""Exercise the three explicit checked scalar labels and ADR-034 ownership."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from unified_cycle_e2e import create, publish, session, verify, scope
from unified_size_spelling_e2e import apply, binding, digest, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_stdlib_vector_e2e import run_native_witness


LABELS = ("InvalidInput", "DivisionByZero", "ArithmeticOverflow")


def declaration(label, guard="value == 0"):
    contract = dict(op="put_contract", id="plain", rules=[
        dict(kind="error_declaration", error_label=label),
        dict(kind="error_guard", error_label=label, predicate=guard),
        dict(kind="ensures", predicate="result == value"),
    ])
    source = f'{{ if value == 0i32 {{ return builtin__fail("{label}"); }} return value; }}'
    return [contract, *public_function("builtin", "reject", "(value: I32) -> I32", source)]


def exercise(server, work):
    with session(server, work/"author") as client:
        outside = create(client, "ordinary")
        ws = create(client, "builtin")
        for label in LABELS:
            ops = declaration(label)
            error = apply(client, outside, label, ops[:2], succeeds=False)
            assert "builtin__fail may only be used in package builtin" in error["message"], error
        for i, edit in enumerate(['"Other"', 'value', '"InvalidInput", "InvalidInput"']):
            contract, f, *_ = declaration(LABELS[0])
            f["canonical_body"] = f["canonical_body"].replace('"InvalidInput"', edit)
            apply(client, ws, f"invalid{i}", [contract, f], succeeds=False)
        # A typed failure at the wrong branch must not verify even if its
        # label and the normal postcondition agree with the declaration.
        bad = apply(client, ws, "wrongbranch", declaration(LABELS[0], "value != 0"))
        preview = client.call("verify_workspace", scope(bad))["report"]
        assert not preview["ok"], preview
        client.call("commit_workspace", scope(bad), succeeds=False)
        ws = create(client, "builtin")
        ops = []
        for i, label in enumerate(LABELS):
            c, f, api, b = declaration(label)
            key = f"reject_{i}"
            c["id"] = key+"_rule"
            f.update(id=key, provided_contract={"local":c["id"]})
            api.update(id=key+"_api", name="builtin."+key, public_contract={"local":c["id"]})
            b.update(interface={"local":api["id"]}, implementation={"local":key})
            ops.extend([c, f, api, b])
        edited = apply(client, ws, "labels", ops)
        verified = verify(client, edited)
        print("Explicit failure checks", len(verified["report"]["report"]["checks"]))
        pub = publish(client, edited)
        rows = client.call("inspect_spg", {"package_name":"builtin","mode":"raw"})["tables"]["functions"]
        for i, label in enumerate(LABELS):
            pin = edited["identities"][f"reject_{i}"]
            row = rows[pin]
            expected = dict(encoding_version=1, body=dict(parameters=["i32"], result="i32", statements=[
                dict(kind="if",condition=dict(kind="compare",operator="equal",left=binding(0),
                     right=dict(kind="integer",ty="i32",value="0")),
                     then_branch=[dict(kind="fail", error=label)],else_branch=[]),
                dict(kind="return",value=binding(0))]))
            assert row["semanticBody"] == expected, row["semanticBody"]
            assert row["bodyHash"] == digest("llmlang-semantic-ast/v1",expected)
            assert f'return builtin__fail("{label}");' in row["canonicalBody"]
            assert pin == digest("llmlang-implementation/v2", dict(
                function_signature_hash=row["functionSignatureHash"], body_hash=row["bodyHash"],
                provided_contract_hash=row["providedContractHash"]))
        checkout = clean_git_package(work/"archive",pub)
    for backend in ("file","sqlite"):
        with session(server,work/backend,backend) as client:
            restored = client.call("import_package", {"path":str(checkout)})
            assert restored["version_hash"] == pub["version_hash"]
            assert client.call("inspect_spg", {"package_name":"builtin","mode":"raw"})["tables"]["functions"] == rows
            for level in (0,3):
                built = client.call("build_package", {"package_name":"builtin","target":"linux-x86_64",
                                    "expected_version_hash":pub["version_hash"],"optimize":bool(level)})
                code = "fn main() {\n"
                for i, label in enumerate(LABELS):
                    symbol = "llmlang_native::" + built["exports"][f"builtin.reject_{i}"]
                    code += f"""
    assert_eq!(format!("{{:?}}", {symbol}(0).unwrap_err()), "{label}");
    for value in [i32::MIN, -1, 1, i32::MAX] {{
        assert_eq!({symbol}(value).unwrap(), value);
    }}
"""
                run_native_witness(work, built, level, backend, code+"}\n")
            print(backend, pub["version_hash"], len(rows), "labels O0/O3")


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        exercise(Path(sys.argv[1]).resolve(), Path(tmp))
