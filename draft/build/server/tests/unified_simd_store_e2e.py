"""Publish the shipped standalone SIMD stores with their exact Unit signatures."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

from mcp_e2e import DRAFT, local, scope
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply, binding, digest, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package


PACKAGE = "libm"
BUILD = {"target": "linux-x86_64", "package_name": PACKAGE}
TARGET = {"arch": "x86_64", "os": "linux"}
PLAIN = {"op": "put_contract", "id": "plain", "rules": []}
HISTORICAL = "d45369784d9aaeda503839f90687f7eb10ccafe2440cbf45cbbc9117cedbc516"
LANES = {"simd_store_u8x16": ("u8", 16), "simd_store_i16x8": ("i16", 8),
         "simd_store_i32x4": ("i32", 4)}


def rows(table):
    return json.loads((DRAFT / f"packages/libm/{table}.json").read_bytes())


def original():
    signatures = {row["functionSignatureHash"]: row["functionSignatureContent"]
                  for row in rows("function_signatures")}
    functions = {row["implHash"]: row for row in rows("functions")}
    selected = {(row["interfaceHash"]): row for row in rows("bindings")
                if row["versionHash"] == HISTORICAL and all(row[k] == v for k, v in TARGET.items())}
    result = {}
    for api in rows("interfaces"):
        name = api["name"].removeprefix("libm.")
        if name in LANES:
            binding_row = selected[api["interfaceHash"]]
            function = functions[binding_row["implHash"]]
            assert function["providedContractHash"] == api["publicContractHash"]
            result[name] = (function, signatures[function["functionSignatureHash"]])
    assert result.keys() == LANES.keys()
    return result


def export(name, signature, source, *, target=TARGET, package=PACKAGE):
    operations = public_function(package, name, signature, source)
    operations[0].update(target)
    operations[2].update(target)
    return operations


def negatives(client, workspace, signature, source):
    for key, candidate, body, target, diagnostic in (
        ("shared-destination", signature.replace("WriteBlock", "ReadBlock"), source, TARGET, "exclusive WriteBlock"),
        ("wrong-lane", signature.replace("Vector<U8,16>", "Vector<I16,8>"), source, TARGET, "matching exclusive"),
        ("wrong-order", signature, source.replace("vector_to_array(value)", "vector_to_array(destination)"),
         TARGET, "one whole-block store"),
        ("missing-store", signature, "{}", TARGET, "one whole-block store"),
        ("wrong-target", signature, source, {"arch": "aarch64", "os": "macos"}, "Linux x86-64"),
    ):
        error = apply(client, workspace, key, [
            PLAIN, *export("simd_store_u8x16", candidate, body, target=target),
        ], succeeds=False)
        assert diagnostic in error["message"], error
        after = client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})
        assert after["revision"] == workspace["revision"]

    claim = {"op": "put_contract", "id": "claim", "rules": [{"kind": "ensures", "predicate": False}]}
    operations = export("simd_store_u8x16", signature, source)
    operations[0]["provided_contract"] = local("claim")
    error = apply(client, workspace, "false-provided", [PLAIN, claim, *operations], succeeds=False)
    assert "exact empty provided contract" in error["message"], error
    name = "bad_unit_contract"
    operations = export("store", signature, source, package=name)
    operations[1]["public_contract"] = local("claim")
    candidate = apply(client, create(client, name), "false-public", [PLAIN, claim, *operations])
    error = client.call("commit_workspace", scope(candidate), succeeds=False)
    assert error["code"] == "VerificationFailed", error


def author(client, shipped):
    workspace = create(client, PACKAGE)
    store, signature = shipped["simd_store_u8x16"]
    negatives(client, workspace, signature, store["canonicalBody"])
    operations = [PLAIN]
    for name in LANES:
        row, signature = shipped[name]
        operations.extend(export(name, signature, row["canonicalBody"]))
    staged = apply(client, workspace, "whole-block-stores", operations)
    verify(client, staged)
    return publish(client, staged), {name: staged["identities"][name] for name in LANES}


def inspect(client, identities, shipped):
    graph = client.call("inspect_spg", {"package_name": PACKAGE, "mode": "raw"})["tables"]
    hashes = {}
    for name, (lane, width) in LANES.items():
        row = graph["functions"][identities[name]]
        previous, _ = shipped[name]
        assert row["functionSignatureHash"] == previous["functionSignatureHash"]
        assert row["providedContractHash"] == previous["providedContractHash"]
        assert row["canonicalTextVersion"] == 1
        assert row["canonicalBody"] == "{\n    *destination = vector_to_array(value);\n}"
        body = {"encoding_version": 1, "body": {"result": "Unit",
            "parameters": [f"[{lane.upper()}; {width}]", f"Vector<{lane.upper()},{width}>"],
            "statements": [{"kind": "discard", "value": {
                "kind": "simd_store", "ty": f"Vector<{lane.upper()},{width}>",
                "destination": binding(0), "value": binding(1),
            }}]}}
        assert body == row["semanticBody"], row
        hashes[name] = digest("llmlang-semantic-ast/v1", body)
        assert hashes[name] == row["bodyHash"]
    return hashes


def check_native(work, captured, built, rustc, level):
    rust = captured.read_bytes()
    assert hashlib.sha256(rust).hexdigest() == built["build_inputs"]["generated_source_sha256"]
    loops = []
    for name, (lane, width) in LANES.items():
        symbol = built["exports"][f"{PACKAGE}.{name}"]
        loops.append(f"""
    for seed in 0..256u32 {{
        let input: [{lane}; {width}] = core::array::from_fn(|i|
            ((seed << 24) ^ (seed * 0x010101) ^ (i as u32 * 0x1f0201)) as {lane});
        let mut wrapped = (123u32, [8 as {lane}; {width}], 456u32);
        {symbol}(&mut wrapped.1, Vector::from_array(input)).unwrap();
        assert_eq!(wrapped, (123u32, input, 456u32));
    }}
