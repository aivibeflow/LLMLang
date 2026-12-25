"""Check active linux_net authoring and exact-layout cold replay."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import shutil
from tempfile import TemporaryDirectory

from mcp_e2e import local
from linux_net_package import ADDRESS, LOOPBACK_BODY, LOOPBACK_RESULT, TARGET, operations
from sockaddr_projection_reference import constructor_hash, observe
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_stdlib_vector_e2e import run_native_witness


PACKAGE = "linux_net"
ABI = {"abi": "linux-x86_64-sysv", "version": 1}
RECORD = "fc0ee5b11d681cc82910e01cdb4eae7828d690cea2b2238b5815d2ba4a1018b7"
LAYOUT = "ac1baf70c4426ff85fa1aa8578e4a8776440b69983d00c7a7086ba29613fe940"
TYPE = "d0ac0b047eb59170efe48fc18c089ea4a172cdc18ca91d6b29cb00202e492c9e"
ARCHIVED_CONSTRUCTOR_BODY = "5d125c77da7dc3a79cd2f81c0d00d200ff2ed7bb14a378e8e5d4f39ecfbf5933"
CONSTRUCTOR = "d3e6ee306f71adcc819e8526d24a54370cf82a54e8f0597582df1a6da31292d1"
CONSTRUCTOR_ONLY = "5ebc3d5b8c511e63c77bfda90e5b6b6875efbb358b55701a85f0e445799431e1"
OWNER_REFUSAL = "unified exact structure selection requires local stdlib.File or linux_net.SockaddrIn"
LAYOUT_REFUSAL = "SockaddrIn structure selection requires its exact local Linux SysV layout"


def build(client, version, level, size, expected=None):
    arguments = {"package_name": PACKAGE, "expected_version_hash": version,
                 "target": "linux-x86_64", "optimize": level == 3}
    if expected is not None:
        arguments["expected_build_inputs"] = expected
    built = client.call("build_package", arguments)
    exports = {"linux_net.sockaddr_in_loopback": f"llmlang_source_{CONSTRUCTOR}"}
    if size is not None:
        exports["linux_net.sockaddr_in_size"] = f"llmlang_source_{size}"
    assert built["exports"] == exports, built
    return built


def assert_atomic_refusal(client, workspace, label, changes, expected=None):
    scope = {"workspace_id": workspace["workspace_id"]}
    inspection = {**scope, "mode": "raw"}
    before = client.call("inspect_workspace", scope)
    tables = client.call("inspect_spg", inspection)["tables"]
    error = apply(client, workspace, label, changes, succeeds=False)
    assert error["code"] in ("InvalidArguments", "ValidationFailed"), error
    if expected is not None:
        assert error["message"] == expected, error
    assert client.call("inspect_workspace", scope) == before
    assert client.call("inspect_spg", inspection)["tables"] == tables


def select_type(chosen, *, prior=None, abi=ABI):
    return {"op": "bind_structure_type", "name": ADDRESS, "target_abi_profile": abi,
            "chosen_type": chosen, "expected_type": prior}


def size_operations(body, rules, *, arch="x86_64", os="linux"):
    return [
        {"op": "put_contract", "id": "size_contract", "rules": rules},
        {"op": "put_function", "id": "size", "signature": "() -> U64",
         "canonical_body": body, "provided_contract": local("size_contract"), "arch": arch, "os": os},
    ]


def check_backend(binary, directory, backend, constructor_replay, selection_refusal, proof_case, *, levels=(0, 3)):
    with session(binary, directory, backend) as client:
        workspace = create(client, PACKAGE)
        declaration, = (item for item in operations() if item["op"] == "put_structure")
        declared = apply(client, workspace, "active-address-declaration", [declaration])
        assert declared["identities"] == {"address": RECORD}, declared
        assert declared["manifest"]["language_version"] == "2.5.8.1.1", declared
        assert declared["manifest"]["dependencies"] == {}, declared
        laid_out = apply(client, declared, "active-address-layout", [{
            "op": "put_structure_layout", "id": "layout", "structure": RECORD,
            "target_abi_profile": ABI, "fields": [],
        }, {"op": "put_structure_type", "id": "type", "layout": local("layout")}])
        assert laid_out["identities"] == {"layout": LAYOUT, "type": TYPE}, laid_out
        scope = {"workspace_id": laid_out["workspace_id"]}
        tables = client.call("inspect_spg", {**scope, "mode": "raw"})["tables"]
        assert tables["structure_layouts"][LAYOUT] == {
            "layoutDescriptor": {"alignment": "4", "arrayStride": "16", "size": "16",
                                 "fieldOffsets": ["0", "2", "4", "8", "12"], "trailingPadding": "0"},
            "layoutHash": LAYOUT, "structImplHash": RECORD,
            "targetAbiProfile": {"abi": ABI["abi"], "version": "1"},
        }
        assert tables["structure_types"][TYPE] == {"layoutHash": LAYOUT, "typeHash": TYPE}
        assert not any(tables[name] for name in ("imports", "functions", "structure_bindings"))

        if selection_refusal:
            assert_atomic_refusal(client, laid_out, "select-active-address-layout", [select_type(TYPE)],
                                  "unified exact structure selection currently supports stdlib.File")
            selected_layout = laid_out
        else:
            exact_query = f"{{ return size_of::<Record_{RECORD}>(); }}"
            assert_atomic_refusal(client, laid_out, "unselected-layout-query", size_operations(exact_query, []),
                                  "missing selected local SockaddrIn layout size")
            selected_layout = apply(client, laid_out, "select-active-address-layout", [select_type(TYPE)])
            selected_tables = client.call("inspect_spg", {**scope, "mode": "raw"})["tables"]
            binding, = selected_tables["structure_bindings"].values()
            assert binding["structureName"] == ADDRESS and binding["typeHash"] == TYPE, binding
            assert binding["targetAbiProfile"] == {"abi": ABI["abi"], "version": "1"}, binding
            assert binding["versionHash"] in selected_tables["versions"], binding

            wrong_owner = create(client, "linux_net_impostor")
            assert_atomic_refusal(client, wrong_owner, "wrong-owner", [select_type(TYPE)], OWNER_REFUSAL)
            assert_atomic_refusal(client, selected_layout, "wrong-abi-version",
                                  [select_type(TYPE, prior=TYPE, abi={**ABI, "version": 2})])
            layout_operation = {"op": "put_structure_layout", "id": "other_layout", "structure": RECORD,
                                "target_abi_profile": ABI, "fields": []}
            type_operation = {"op": "put_structure_type", "id": "other_type", "layout": local("other_layout")}
            selector = select_type(local("other_type"), prior=TYPE)
            wrong_fields = [{**field, "type": "U32"} if field["name"] == "port" else field
                            for field in declaration["fields"]]
            assert_atomic_refusal(client, selected_layout, "wrong-field-shape", [
                {**declaration, "id": "other_record", "fields": wrong_fields},
                {**layout_operation, "structure": local("other_record")}, type_operation, selector,
            ], LAYOUT_REFUSAL)
            assert_atomic_refusal(client, selected_layout, "wrong-field-layout", [
                {**layout_operation, "fields": [{"name": "port", "options": [{"byte_order": "net"}]}]},
                type_operation, selector,
            ], LAYOUT_REFUSAL)
        assert client.call("inspect_spg", {})["packages"] == []

        exact_record = json.dumps({"struct_impl_hash": RECORD}, separators=(",", ":"))
        signature = f"(port: U16) -> {exact_record}"
        constructor = apply(client, selected_layout, "exact-constructor", [{
            "op": "put_contract", "id": "result", "rules": [{"kind": "ensures", "predicate": LOOPBACK_RESULT}],
        }, {
            "op": "put_function", "id": "constructor", "signature": signature,
            "canonical_body": LOOPBACK_BODY.replace(f"record::{ADDRESS.replace('.', '::')}", f"Record_{RECORD}"),
            "provided_contract": local("result"), **TARGET,
        }])
        assert constructor["identities"]["constructor"] == CONSTRUCTOR
        exact_query = f"{{ return size_of::<Record_{RECORD}>(); }}"
        historical = f"{{ total_scalar({exact_query}) }}"
        equality = [{"kind": "ensures", "predicate": "result == 16"}]
        assert_atomic_refusal(client, constructor, "total-layout-query", size_operations(historical, equality),
                              "total and overflow-option unified bodies are outside this increment")
        size = None
        choice = constructor
        if selection_refusal:
            missing = apply(client, constructor, "ordinary-layout-query", size_operations(exact_query, equality),
                            succeeds=False)
            assert missing["code"] == "InvalidArguments", missing
            assert missing["message"] in ("unresolved exact layout query record", "missing selected local SockaddrIn layout size"), missing
        else:
            requested_rules = [] if proof_case == "rule-free" else equality
            assert_atomic_refusal(client, constructor, "other-target-layout-query",
                                  size_operations(exact_query, requested_rules, arch="aarch64", os="macos"))
            stale = exact_query.replace(RECORD, "ba" * 32)
            assert_atomic_refusal(client, constructor, "stale-layout-query", size_operations(stale, requested_rules),
                                  "layout size must use the selected local SockaddrIn declaration")
            choice = apply(client, constructor, "ordinary-layout-query", size_operations(exact_query, requested_rules))
            size = choice["identities"]["size"]
        print(f"{backend}: checked {TYPE} and retained the constructor and layout-query controls")
        if not constructor_replay:
            return
        exports = [{
            "op": "put_interface", "id": "api", "name": "linux_net.sockaddr_in_loopback",
            "signature": signature, "public_contract": constructor["identities"]["result"],
        }, {
            "op": "bind", "interface": local("api"), "implementation": CONSTRUCTOR,
            "expected_implementation": None, **TARGET,
        }]
        if size is not None:
            public = choice["identities"]["size_contract"]
            if proof_case == "wrong-public":
                exports.append({"op": "put_contract", "id": "wrong_size", "rules": [
                    {"kind": "ensures", "predicate": "result == 17"},
                ]})
                public = local("wrong_size")
            exports.extend([{
                "op": "put_interface", "id": "size_api", "name": "linux_net.sockaddr_in_size",
                "signature": "() -> U64", "public_contract": public,
            }, {
                "op": "bind", "interface": local("size_api"), "implementation": size,
                "expected_implementation": None, **TARGET,
            }])
        selected = apply(client, choice, "socket-address-api", exports)
        if proof_case == "wrong-public":
            revision = {**scope, "expected_revision": selected["revision"]}
            report = client.call("verify_workspace", revision)["report"]
            assert not report["ok"], report
            assert any(check["status"] == "UNVERIFIED" for check in report["report"]["layout_size_checks"]), report
            error = client.call("commit_workspace", revision, succeeds=False)
            assert error["code"] == "VerificationFailed", error
            assert client.call("inspect_spg", {})["packages"] == []
            return
        verification = verify(client, selected)
        checks = verification["report"]["report"]["record_result_checks"]
        assert {check["kind"] for check in checks} == {"body_conformance", "public_refinement"}
        assert all(check["status"] == "VERIFIED" and check["implementation_hash"] == CONSTRUCTOR
                   for check in checks)
        if size is not None:
            size_check, = verification["report"]["report"]["layout_size_checks"]
            assert size_check["status"] == "VERIFIED", size_check
            premise = size_check["platform_premise"]
            assert (premise["implementation_hash"], premise["declaration_hash"], premise["type_hash"],
                    premise["layout_hash"], premise["geometry"]["size"]) == (size, RECORD, TYPE, LAYOUT, 16), premise
        publication = publish(client, selected)
        version = publication["version_hash"]
        assert publication["imports"] == {}
        if selection_refusal:
            assert version == CONSTRUCTOR_ONLY
        if size is not None:
            assert premise["owner_version_hash"] == version
        receipts = {level: build(client, version, level, size)["build_inputs"] for level in levels}
        snapshot = clean_git_package(directory / "active-linux-net-git", publication)

    with session(binary, directory / "cold", backend) as client:
        imported = client.call("import_package", {"path": str(snapshot)})
        assert imported["version_hash"] == version, imported
        for level, receipt in receipts.items():
            artifact = build(client, version, level, size, receipt)
            size_check = "" if size is None else f"    assert_eq!(llmlang_native::llmlang_source_{size}().unwrap(), 16);"
            run_native_witness(directory, artifact, level, "constructor", f"""
