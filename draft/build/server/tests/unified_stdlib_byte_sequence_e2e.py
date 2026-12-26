"""Publish and cold-build stdlib first_byte and append_byte in the unified profile."""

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

from mcp_e2e import DRAFT, local
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply, binding, digest, public_function, size_literal


PACKAGE = "stdlib"
ORIGINAL = "92393a1195a5c28ed2637f49e08fa837a85508c86706fd42ac58521af22d1e4a"
UPDATE = "26032c13019a7b3aa787422d9e1f4449cd90a9280e8756dd3ddcabb2d58caa30"
STDLIB_0942 = "252c0f5bbba1e3932c75d8ec7c3ffbb1f323c39f7717bb759cb94b507824d1f1"
SEARCH_RULE = "first_byte(bytes, needle)"
UPDATE_RULE = "append_initialized_byte(dst, prefix, byte)"
BUILD = {"target": "linux-x86_64", "package_name": PACKAGE}


def rows(table):
    return json.loads((DRAFT / f"packages/stdlib/{table}.json").read_bytes())


def fixture(name, pin):
    original = next(row for row in rows("functions") if row["implHash"] == pin)
    api = next(row for row in rows("interfaces") if row["name"] == f"stdlib.{name}"
               and row["publicContractHash"] == original["providedContractHash"])
    assert any(row["interfaceHash"] == api["interfaceHash"] and row["implHash"] == pin
               and row["versionHash"] == STDLIB_0942 for row in rows("bindings"))
    signature = next(row["functionSignatureContent"] for row in rows("function_signatures")
                     if row["functionSignatureHash"] == original["functionSignatureHash"])
    manifest = rows("manifest")
    version, registry = manifest["language_version"], manifest["language_component_registry_digest"]
    preimage = f"llmlang-function-signature/v2\0{version}\0sha256:{registry}\0{signature}"
    assert hashlib.sha256(preimage.encode()).hexdigest() == original["functionSignatureHash"]
    # The framing and renderer publishers reuse this fixture for unchanged
    # vector providers. Their exact signature and body need no restamping.
    source = original["canonicalBody"]
    active, archived_source = {
        ("to_vec", "5e4ebcf68ee3c297ad5e16fd0fe6b421587212dedc598b04a1dc05a73925a832"): (
            "<T>(value: CloneSequence<T>) -> Vector<T>",
            "c2b3eaeec06ac56ab09c25433667edf8b97554cc0c260ee6aea01c1efa853380"),
        ("extend_from_slice", "729888786a26312b7a48f4f9b94054d1e15eb2d20ea743e8cc5ad5351acc4ea1"): (
            "<T>(output: MutVector<T>, source: CloneSequence<T>) -> Unit",
            "46817b22905de5c62c33f87014b8d631a03618ddf836d31a54cfb7901e63292b"),
        ("first_byte", ORIGINAL): (
            "(bytes: ByteSlice, needle: U8) -> Option<USize>",
            "70eb6978238242b253b4c7df6ba1a8937a1d4fe5c77f9c06afb7b7747b2a458f"),
        ("append_byte", UPDATE): (
            '(dst: "&mut [U8]", prefix: USize, byte: U8) -> USize',
            "ae730a03593f1902fb63da9b71280fd8b33f161df82355c04b8628bd3e2f8b30"),
    }[name, pin]
    assert signature == active.replace("USize", "Usize")
    assert hashlib.sha256(source.encode()).hexdigest() == archived_source
    return original, active, source.replace("let mut index: Usize =", "let mut index: USize =")


def operations(name, signature, source, condition):
    result = public_function(PACKAGE, name, signature, source)
    for operation in result[:2]:
        contract_key = "provided_contract" if operation["op"] == "put_function" else "public_contract"
        operation[contract_key] = local(name + "_rule")
    return [{"op": "put_contract", "id": name + "_rule",
             "rules": [{"kind": "ensures", "predicate": condition}]}, *result]


