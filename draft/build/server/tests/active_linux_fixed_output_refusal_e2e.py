"""Check exact Linux stat and fstat output diagnostics without publishing an ABI binding."""

import argparse
from pathlib import Path
from tempfile import TemporaryDirectory

from active_linux_stat_layout_e2e import ABI, declaration, identities, snapshot
from bootstrap_current_dependency_e2e import publication_graph, restore
from mcp_e2e import local
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply


TARGET = {"arch": "x86_64", "os": "linux"}
SOURCE = "{ let mut metadata = [0u64; 18]; builtin::syscall(5, fd, &mut metadata) }"
PATH_SOURCE = "{ let mut metadata = [0u64; 18]; builtin::syscall(4, path, &mut metadata) }"
PATH_SIGNATURE = "(path: CString) -> I64"


def attempt(client, workspace, label, source, *, target=TARGET, signature="(fd: U32) -> I64",
            code="ValidationFailed"):
    before = snapshot(client, workspace)
    error = apply(client, workspace, label, [
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "put_function", "id": "probe", "signature": signature, "canonical_body": source,
         "provided_contract": local("plain"), **target},
    ], succeeds=False)
    assert error["code"] == code, error
    assert snapshot(client, workspace) == before
    return error


def exercise(server, path, backend, graph=None):
    expected, _ = identities()
    with session(server, path, backend, shutdown_timeout=45) as client:
        if graph is None:
            workspace = create(client, "syscalls")
        else:
            restore(client, {name: graph[name] for name in ("builtin", "syscalls")})
            workspace = client.call("open_workspace", {"package_name": "syscalls"})
        packages = client.call("inspect_spg", {})["packages"]
        absent = attempt(client, workspace, "missing-layout", SOURCE)
        assert absent["message"] == "fstat preflight requires the exact staged unbound stat layout"
        assert "verification" not in absent
        absent_path = attempt(client, workspace, "missing-path-layout", PATH_SOURCE, signature=PATH_SIGNATURE)
        assert absent_path["message"] == "stat preflight requires the exact staged unbound stat layout"
        assert "verification" not in absent_path
        workspace = apply(client, workspace, "stat-layout", [
            declaration(),
            {"op": "put_structure_layout", "id": "layout", "structure": local("stat"),
             "target_abi_profile": ABI, "fields": []},
            {"op": "put_structure_type", "id": "type", "layout": local("layout")},
        ])
        assert workspace["identities"] == expected, workspace

    with session(server, path, backend, shutdown_timeout=45) as client:
        exact = attempt(client, workspace, "exact-fixed-output", SOURCE)
        assert exact["message"] == "ordinary fixed output requires reviewed provider and caller evidence"
        report = exact["verification"]["fixed_output_operand"]
        assert report == {
            "status": "REFUSED_MISSING_ACTIVE_PROVIDER_PREMISE",
            "scope": "AUTHORED_LEXICAL_LAYOUT_DIAGNOSTIC",
            "target": TARGET, "syscall_number": 5,
            "layout_candidate": {"type_hash": expected["type"], "layout_hash": expected["layout"],
                                 "size_bytes": 144, "alignment_bytes": 8},
            "output": {"raw_argument": 1, "register": "rsi",
                       "operand": "WHOLE_EXCLUSIVE_LOCAL_ARRAY", "element_type": "U64",
                       "element_count": 18, "capacity_bytes": 144,
                       "natural_alignment_bytes": 8, "offset_bytes": 0},
        }, report
        path_error = attempt(client, workspace, "exact-path-output", PATH_SOURCE, signature=PATH_SIGNATURE)
        assert path_error["message"] == exact["message"], path_error
        path_report = path_error["verification"]["fixed_output_operand"]
        assert path_report == {
            **report,
            "syscall_number": 4,
            "input": {
                "raw_argument": 0, "register": "rdi", "operand": "SHARED_C_STRING_PARAMETER",
                "lookup": "PATHNAME", "separation": "DISTINCT_FRESH_OUTPUT_LOCAL",
            },
        }, path_report
        for label, mutation in [
            ("path-shadow", PATH_SOURCE.replace("metadata", "r#path")),
            ("path-substitution", PATH_SOURCE.replace("4, path", "4, other")),
            ("path-slot-swap", PATH_SOURCE.replace("path, &mut metadata", "&mut metadata, path")),
            ("path-count", PATH_SOURCE.replace("&mut metadata", "&mut metadata, 144")),
            ("path-shared-output", PATH_SOURCE.replace("&mut metadata", "&metadata")),
        ]:
            error = attempt(client, workspace, label, mutation, signature=PATH_SIGNATURE)
            assert "whole mutable U64 array reborrow and no count word" in error["message"], error
            assert "verification" not in error
        descriptor_as_path = attempt(client, workspace, "path-descriptor-signature", PATH_SOURCE,
                                     signature="(path: U32) -> I64")
        assert "single CString input" in descriptor_as_path["message"]
        assert "verification" not in descriptor_as_path
        for label, mutation in [
            ("short-array", SOURCE.replace("; 18", "; 17")),
            ("shared-loan", SOURCE.replace("&mut metadata", "&metadata")),
            ("interior-loan", SOURCE.replace("&mut metadata", "&mut metadata[1..]")),
            ("count-slot", SOURCE.replace("&mut metadata", "&mut metadata, 144")),
            ("wrong-argument", SOURCE.replace("5, fd", "5, 0")),
            ("raw-name-shadow", SOURCE.replace("metadata", "r#fd")),
        ]:
            error = attempt(client, workspace, label, mutation)
            assert "whole mutable U64 array reborrow and no count word" in error["message"], error
            assert "verification" not in error
        wrong_target = attempt(client, workspace, "scope", SOURCE, target={"arch": "aarch64", "os": "linux"})
        assert wrong_target["message"] == "fixed output diagnostic requires Linux x86-64 scope"
        wrong_signature = attempt(client, workspace, "signature", SOURCE, signature="(fd: I32) -> I64")
        assert "single U32 input" in wrong_signature["message"]
        if graph is None:
            for number, role in ((0, "WriteBuffer"), (1, "ReadBuffer")):
                dynamic = attempt(
                    client, workspace, f"dynamic-buffer-{number}",
                    f"{{ builtin::syscall({number}, fd, data, count) }}",
                    signature=f"(fd: U32, data: {role}<count>, count: USize) -> I64",
                    code="InvalidArguments",
                )
                assert dynamic["message"] == "operation requires an exact builtin version pin", dynamic
                assert "verification" not in dynamic
        assert client.call("inspect_spg", {})["packages"] == packages
    return report, path_report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--current-catalogs", type=Path, nargs=2, metavar=("FILE", "SQLITE"))
    args = parser.parse_args()
    server = args.server.resolve(strict=True)
    with TemporaryDirectory(prefix="llmlang-fixed-output-refusal-") as temporary:
        base = Path(temporary)
        assert exercise(server, base / "file", "file") == exercise(server, base / "sqlite", "sqlite")
        if args.current_catalogs:
            graphs = [publication_graph(path) for path in args.current_catalogs]
            assert exercise(server, base / "active-file", "file", graphs[0]) == exercise(
                server, base / "active-sqlite", "sqlite", graphs[1],
            )
    print("File and SQLite preserved the draft through the fixed-output refusal and its controls.")
