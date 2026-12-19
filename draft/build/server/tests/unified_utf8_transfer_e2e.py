"""Author and restore standalone allocation-to-UTF-8 transfers through MCP."""

import argparse
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply, digest, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package

PACKAGE = "utf8_transfer"
SIGNATURE = '(owner: Allocation<U8>) -> {"result":["Text","Allocation<U8>"]}'
DIRECT = "{ allocation::into_utf8(owner) }"
FORWARD = """{
    let active: Allocation<U8> = owner;
    let outcome: Result<Text, Allocation<U8>> = allocation::into_utf8(active);
    return match outcome {
        Err(recovered) => Err(recovered),
        Ok(text) => Ok(text),
    };
}"""
TARGET = {"package_name": PACKAGE, "target": "linux-x86_64"}


def author(client):
    workspace = create(client, PACKAGE)
    plain = {"op": "put_contract", "id": "plain", "rules": []}
    def function(name, source):
        requests = public_function(PACKAGE, name, SIGNATURE, source)
        for request in (requests[0], requests[-1]):
            request.update(arch="x86_64", os="linux")
        return requests

    for name, source, diagnostic in (
        ("borrowed_input", "{ allocation::into_utf8(&mut owner) }", "owned binding"),
        ("double_move", "{ let first = allocation::into_utf8(owner); allocation::into_utf8(owner) }", "one live owner"),
        ("dropped_result", "{ let first = allocation::into_utf8(owner); owner }", "one live owner"),
        ("changed_branch", FORWARD.replace("Err(recovered) => Err(recovered)", "Err(recovered) => Ok(recovered)"), "both outcomes"),
        ("duplicate_branch", FORWARD.replace("Ok(text) => Ok(text)", "Err(text) => Err(text)"), "both outcomes"),
        ("wrong_result_annotation", FORWARD.replace("Result<Text, Allocation<U8>>", "Allocation<U8>", 1), "wrong type"),
    ):
        reply = apply(client, workspace, name, [plain, *function(name, source)], succeeds=False)
        assert diagnostic in reply["message"], reply
    refused = apply(client, workspace, "wrong-contract", [
        {**plain, "rules": [{"kind": "ensures", "predicate": "true"}]}, *function("wrong", DIRECT),
    ], succeeds=False)
    assert "empty provided contract" in refused["message"], refused
    staged = apply(client, workspace, "standalone-recovery", [
        plain, *function("convert", DIRECT), *function("forward", FORWARD),
    ])
    verify(client, staged)
    package = publish(client, staged)
    return package, [staged["identities"][name] for name in ("convert", "forward")]


def inspect(client, identities):
    tables = client.call("inspect_spg", {"package_name": PACKAGE, "mode": "raw"})["tables"]
    functions = [tables["functions"][identity] for identity in identities]
    for identity, row in zip(identities, functions):
        assert row["canonicalTextVersion"] == 1
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
        assert identity == digest("llmlang-implementation/v2", {
            "arch": row["arch"], "os": row["os"], "function_signature_hash": row["functionSignatureHash"],
            "provided_contract_hash": row["providedContractHash"], "body_hash": row["bodyHash"],
        })
    assert "allocation::into_utf8(owner)" in functions[0]["canonicalBody"]
    assert "let active: Allocation<U8> = owner" in functions[1]["canonicalBody"]
    assert "Err(recovered) => Err(recovered)" in functions[1]["canonicalBody"]
    direct, forward = [row["semanticBody"]["body"]["statements"] for row in functions]
    assert direct == [{"kind": "return", "value": {
        "kind": "allocation_into_utf8", "owner": {"kind": "binding", "id": 0},
    }}]
    assert forward[-1]["kind"] == "match"
    assert [arm["pattern"]["kind"] for arm in forward[-1]["arms"]] == ["err", "ok"]
    return functions