def inspect(client, pin, original):
    graph = client.call("inspect_spg", {"package_name": PACKAGE, "mode": "raw"})["tables"]
    row = graph["functions"][pin]
    assert row["providedContractHash"] == original["providedContractHash"]
    assert row["functionSignatureHash"] != original["functionSignatureHash"]
    expected = {"encoding_version": 1, "body": {"parameters": ["Sequence<U8>", "u8"],
        "result": "Option<Usize>", "statements": [
            {"kind": "let", "id": 2, "ty": "usize", "initializer": size_literal(0)},
            {"kind": "let", "id": 3, "ty": "usize",
             "initializer": {"kind": "slice_len", "operand": binding(0)}},
            {"kind": "while",
             "condition": {"kind": "compare", "operator": "less", "left": binding(2), "right": binding(3)},
             "measure": {"counter": 2, "bound": binding(3), "direction": "increment_to_bound"},
             "body": [
                 {"kind": "if", "condition": {"kind": "compare", "operator": "equal",
                   "left": {"kind": "index", "base": binding(0), "index": binding(2)}, "right": binding(1)},
                  "then_branch": [{"kind": "return", "value": {"kind": "some_integer",
                                   "payload": "usize", "operand": binding(2)}}],
                  "else_branch": []},
                 {"kind": "assign", "place": {"kind": "local", "id": 2},
                  "value": {"kind": "checked_arithmetic", "operator": "add",
                            "left": binding(2), "right": size_literal(1)}},
             ]},
            {"kind": "return", "value": {"kind": "option_none", "payload": "usize"}},
        ]}}
    assert row["semanticBody"] == expected, row["semanticBody"]
    assert row["canonicalTextVersion"] == 1
    assert row["canonicalBody"] == original["canonicalBody"].replace(": Usize", ": USize")
    body_hash = digest("llmlang-semantic-ast/v1", expected)
    assert row["bodyHash"] == body_hash
    return body_hash


def inspect_update(client, pin, original):
    graph = client.call("inspect_spg", {"package_name": PACKAGE, "mode": "raw"})["tables"]
    row = graph["functions"][pin]
    assert row["providedContractHash"] == original["providedContractHash"]
    assert row["functionSignatureHash"] != original["functionSignatureHash"]
    expected = {"encoding_version": 1, "body": {"parameters": ["MutSequence<U8>", "usize", "u8"],
        "result": "usize", "statements": [
            {"kind": "let", "id": 3, "ty": "usize",
             "initializer": {"kind": "slice_len", "operand": binding(0)}},
            {"kind": "if",
             "condition": {"kind": "compare", "operator": "less", "left": binding(1), "right": binding(3)},
             "then_branch": [
                 {"kind": "assign", "place": {"kind": "element", "base": binding(0), "index": binding(1)},
                  "value": binding(2)},
                 {"kind": "return", "value": {
                     "kind": "checked_arithmetic", "operator": "add",
                     "left": binding(1), "right": size_literal(1)}},
             ],
             "else_branch": [{"kind": "return", "value": binding(1)}]},
        ]}}
    assert row["semanticBody"] == expected, row["semanticBody"]
    assert row["canonicalTextVersion"] == 1
    assert row["canonicalBody"] == original["canonicalBody"].replace(": Usize", ": USize")
    body_hash = digest("llmlang-semantic-ast/v1", expected)
    assert row["bodyHash"] == body_hash
    return body_hash



def clean_git_package(work, package):
    """Replay the durable package files from an independent Git checkout."""
    repository = work / "stored"
    name = package["package_name"]
    shutil.copytree(package["package_path"], repository / name)
    def git(*args):
        return subprocess.run(["git", *map(str, args)], check=True, capture_output=True, timeout=30)
    git("-C", repository, "init", "--quiet")
    git("-C", repository, "add", name)
    git("-C", repository, "-c", "user.name=LLMLang test", "-c", "user.email=test@example.com",
        "-c", "commit.gpgsign=false", "commit", "-qm", "Store unified package")
    checkout = work / "checkout"
    git("clone", "--quiet", "--no-local", repository, checkout)
    return checkout / name


