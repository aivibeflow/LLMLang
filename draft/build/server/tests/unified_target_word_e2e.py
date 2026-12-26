"""Author one named SPG, replay its word obligations, and run both Linux builds."""
import argparse
from copy import deepcopy
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from mcp_e2e import local, scope
from unified_duplicates_e2e import create, session
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_size_spelling_e2e import apply, digest, function, public_function


def run_witness(build, bits, witness, source, emulator):
    cross = ["--target", "i686-unknown-linux-musl", "-C", "linker=rust-lld"] if bits == 32 else []
    subprocess.run(["rustc", "--edition=2021", *cross, "--extern", f"llmlang_native={build['artifact']}",
                    "-o", witness, "-"], input=source, text=True, check=True, timeout=60)
    runner = [emulator] if emulator and bits == 32 else []
    subprocess.run([*runner, witness], check=True, timeout=15)


def check_scopes(client, plain, work, emulator):
    for arch, maximum, reason in [
        ("i686", 2**64 - 1, "range"), ("aarch64", 2**64 - 1, "ABI"),
        ("x86_64", 2**64 - 1, None), ("i686", 2**32 - 1, None),
    ]:
        name = ("invalid_" if reason else "wide_") + arch
        workspace = create(client, name)
        ops = public_function(name, "wide", "() -> UWord", f"{{ return {maximum}u64 as UWord; }}")
        for index in (0, 2):
            ops[index].update(arch=arch, os="linux")
        staged = apply(client, workspace, "wide", [plain, *ops], succeeds=reason is None)
        if reason:
            assert reason in staged["message"], staged
            continue
        report = client.call("verify_workspace", scope(staged))["report"]
        assert report["ok"], report
        instance, = report["report"]["word_checks"]
        client.call("commit_workspace", scope(staged))
        artifact = client.call("build_package", {"package_name": name, "target": f"linux-{arch}", "optimize": False})
        assert instance["inputs"] == artifact["build_inputs"]["word_receipts"]
        bits = 32 if arch == "i686" else 64
        symbol = artifact["exports"][f"{name}.wide"]
        source = f"use llmlang_native::*; fn main() {{ assert_eq!({symbol}().ok(), Some(u{bits}::MAX)); }}"
        run_witness(artifact, bits, work / name, source, emulator)
        print(arch, "scoped maximum ok", flush=True)


def check_prototypes(client, plain):
    # Interfaces need no implementation. Exercise the shared type boundary
    # before any scalar body-specific checks can hide a bad signature.
    ws = create(client, "prototypes")
    api = dict(op="put_interface", id="api", name="prototypes.item", public_contract=local("plain"))
    for index, signature in enumerate([
        "() -> uword", "() -> Option<Iword>", "(v: Sequence<UWORD>) -> I64",
        '(v: {"option":"iWord"}) -> I64', '(v: "[uWord; 2]") -> I64',
        "<UWord>(v: UWord) -> UWord", "<IWord>(v: IWord) -> IWord",
    ]):
        error = apply(client, ws, f"alias-{index}", [plain, dict(api, signature=signature)], succeeds=False)
        assert "IWord or UWord" in error["message"], error
    assert client.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})["revision"] == 0
    valid = [
        "(UWord: USize, p: ReadBuffer<UWord>) -> I64", "(v: IWord) -> Option<UWord>",
        "(iword: USize, p: WriteBuffer<iword>) -> I64",
    ]
    for index, signature in enumerate(valid):
        declaration = dict(api, signature=signature, name=f"prototypes.item{index}")
        ws = apply(client, ws, f"exact-{index}", [plain, declaration])
    signatures = client.call("inspect_spg", {"workspace_id": ws["workspace_id"], "table": "function_signatures"})
    texts = {r["functionSignatureContent"] for r in signatures["tables"]["function_signatures"].values()}
    assert texts == set(valid)


