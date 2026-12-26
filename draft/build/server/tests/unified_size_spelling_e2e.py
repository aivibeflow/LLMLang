"""Exercise fixed-width USize in the ordinary unified MCP frontend on Linux."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

from mcp_e2e import TestSession, connect_http, local, scope
from mcp_test_daemon import daemon
from unified_duplicates_e2e import create


# The choose fixture uses the ADR-034 explicit scalar failure statement.
PACKAGE = "builtin"
MAX_SIZE = (1 << 64) - 1


def binding(index):
    return {"kind": "binding", "id": index}


def size_literal(value):
    return {"kind": "integer", "ty": "usize", "value": str(value)}


def widen(value):
    return {"kind": "integer_conversion", "source": "u8", "target": "usize",
            "mode": "proof", "operand": value}


def body(parameters, result, value, *, initializer=None):
    statements = []
    if initializer is not None:
        statements.append({"kind": "let", "id": len(parameters), "ty": "usize",
                           "initializer": initializer})
    statements.append({"kind": "return", "value": value})
    return {"encoding_version": 1, "body": {
        "parameters": parameters, "result": result, "statements": statements,
    }}


def digest(domain, value):
    text = json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False)
    return hashlib.sha256(domain.encode() + b"\0" + text.encode()).hexdigest()


def function(name, signature, source):
    return {"op": "put_function", "id": name, "signature": signature,
            "canonical_body": source, "provided_contract": local("plain")}


def public_function(package, name, signature, source):
    return [
        function(name, signature, source),
        {"op": "put_interface", "id": f"{name}_api", "name": f"{package}.{name}",
         "signature": signature, "public_contract": local("plain")},
        {"op": "bind", "interface": local(f"{name}_api"), "implementation": local(name),
         "expected_implementation": None},
    ]


def apply(client, workspace, key, operations, *, succeeds=True):
    return client.call("apply_change_set", {
        **scope(workspace), "idempotency_key": key, "operations": operations,
    }, succeeds=succeeds)


def check_frontend(client):
    cases = {
        "identity": ("(value: USize) -> USize", "{ return value; }",
                     body(["usize"], "usize", binding(0))),
        "cast": ("(value: U8) -> USize", "{ return value as USize; }",
                 body(["u8"], "usize", widen(binding(0)))),
        "local": ("(value: U8) -> USize", "{ let size: USize = value; return size; }",
                  body(["u8"], "usize", binding(1), initializer=widen(binding(0)))),
        "zero": ("() -> USize", "{ return 0usize; }", body([], "usize", size_literal(0))),
        "maximum": ("() -> USize", f"{{ return {MAX_SIZE}usize; }}",
                    body([], "usize", size_literal(MAX_SIZE))),
        "fixed": ("(value: U64) -> U64", "{ return value; }",
                  body(["u64"], "u64", binding(0))),
    }
    def returned(value):
        return {"kind": "return", "value": value}

    literal = lambda ty, value: {"kind": "integer", "ty": ty, "value": str(value)}
    choose = {"encoding_version": 1, "body": {"parameters": ["u8", "i32"], "result": "usize",
        "statements": [{"kind": "if",
            "condition": {"kind": "compare", "operator": "equal", "left": binding(1), "right": literal("i32", 0)},
            "then_branch": [{"kind": "fail", "error": "InvalidInput"}],
            "else_branch": [{"kind": "if",
                "condition": {"kind": "compare", "operator": "greater", "left": binding(1), "right": literal("i32", 0)},
                "then_branch": [{"kind": "let", "id": 2, "ty": "usize", "initializer": widen(binding(0))},
                                returned(binding(2))],
                "else_branch": [returned(size_literal(MAX_SIZE))],
            }],
        }],
    }}
    cases["choose"] = ("(value: U8, mode: I32) -> USize", """{
        if mode == 0i32 { return builtin__fail("InvalidInput"); }
        else if mode > 0i32 { let selected: USize = value; return selected; }
        else { return 18446744073709551615usize; }
    }""", choose)
    cases["narrow"] = ("(value: I64) -> U8", "{ let digit: U8 = narrow_u8(value, runtime); return digit; }", {
        "encoding_version": 1, "body": {"parameters": ["i64"], "result": "u8", "statements": [
            {"kind": "let", "id": 1, "ty": "u8", "initializer": {
                "kind": "integer_conversion", "source": "i64", "target": "u8", "mode": "runtime",
                "operand": binding(0),
            }},
            returned(binding(1)),
        ]},
    })
    plain = {"op": "put_contract", "id": "plain", "rules": []}
    workspace = create(client, PACKAGE)
    controls = [
        ("old-parameter", "(value: Usize) -> USize", "{ return value; }", "require USize"),
        ("old-result", "(value: USize) -> Usize", "{ return value; }", "require USize"),
        ("old-local", "(value: U8) -> USize", "{ let size: Usize = value; return size; }",
         "expected a fixed-width integer type"),
        ("old-cast", "(value: U8) -> USize", "{ return value as Usize; }",
         "unsupported scalar expression"),
        ("signed-size", "(value: ISize) -> ISize", "{ return value; }", "ISize"),
        ("negative", "() -> USize", "{ return -1usize; }", "unsigned integer cannot be negative"),
        ("overflow", "() -> USize", f"{{ return {MAX_SIZE + 1}usize; }}", "integer literal out of range"),
        ("distinct-type", "() -> USize", "{ return 0u64; }", "return"),
    ]
    for key, signature, source, reason in controls:
        error = apply(client, workspace, key, [plain, function("refused", signature, source)], succeeds=False)
        assert reason in error["message"], (key, error)
    old_api = {"op": "put_interface", "id": "api", "name": f"{PACKAGE}.old",
               "signature": "() -> Usize", "public_contract": local("plain")}
    for index, signature in enumerate([
        "() -> Usize", "() -> Option<Usize>", "(x: Sequence<usize>) -> USize",
        "(x: MutPtr<Usize>) -> USize", '(x: "[Usize; 2]") -> USize',
        '(x: {"result":["USize","Usize"]}) -> USize', "() -> Option<ISize>",
        "(x: Sequence<Isize>) -> U64", "() -> Option<USIZE>",
    ]):
        error = apply(client, workspace, f"old-interface-{index}",
                      [plain, {**old_api, "signature": signature}], succeeds=False)
        assert ("ISize" if "isize" in signature.lower() else "require USize") in error["message"], (signature, error)
    assert client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})["revision"] == 0

    operations = [plain]
    for name, (signature, source, _) in cases.items():
        items = public_function(PACKAGE, name, signature, source)
        error = {"choose": "InvalidInput", "narrow": "ArithmeticOverflow"}.get(name)
        if error:
            rule = f"{name}_contract"
            rules = [{"kind": "error_declaration", "error_label": error}]
            if name == "narrow":
                rules.append({"kind": "conversion_check", "predicate": {"binding": "v1", "level": "runtime"}})
            operations.append({"op": "put_contract", "id": rule, "rules": rules})
            items[0]["provided_contract"] = local(rule)
            items[1]["public_contract"] = local(rule)
        operations.extend(items)
    staged = apply(client, workspace, "author", operations)
    verified = client.call("verify_workspace", scope(staged))["report"]
    assert verified["ok"], verified
    published = client.call("commit_workspace", scope(staged))
    graph = client.call("inspect_spg", {"package_name": PACKAGE, "mode": "raw"})["tables"]
    hashes = {}
    for name, (signature, _, expected) in cases.items():
        row = graph["functions"][staged["identities"][name]]
        assert graph["function_signatures"][row["functionSignatureHash"]]["functionSignatureContent"] == signature
        assert row["canonicalTextVersion"] == 1
        if name in ("identity", "fixed"):
            assert row["canonicalBody"] == "{ return value; }"
        if name == "local":
            assert "let size: USize = value;" in row["canonicalBody"]
        if name == "choose":
            assert 'builtin__fail("InvalidInput")' in row["canonicalBody"]
            assert "let selected: USize = value;" in row["canonicalBody"]
        if name == "narrow":
            assert "let digit: U8 = narrow_u8(value, runtime);" in row["canonicalBody"]
        projected = row["semanticBody"]
        assert projected == expected, (name, projected, expected)
        hashes[name] = digest("llmlang-semantic-ast/v1", expected)
        assert row["bodyHash"] == hashes[name]
        assert row["implHash"] == digest("llmlang-implementation/v2", {
            "function_signature_hash": row["functionSignatureHash"], "body_hash": hashes[name],
            "provided_contract_hash": row["providedContractHash"],
        })
    assert len(set(hashes.values())) == len(cases)

    invalid = create(client, "size_bad_cast")
    rejected = apply(client, invalid, "signed", [
        plain, *public_function("size_bad_cast", "cast", "(value: I64) -> USize",
                                "{ return value as USize; }"),
    ])
    report = client.call("verify_workspace", scope(rejected))["report"]
    assert not report["ok"], report
    failure, = (evidence for check in report["report"]["checks"]
                for evidence in check.get("body_counterexamples", [])
                if evidence.get("kind") == "narrowing-range")
    assert failure["status"] == "confirmed-source", failure
    assert (failure["source_type"], failure["target"]) == ("I64", "USize"), failure
    assert -(1 << 63) <= failure["observed_value"] == failure["arguments"]["value"] < 0, failure
    error = client.call("commit_workspace", scope(rejected), succeeds=False)
    assert error["code"] == "VerificationFailed", error
    print(json.dumps({"version_hash": published["version_hash"], "body_hashes": hashes}), flush=True)
    return published, {name: graph["functions"][staged["identities"][name]] for name in cases}


def check_native(client, directory, version, capture, rustc):
    request = {"package_name": PACKAGE, "expected_version_hash": version, "target": "linux-x86_64"}
    error = client.call("build_package", {**request, "expected_version_hash": "f" * 64}, succeeds=False)
    assert error["code"] == "MissingDependency", error
    for optimize in (False, True):
        built = client.call("build_package", {**request, "optimize": optimize})
        assert built["build_inputs"]["version_hash"] == version
        names = {name.rsplit(".", 1)[1]: symbol for name, symbol in built["exports"].items()}
        generated = capture.read_bytes()
        assert hashlib.sha256(generated).hexdigest() == built["build_inputs"]["generated_source_sha256"]
        assert re.search(rb"\bfn\s+" + names["identity"].encode() + rb"\s*\(\s*value\s*:\s*u64\s*\)", generated)
        assert b" as u64" in generated and f"{MAX_SIZE}u64".encode() in generated
        source = directory / "size_native.rs"
        source.write_text(f"""use llmlang_native::*;