def check_named_text_identity(server, work):
    _, signature, source = fixture("append_byte", UPDATE)
    renamed = source.replace("capacity", "limit")
    assert renamed != source

    def row(client, pin):
        return client.call("inspect_spg", {"package_name": PACKAGE, "mode": "raw"})["tables"]["functions"][pin]

    spellings = (source, renamed)
    stored = []
    packages = []
    for index, body in enumerate(spellings):
        other = spellings[1 - index]
        with session(server, work / f"author-{index}", "file") as client:
            assert client.call("inspect_spg", {})["packages"] == []
            workspace = create(client, PACKAGE)
            change = apply(client, workspace, "first", operations("append_byte", signature, body, UPDATE_RULE))
            verify(client, change)
            package = publish(client, change)
            pin = change["identities"]["append_byte"]
            first = row(client, pin)
            dump = Path(package["package_path"]) / "functions.dump"
            first_bytes = dump.read_bytes()
            stored.append((pin, first))
            packages.append(clean_git_package(work / f"package-{index}", package))

            workspace = client.call("open_workspace", {"package_name": PACKAGE})
            spaced = " \n" + body.replace("{", "{\n  ", 1) + "\n "
            same = apply(client, workspace, "whitespace-only",
                         operations("append_byte", signature, spaced, UPDATE_RULE)[:2])
            assert same["identities"]["append_byte"] == pin
            verify(client, same)
            assert publish(client, same)["version_hash"] == package["version_hash"]
            assert row(client, pin) == first and dump.read_bytes() == first_bytes

            workspace = client.call("open_workspace", {"package_name": PACKAGE})
            alias = apply(client, workspace, "rename-reuse",
                          operations("append_byte", signature, other, UPDATE_RULE)[:2])
            assert alias["identities"]["append_byte"] == pin
            assert alias["diagnostics"][0]["candidates"][0]["exact_identity"]
            verify(client, alias)
            assert publish(client, alias)["version_hash"] == package["version_hash"]
            assert row(client, pin) == first and dump.read_bytes() == first_bytes

    (pin, capacity), (renamed_pin, limit) = stored
    assert renamed_pin == pin
    assert capacity["bodyHash"] == limit["bodyHash"]
    assert "let capacity" in capacity["canonicalBody"] and "let limit" in limit["canonicalBody"]
    assert capacity["canonicalBody"].replace("capacity", "limit") == limit["canonicalBody"]
    assert (packages[0] / "functions.dump").read_bytes() != (packages[1] / "functions.dump").read_bytes()
    for index, (_, first) in enumerate(stored):
        with session(server, work / f"restore-{index}", "file") as client:
            assert client.call("inspect_spg", {})["packages"] == []
            client.call("import_package", {"path": str(packages[index])})
            refusal = client.call("import_package", {"path": str(packages[1 - index])}, succeeds=False)
            assert refusal == {"code": "Conflict", "message": f"stale unified publication for {PACKAGE}"}, refusal
            assert row(client, pin) == first

    with session(server, work / "operators", "file") as client:
        workspace = create(client, PACKAGE)
        signature = "(bits: USize) -> USize"
        edits = [{"op": "put_contract", "id": "plain", "rules": []}]
        for operator, name in (("<<", "shift_left"), (">>", "shift_right")):
            edits.extend(public_function(PACKAGE, name, signature, f"{{ bits {operator} 1 }}"))
        change = apply(client, workspace, "different-operator", edits)
        verify(client, change)
        publish(client, change)
        left, right = (row(client, change["identities"][name]) for name in ("shift_left", "shift_right"))
        assert left["bodyHash"] != right["bodyHash"]
    return {"same_implementation": pin, "same_body": capacity["bodyHash"], "orders_checked": 2}