def exercise(binary, work, emulator, store):
    name = "word_values"
    with session(binary, work / "state", store) as client:
        workspace = create(client, name)
        plain = {"op": "put_contract", "id": "plain", "rules": []}
        check_prototypes(client, plain)
        check_scopes(client, plain, work, emulator)
        for index, (signature, body) in enumerate([
            ("(value: U64) -> UWord", "{ return value; }"),
            ("(value: IWord) -> I64", "{ return value; }"),
            ("(value: UWord) -> USize", "{ return value; }"),
            ("(value: IWord) -> I64", "{ let n: I64 = value; return n; }"),
            ("() -> I64", "{ let word: IWord = 1i64; return word as I64; }"),
            ("() -> I64", "{ let word: IWord = 1i64 as UWord; return word as I64; }"),
            ("(value: iword) -> iword", "{ return value; }"),
            ("(value: U64) -> UWord", "{ let w: UWord = narrow_uword(value, disable); return w; }"),
            ("(value: ISize) -> ISize", "{ return value; }"),
        ]):
            apply(client, workspace, f"bad-{index}", [plain, function("bad", signature, body)], succeeds=False)
        cases = {
            "signed": ("() -> I64", "{ let word: IWord = -2147483648i64 as IWord; return word as I64; }"),
            "unsigned": ("() -> U64", "{ let word: UWord = 4294967295u64 as UWord; return word as U64; }"),
            "runtime": ("(value: U64) -> UWord",
                        "{ let word: UWord = narrow_uword(value, runtime); return word; }"),
            "addition": ("(a: IWord, b: IWord) -> IWord", "{ return a + b; }"),
            "identity": ("(value: IWord) -> IWord", "{ return value; }"),
            "size": ("(value: UWord) -> USize", "{ let n: USize = value as USize; return n; }"),
        }
        ops = [plain]
        for key, (signature, body) in cases.items():
            changes = public_function(name, key, signature, body)
            if key == "addition":
                ops.append({"op": "put_contract", "id": "arithmetic", "rules": [
                    {"kind": "error_declaration", "error_label": "ArithmeticOverflow"},
                ]})
                changes[0]["provided_contract"] = local("arithmetic")
                changes[1]["public_contract"] = local("arithmetic")
            if key == "runtime":
                ops.append({"op": "put_contract", "id": "checked", "rules": [
                    {"kind": "error_declaration", "error_label": "ArithmeticOverflow"},
                    {"kind": "conversion_check", "predicate": {"binding": "v1", "level": "runtime"}},
                ]})
                changes[0]["provided_contract"] = local("checked")
                changes[1]["public_contract"] = local("checked")
            ops.extend(changes)
        staged = apply(client, workspace, "author", ops)
        report = client.call("verify_workspace", scope(staged))["report"]
        assert report["ok"], report
        checks = report["report"]["word_checks"]
        proofs = [item["inputs"] for item in checks]
        assert len(proofs) == 2 and all(item["checks"] for item in checks)
        publication = client.call("commit_workspace", scope(staged))
        rows = client.call("inspect_spg", {"package_name": name, "mode": "raw"})["tables"]["functions"]
        for key in cases:
            row = rows[staged["identities"][key]]
            assert row["canonicalTextVersion"] == 1
            assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
            assert row["implHash"] == digest("llmlang-implementation/v2", {
                "function_signature_hash": row["functionSignatureHash"], "body_hash": row["bodyHash"],
                "provided_contract_hash": row["providedContractHash"],
            })
        checkout = clean_git_package(work / "git", publication)
    with session(binary, work / "restored", store) as client:
        restored = client.call("import_package", {"path": str(checkout)})
        assert restored["version_hash"] == publication["version_hash"]
        assert rows == client.call("inspect_spg", {"package_name": name, "mode": "raw"})["tables"]["functions"]
        for kind in ("UWord", "IWord", "USize", "U64", "uword", "Option<Iword>", "Usize", "ISize"):
            valid = kind in ("UWord", "IWord", "USize", "U64")
            response = client.call("find_functions_by_parameter_types", {
                "scope": {"package_name": name}, "parameters": [{"type": {"descriptor": kind}}],
            }, succeeds=valid)
            if valid:
                expected = {"UWord": "size", "IWord": "identity", "U64": "runtime"}.get(kind)
                assert {r["impl_hash"] for r in response["matches"]} == (
                    {staged["identities"][expected]} if expected else set())
        for refused in ("linux-unknown", "macos-aarch64"):
            client.call("build_package", {"package_name": name, "target": refused}, succeeds=False)
        print(publication["version_hash"], flush=True)
        for bits, target in [(64, "linux-x86_64"), (32, "linux-i686")]:
            request = {"package_name": name, "target": target, "optimize": False}
            build = client.call("build_package", request)
            inputs = build["build_inputs"]
            receipts = inputs["word_receipts"]
            assert set(receipts) == set(rows)
            instance = proofs[0 if bits == 32 else 1]
            for key, receipt in receipts.items():
                if key in instance:
                    assert receipt == instance[key]
                assert receipt["body_hash"] == rows[key]["bodyHash"]
                for kind in ("signed", "unsigned"):
                    layout = receipt[kind]
                    abi = "linux-i686-sysv" if bits == 32 else "linux-x86_64-sysv"
                    assert layout["target_abi_profile"] == {"abi": abi, "version": 1}
                    assert layout["word_bits"] == bits
                    assert layout["size_bytes"] == layout["alignment_bytes"] == bits // 8
            assert staged["identities"]["signed"] in instance
            assert staged["identities"]["unsigned"] in instance
            client.call("build_package", {**request, "expected_build_inputs": inputs})
            for field in ("width", "subject", "proof", "missing", "profile"):
                stale = deepcopy(inputs)
                changed = stale["word_receipts"][staged["identities"]["signed"]]
                if field == "missing":
                    del changed["unsigned"]["word_bits"]
                if field == "profile":
                    changed["signed"]["target_abi_profile"]["version"] = 2
                if field == "width":
                    changed["signed"]["word_bits"] = 96 - bits
                if field == "subject":
                    changed["implementation"] = "0" * 64
                if field == "proof":
                    changed["obligations"][0]["possible"][0] = "0"
                error = client.call("build_package", {**request, "expected_build_inputs": stale}, succeeds=False)
                assert error["code"] == "MissingDependency", error
            exports = {key: build["exports"][f"{name}.{key}"] for key in cases}
            witness = work / f"witness{bits}"
            source = f"""
use llmlang_native::*;
fn main() {{
    assert_eq!({exports['signed']}().ok(), Some(-2147483648i64));
    assert_eq!({exports['unsigned']}().ok(), Some(4294967295u64));
    assert_eq!({exports['runtime']}(4294967295).ok(), Some(4294967295u{bits}));
    assert_eq!({exports['runtime']}(u64::MAX).is_err(), {str(bits == 32).lower()});
    assert_eq!({exports['addition']}(41, 1).ok(), Some(42i{bits}));
    assert!({exports['addition']}(i{bits}::MAX, 1).is_err());
    assert_eq!({exports['identity']}(i{bits}::MIN).ok(), Some(i{bits}::MIN));
    assert_eq!({exports['size']}(u{bits}::MAX).ok(), Some(u{bits}::MAX as u64));
}}"""
            run_witness(build, bits, witness, source, emulator)
            print(target, "ok", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--qemu-i386")
    args = parser.parse_args()
    for store in ("file", "sqlite"):
        with TemporaryDirectory() as work:
            exercise(args.server.resolve(), Path(work), args.qemu_i386, store)
