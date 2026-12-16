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


PACKAGE = "active_size"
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
    error = apply(client, workspace, "old-interface", [plain, old_api], succeeds=False)
    assert "require USize" in error["message"], error
    assert client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})["revision"] == 0

    operations = [plain]
    for name, (signature, source, _) in cases.items():
        operations.extend(public_function(PACKAGE, name, signature, source))
    staged = apply(client, workspace, "author", operations)
    verified = client.call("verify_workspace", scope(staged))["report"]
    assert verified["ok"], verified
    published = client.call("commit_workspace", scope(staged))
    graph = client.call("inspect_spg", {"package_name": PACKAGE, "mode": "raw"})["tables"]
    hashes = {}
    for name, (signature, _, expected) in cases.items():
        row = graph["functions"][staged["identities"][name]]
        assert graph["function_signatures"][row["functionSignatureHash"]]["functionSignatureContent"] == signature
        if name in ("identity", "fixed"):
            assert row["canonicalTextVersion"] == 1 and row["canonicalBody"] == "{ return value; }"
            projected = row["semanticBody"]
        else:
            projected = row["canonicalBody"]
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
    return published["version_hash"]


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
}}
""", encoding="utf-8")
        runner = directory / "size_native"
        subprocess.run([rustc, "--edition=2021", str(source), "--extern", f"llmlang_native={built['artifact']}",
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
                check_native(client, directory, check_frontend(client), capture, rustc)


if __name__ == "__main__":
    main()