def native_oracle(work, captured, built, rustc, level):
    source = captured.read_bytes()
    assert hashlib.sha256(source).hexdigest() == built["build_inputs"]["generated_source_sha256"]
    valid = [b"", b"hello\0world", "é界𐀀".encode(), "\u007f\u0080\u07ff\u0800\ud7ff\ue000\U0010ffff".encode()]
    malformed = [b"\x80", b"\xc0\x80", b"\xf4\x90\x80\x80", b"\xed\xa0\x80", b"\xe2\x82", b"ok\xfftail"]
    samples = []
    for data in [*valid, *malformed, *(bytes([byte]) for byte in range(256))]:
        try:
            data.decode("utf-8")
            accepted = "true"
        except UnicodeDecodeError:
            accepted = "false"
        literal = "".join(f"\\x{byte:02x}" for byte in data)
        samples.append(f'(b"{literal}", {accepted})')

    exports = [built["exports"][f"{PACKAGE}.{name}"] for name in ("convert", "forward")]
    runner = work / f"utf8_native_{level}.rs"
    test_cases = ",\n".join(samples)
    runner.write_bytes(source + f"""
fn main() {{
    let functions: [fn(Allocation<u8>) -> Result<String, Allocation<u8>>; 2] = [{", ".join(exports)}];
    let cases: &[(&[u8], bool)] = &[{test_cases}];
    for function in functions {{
        for &(data, accepted) in cases {{
            for capacity in [data.len(), data.len() + 13] {{
                let mut owner = llmlang_allocate_values_or_abort::<u8>(capacity);
                for &byte in data {{
                    llmlang_allocation_push(&mut owner, byte).unwrap();
                }}
                let address = llmlang_allocation_prefix(&owner).as_ptr();
                assert_eq!(llmlang_allocation_capacity(&owner), capacity);
                match function(owner) {{
                    Ok(text) => {{
                        assert!(accepted);
                        assert_eq!(text.as_bytes(), data);
                        assert_eq!(text.as_ptr(), address);
                        assert_eq!(text.capacity(), capacity);
                    }}
                    Err(mut recovered) => {{
                        assert!(!accepted);
                        assert_eq!(llmlang_allocation_prefix(&recovered), data);
                        assert_eq!(llmlang_allocation_prefix(&recovered).as_ptr(), address);
                        assert_eq!(llmlang_allocation_capacity(&recovered), capacity);
                        if capacity > data.len() {{
                            llmlang_allocation_push(&mut recovered, b'!').unwrap();
                            assert_eq!(llmlang_allocation_prefix(&recovered).last(), Some(&b'!'));
                        }}
                    }}
                }}
            }}
        }}
    }}
}}
""".encode())
    binary = runner.with_suffix("")
    compiled = subprocess.run([rustc, "--edition=2021", "-C", f"opt-level={level}",
                               str(runner), "-o", str(binary)], capture_output=True, timeout=60)
    assert compiled.returncode == 0, compiled.stderr.decode()
    subprocess.run([binary], check=True, timeout=15)
    return len(samples) * 4


def exercise(server, work):
    work.mkdir(parents=True, exist_ok=True)
    rustc = shutil.which(os.environ.get("RUSTC", "rustc"))
    assert rustc
    captured = work / "captured.rs"
    wrapper = work / "rustc-capture"
    wrapper.write_text(f"""#!{sys.executable}
import os
from pathlib import Path
import sys
source = Path(sys.argv[-1])
if source.name == "package.rs":
    Path({str(captured)!r}).write_bytes(source.read_bytes())
os.execv({rustc!r}, [{rustc!r}, *sys.argv[1:]])
""", encoding="utf-8")
    wrapper.chmod(0o700)
    with session(server, work / "author", "file") as client:
        package, identities = author(client)
        expected = inspect(client, identities)
        receipts = {level: client.call("build_package", {
            **TARGET, "optimize": bool(level), "expected_version_hash": package["version_hash"],
        })["build_inputs"] for level in (0, 3)}
    checkout = clean_git_package(work, package)
    with patch.dict(os.environ, {"RUSTC": str(wrapper)}):
        for backend in ("file", "sqlite"):
            with session(server, work / f"cold-{backend}", backend) as client:
                assert client.call("inspect_spg", {})["packages"] == []
                restored = client.call("import_package", {"path": str(checkout)})
                assert restored["version_hash"] == package["version_hash"]
                assert inspect(client, identities) == expected
                for level, receipt in receipts.items():
                    captured.unlink(missing_ok=True)
                    built = client.call("build_package", {
                        **TARGET, "optimize": bool(level), "expected_build_inputs": receipt,
                    })
                    assert built["build_inputs"] == receipt
                    count = native_oracle(work, captured, built, rustc, level)
                    print(f"Standalone UTF-8 {backend} O{level}: {count} allocation transfers checked", flush=True)
    print(f"{PACKAGE}: {len(identities)} function rows, VersionHash {package['version_hash']}", flush=True)
    for name, identity, row in zip(("convert", "forward"), identities, expected):
        print(f"{name} {identity}, BodyHash {row['bodyHash']}", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-utf8-transfer-") as temporary:
        exercise(args.server.resolve(strict=True), Path(temporary))