fn main() {{
    for value in [0u64, 1, i64::MAX as u64 + 1, u64::MAX] {{
        assert_eq!({names['identity']}(value).unwrap(), value);
    }}
    for value in [0u8, 1, u8::MAX] {{
        assert_eq!({names['cast']}(value).unwrap(), u64::from(value));
        assert_eq!({names['local']}(value).unwrap(), u64::from(value));
    }}
    assert_eq!({names['zero']}().unwrap(), 0);
    assert_eq!({names['maximum']}().unwrap(), u64::MAX);
    for value in [0u8, 1, 255] {{
        assert_eq!({names['choose']}(value, 1).unwrap(), u64::from(value));
        assert_eq!({names['choose']}(value, -1).unwrap(), u64::MAX);
        assert_eq!(format!("{{:?}}", {names['choose']}(value, 0).unwrap_err()), "InvalidInput");
    }}
    for value in [i64::MIN, -1, 0, 1, 255, 256, i64::MAX] {{
        assert_eq!({names['narrow']}(value).ok(), u8::try_from(value).ok());
        if u8::try_from(value).is_err() {{
            assert_eq!(format!("{{:?}}", {names['narrow']}(value).unwrap_err()), "ArithmeticOverflow");
        }}
    }}
}}
""", encoding="utf-8")
        runner = directory / "size_native"
        subprocess.run([rustc, "--edition=2021", "-C", f"opt-level={3 if optimize else 0}", str(source), "--extern", f"llmlang_native={built['artifact']}",
                        "-o", str(runner)], check=True)
        subprocess.run([runner], check=True)
        print(f"Linux native execution passed at O{3 if optimize else 0}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-unified-size-") as root:
        directory = Path(root)
        capture = directory / "captured.rs"
        rustc = shutil.which(os.environ.get("RUSTC", "rustc"))
        assert rustc, "rustc must be on PATH"
        compiler = directory / "capture-rustc"
        compiler.write_text(f"""#!{sys.executable}