fn main() {{
{size_check}
    for port in 0..=u16::MAX {{
        let address = llmlang_native::llmlang_source_{CONSTRUCTOR}(port);
        assert_eq!(std::mem::size_of_val(&address), 16);
        assert_eq!(address.family.to_le_bytes(), [2, 0]);
        assert_eq!(address.port.to_le_bytes(), port.to_be_bytes());
        assert_eq!(address.address.to_le_bytes(), [127, 0, 0, 1]);
        assert_eq!((address.padding_first, address.padding_second), (0, 0));
    }}
}}
""")
    print(f"{backend}: cold {list(receipts)} replay matched all 65,536 ports at {version}")
    return {"version_hash": version, "archive": snapshot, "build_inputs": receipts,
            "layout": premise if size is not None else None}


def capture(output, file_result, sqlite_result):
    """Retain the package only after both stores agree on its exact build inputs."""
    if output.exists():
        raise ValueError(f"output already exists: {output}")
    def digests(archive):
        return {path.name: sha256(path.read_bytes()).hexdigest()
                for path in archive.iterdir() if path.is_file()}

    file_bytes = digests(file_result["archive"])
    sqlite_bytes = digests(sqlite_result["archive"])
    history = {"verification_runs.dump", "verification_runs.index.pb"}
    assert {name: digest for name, digest in file_bytes.items() if name not in history} == {
        name: digest for name, digest in sqlite_bytes.items() if name not in history
    }
    for key in ("version_hash", "build_inputs", "layout"):
        assert file_result[key] == sqlite_result[key], key
    with TemporaryDirectory(dir=output.parent, prefix=".linux-net-") as work:
        staged = Path(work) / "verified"
        shutil.copytree(file_result["archive"], staged / "packages" / PACKAGE)
        receipt = {
            "schema": "llmlang-linux-net-regeneration/v1",
            "target": TARGET,
            "version_hash": file_result["version_hash"],
            "layout": file_result["layout"],
            "build_inputs": file_result["build_inputs"],
            "archive_files": file_bytes,
            "sqlite_verification_history": {name: sqlite_bytes[name] for name in history if name in sqlite_bytes},
            "ports_checked_per_build": 65_536,
        }
        (staged / "replay.json").write_text(json.dumps(receipt, indent=2, sort_keys=True) + "\n",
                                           encoding="utf-8")
        staged.rename(output)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--check-archive", action="store_true",
                        help="also compare the retained archive with its independent Rust byte oracle")
    parser.add_argument("--check-constructor", action="store_true",
                        help="also verify, publish and cold-replay the active native exports")
    parser.add_argument("--proof-case", choices=("equality", "rule-free", "wrong-public"), default="equality")
    parser.add_argument("--expect-selection-refusal", action="store_true",
                        help="replay the original authoring boundary before the SockaddrIn selection change")
    parser.add_argument("--output", type=Path, help="retain the verified unified package and cold build receipt")
    args = parser.parse_args()
    if args.proof_case != "equality" and (args.expect_selection_refusal or not args.check_constructor):
        parser.error("specialized proof cases require the current active layout and --check-constructor")
    if args.output and (args.expect_selection_refusal or not args.check_constructor or args.proof_case != "equality"):
        parser.error("--output requires the complete active equality replay")
    binary = args.server.resolve()
    assert constructor_hash() == ARCHIVED_CONSTRUCTOR_BODY
    with TemporaryDirectory(prefix="llmlang-active-linux-net-") as work:
        results = {
            backend: check_backend(binary, Path(work) / backend, backend,
                                   args.check_constructor, args.expect_selection_refusal, args.proof_case)
            for backend in ("file", "sqlite")
        }
        versions = {result["version_hash"] if result else None for result in results.values()}
        assert len(versions) == 1, versions
        if args.output:
            capture(args.output.resolve(), results["file"], results["sqlite"])
    if args.check_archive:
        observe(binary)


if __name__ == "__main__":
    main()