""")
    runner = work / f"store_check_{level}.rs"
    runner.write_bytes(rust + ("\nfn main() {\n" + "".join(loops) + "}\n").encode())
    executable = runner.with_suffix("")
    compilation = subprocess.run([rustc, "--edition=2021", "-C", f"opt-level={level}",
                                  str(runner), "-o", str(executable)], capture_output=True, timeout=60)
    assert compilation.returncode == 0, compilation.stderr.decode()
    subprocess.run([executable], check=True, timeout=10)


def capture_compiler(work):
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
    return wrapper, captured, rustc


def exercise(server, work, store):
    wrapper, captured, rustc = capture_compiler(work)
    shipped = original()
    with session(server, work / "author", store) as client:
        package, identities = author(client, shipped)
        hashes = inspect(client, identities, shipped)
        receipts = {level: client.call("build_package", {
            **BUILD, "optimize": bool(level), "expected_version_hash": package["version_hash"],
        })["build_inputs"] for level in (0, 3)}

    path = clean_git_package(work, package)
    with patch.dict(os.environ, {"RUSTC": str(wrapper)}), session(
        server, work / "cold", "file" if store == "sqlite" else "sqlite",
    ) as client:
        assert client.call("inspect_spg", {})["packages"] == []
        restored = client.call("import_package", {"path": str(path)})
        assert restored["version_hash"] == package["version_hash"]
        assert inspect(client, identities, shipped) == hashes
        error = client.call("build_package", {**BUILD, "expected_version_hash": HISTORICAL}, succeeds=False)
        assert error["code"] == "MissingDependency", error
        for level, receipt in receipts.items():
            built = client.call("build_package", {**BUILD, "optimize": bool(level), "expected_build_inputs": receipt})
            assert built["build_inputs"] == receipt
            check_native(work, captured, built, rustc, level)
    return {"version_hash": package["version_hash"], "implementations": identities,
            "body_hashes": hashes, "cases_per_build": 256 * len(LANES)}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--state-store", choices=("file", "sqlite"), default="file")
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-simd-store-") as directory:
        print(json.dumps(exercise(args.server.resolve(strict=True), Path(directory), args.state_store), sort_keys=True))