import os
from pathlib import Path
import sys
source = Path(sys.argv[-1])
if source.name == "package.rs":
    Path({str(capture)!r}).write_bytes(source.read_bytes())
os.execv({rustc!r}, [{rustc!r}, *sys.argv[1:]])
""", encoding="utf-8")
        compiler.chmod(0o700)
        state = directory / "state"
        with daemon(args.server.resolve(strict=True), "--state-store", "file", "--state-dir", state,
                    env={**os.environ, "RUSTC": str(compiler)}) as (url, token):
            with connect_http(url, token=token) as connected:
                client = TestSession(connected, state)
                publication, rows = check_frontend(client)
        from unified_stdlib_byte_sequence_e2e import clean_git_package
        for backend in ("file", "sqlite"):
            restored = clean_git_package(directory / backend, publication)
            state = directory / f"cold-{backend}"
            with daemon(args.server.resolve(strict=True), "--state-store", backend, "--state-dir", state,
                        env={**os.environ, "RUSTC": str(compiler)}) as (url, token):
                with connect_http(url, token=token) as connected:
                    client = TestSession(connected, state)
                    assert client.call("inspect_spg", {})["packages"] == []
                    result = client.call("import_package", {"path": str(restored)})
                    assert result["version_hash"] == publication["version_hash"]
                    restored_rows = client.call("inspect_spg", {"package_name": PACKAGE, "mode": "raw"})["tables"]["functions"]
                    assert all(restored_rows[row["implHash"]] == row for row in rows.values())
                    check_native(client, directory, publication["version_hash"], capture, rustc)


if __name__ == "__main__":
    main()