def exercise(server, work, store):
    original, signature, source = fixture("first_byte", ORIGINAL)
    update, update_signature, update_source = fixture("append_byte", UPDATE)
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
    with session(server, work / "author", store) as client:
        workspace = create(client, PACKAGE)
        for key, candidate, body, claim in (
            ("old-signature", signature.replace("USize", "Usize"), source, "first_byte(bytes, needle)"),
            ("old-annotation", signature, source.replace(": USize", ": Usize"), "first_byte(bytes, needle)"),
            ("bad-bound", signature, source.replace("index < length", "index <= length"), "first_byte(bytes, needle)"),
            ("skip-first", signature, source.replace("= 0;", "= 1;"), "first_byte(bytes, needle)"),
            ("different-contract", signature, source, "false"),
        ):
            error = apply(client, workspace, key, operations("first_byte", candidate, body, claim), succeeds=False)
            assert error["code"] in {"InvalidArguments", "ValidationFailed"}, error
            assert client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})["revision"] == workspace["revision"]
        for key, candidate, body, claim in (
            ("shared-update", update_signature.replace('"&mut [U8]"', "ByteSlice"),
             update_source, UPDATE_RULE),
            ("unchecked-update", update_signature, update_source.replace("prefix < capacity", "prefix <= capacity"),
             UPDATE_RULE),
            ("wrong-update-slot", update_signature, update_source.replace("dst[prefix]", "dst[0]"), UPDATE_RULE),
            ("wrong-update-value", update_signature, update_source.replace("= byte;", "= 0u8;"), UPDATE_RULE),
            ("wrong-update-rule", update_signature, update_source, "false"),
        ):
            error = apply(client, workspace, key, operations("append_byte", candidate, body, claim), succeeds=False)
            assert error["code"] in {"InvalidArguments", "ValidationFailed"}, error
            assert client.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})["revision"] == workspace["revision"]
        staged = apply(client, workspace, "byte-operations", [
            *operations("first_byte", signature, source, SEARCH_RULE),
            *operations("append_byte", update_signature, update_source, UPDATE_RULE),
        ])
        proof = verify(client, staged)["report"]["report"]["sequence_checks"]
        assert len(proof) == 4, proof
        assert {check["kind"] for check in proof} == {"body_conformance", "public_refinement"}, proof
        package = publish(client, staged)
        pin = staged["identities"]["first_byte"]
        body_hash = inspect(client, pin, original)
        update_pin = staged["identities"]["append_byte"]
        update_hash = inspect_update(client, update_pin, update)
        dump = Path(package["package_path"]) / "functions.dump"
        stored = dump.read_bytes()
        reopened = client.call("open_workspace", {"package_name": PACKAGE})
        restaged = apply(client, reopened, "first-byte-formatting",
                         operations("first_byte", signature, source.replace("let mut index", "\n  let   mut index"), SEARCH_RULE)[:2])
        assert restaged["identities"]["first_byte"] == pin
        assert publish(client, restaged)["version_hash"] == package["version_hash"]
        assert dump.read_bytes() == stored
        receipts = {
            level: client.call("build_package", {**BUILD, "optimize": bool(level),
                "expected_version_hash": package["version_hash"]})["build_inputs"]
            for level in (0, 3)
        }

    package_path = clean_git_package(work, package)
    with patch.dict(os.environ, {"RUSTC": str(wrapper)}), session(
        server, work / "cold", "file" if store == "sqlite" else "sqlite",
    ) as client:
        assert client.call("inspect_spg", {})["packages"] == []
        assert client.call("import_package", {"path": str(package_path)})["version_hash"] == package["version_hash"]
        assert inspect(client, pin, original) == body_hash
        assert inspect_update(client, update_pin, update) == update_hash
        error = client.call("build_package", {**BUILD, "expected_version_hash": STDLIB_0942}, succeeds=False)
        assert error["code"] == "MissingDependency", error
        for level, receipt in receipts.items():
            built = client.call("build_package", {**BUILD, "optimize": bool(level),
                                "expected_build_inputs": receipt})
            assert built["build_inputs"] == receipt
            rust = captured.read_bytes()
            assert hashlib.sha256(rust).hexdigest() == receipt["generated_source_sha256"]
            runner = work / f"check_{level}.rs"
            symbol = built["exports"]["stdlib.first_byte"]
            append = built["exports"]["stdlib.append_byte"]
            runner.write_bytes(rust + f"""
fn main() {{
    let ordered: Vec<u8> = (0..=255).rev().collect();
    for byte in 0..=255u8 {{
        assert_eq!({symbol}(&[], byte).unwrap(), None);
        assert_eq!({symbol}(&[byte.wrapping_add(1)], byte).unwrap(), None);
        assert_eq!({symbol}(&[byte, byte], byte).unwrap(), Some(0u64));
        assert_eq!({symbol}(&ordered, byte).unwrap(), Some(255u64 - u64::from(byte)));
        for index in [0u64, 1, 4, 5, 6, u64::MAX] {{
            let mut framed = [17, 0, byte.wrapping_add(1), 2, 3, 4, 19];
            let mut expected = framed;
            let position = usize::try_from(index).ok();
            let next = if let Some(slot) = position.and_then(|i| expected[1..6].get_mut(i)) {{
                *slot = byte;
                index + 1
            }} else {{ index }};
            assert_eq!({append}(&mut framed[1..6], index, byte).unwrap(), next);
            assert_eq!(framed, expected);
        }}
        assert_eq!({append}(&mut [], 0, byte).unwrap(), 0);
    }}
}}
""".encode())
            run = runner.with_suffix("")
            compilation = subprocess.run([rustc, "--edition=2021", "-C", f"opt-level={level}",
                                         str(runner), "-o", str(run)], capture_output=True, timeout=60)
            assert compilation.returncode == 0, compilation.stderr.decode()
            subprocess.run([run], check=True, timeout=10)
    return {"body_hashes": {"first_byte": body_hash, "append_byte": update_hash},
            "impl_hashes": {"first_byte": pin, "append_byte": update_pin},
            "version_hash": package["version_hash"], "cases_per_build": 2816}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--state-store", choices=("file", "sqlite"), default="file")
    parser.add_argument("--named-text-only", action="store_true")
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-first-byte-") as directory:
        server = args.server.resolve(strict=True)
        work = Path(directory)
        named = check_named_text_identity(server, work)
        result = named if args.named_text_only else {**exercise(server, work, args.state_store), "named_text": named}
        print(json.dumps(result, sort_keys=True))
