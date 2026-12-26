"""Replay the archived run_frame preflight against authenticated current Linux I/O."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
from tempfile import TemporaryDirectory

from bootstrap_spg_framing_e2e import historical_package
from mcp_e2e import DRAFT, local
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply

COMPILER = "bootstrap_rust_compiller"
RUN_FRAME = "55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45"
VALIDATOR = "8dc9f7c8411264f3d20a5d692a51828960aa010e4a3bbbdc89606a0f9a10dda4"
RENDERER = "bcf4453a3eca6a08e1cc5c336988377bc51d65a74c604afac9c72e1bb15a6ae3"
EMPTY = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
TARGET = {"arch": "x86_64", "os": "linux"}
IO = ["stdlib.io.stdin", "stdlib.io.read", "stdlib.io.stdout", "stdlib.io.write_all"]
APPEND = "stdlib.extend_from_slice"


def stock_launcher():
    """Read the exact selected Linux main and its ordinary type spelling."""
    package = historical_package(COMPILER)
    interfaces = json.loads((package / "interfaces.json").read_text())
    entry, = (row for row in interfaces if row["name"] == f"{COMPILER}.main")
    bindings = json.loads((package / "bindings.json").read_text())
    binding, = (row for row in bindings if row["interfaceHash"] == entry["interfaceHash"]
                and all(row[key] == value for key, value in TARGET.items()))
    functions = json.loads((package / "functions.json").read_text())
    launcher, = (row for row in functions if row["implHash"] == binding["implHash"])
    signatures = json.loads((package / "function_signatures.json").read_text())
    signature, = (row["functionSignatureContent"] for row in signatures
                  if row["functionSignatureHash"] == launcher["functionSignatureHash"])
    assert signature == "(args: LaunchArgs) -> ExitStatus"
    assert all(launcher[key] == value for key, value in TARGET.items())
    assert launcher["providedContractHash"] == entry["publicContractHash"] == EMPTY
    source, count = re.subn(r"(:\s*|\bas\s+)Usize\b", r"\g<1>USize", launcher["canonicalBody"])
    assert count == 4
    call = f"{COMPILER}::run_frame()"
    assert source.count(call) == 1
    assert re.search(r"\b0\s*=>\s*0\b", source)
    assert f"if mode == 0 {{ return {call} as I32; }}" in source

    return binding["implHash"], signature, source


def check_stock_launcher(client, workspace):
    """Exercise the selected Linux main, including its no-argument frame edge."""
    implementation, signature, source = stock_launcher()
    call = f"{COMPILER}::run_frame()"
    address = {"workspace_id": workspace["workspace_id"]}
    before = client.call("inspect_workspace", address)
    raw = {**address, "mode": "raw"}
    tables = client.call("inspect_spg", raw)["tables"]
    for name, proposed, message in (
        ("stock-launcher", source, f"missing exact unified Linux binding for {COMPILER}.run_frame"),
        ("stock-launcher-archived-frame", source.replace(call, f'call("{RUN_FRAME}", "{EMPTY}")', 1),
         "archived run_frame is not the selected ordinary Linux binding"),
    ):
        error = apply(client, workspace, name, [{
            "op": "put_function", "id": "main", "signature": signature,
            "canonical_body": proposed, "provided_contract": EMPTY, **TARGET,
        }], succeeds=False)
        assert (error["code"], error["message"]) == ("ValidationFailed", message), (name, error)
        receive = error["verification"]["compiler_launcher_receive"]
        assert receive["provider_evidence"]["status"] == "CHECKED_CONDITIONAL", receive
        assert receive["buffer_capacity"] == 98_305
        assert client.call("inspect_workspace", address) == before
        assert client.call("inspect_spg", raw)["tables"] == tables
    return implementation


def archived_source():
    """Recover the entire frame body and update only its admitted size-type spelling."""
    package = historical_package(COMPILER)
    functions = json.loads((package / "functions.json").read_text())
    signatures = json.loads((package / "function_signatures.json").read_text())
    frame, = (row for row in functions if row["implHash"] == RUN_FRAME)
    signature, = (row for row in signatures if row["functionSignatureHash"] == frame["functionSignatureHash"])
    assert signature["functionSignatureContent"] == "() -> U8"
    assert {key: frame[key] for key in TARGET} == TARGET and frame["providedContractHash"] == EMPTY
    source = frame["canonicalBody"]
    calls = re.findall(r'\bcall\s*\(\s*"([0-9a-f]{64})"\s*,\s*"([0-9a-f]{64})"', source)
    assert calls == [(pin, EMPTY) for pin in (VALIDATOR, VALIDATOR, RENDERER, RENDERER, VALIDATOR, RENDERER)]
    return re.sub(r"\bUsize\b", "USize", source)


def import_receipt(client, root, receipt):
    """Check the receipt's archived file digests and independently authenticate its package identities."""
    for name in ("builtin", "syscalls", "stdlib"):
        publication = receipt["publications"][name]
        path = root / "packages" / name
        for filename, checksum in publication["archive_files"].items():
            assert sha256((path / filename).read_bytes()).hexdigest() == checksum, (name, filename)
        imported = client.call("import_package", {"path": str(path)})
        assert all(imported[key] == publication[key] for key in ("version_hash", "imports")), (name, imported)
    return client.call("inspect_spg", {"package_name": "stdlib", "mode": "raw"})["tables"]


def retain_types(client, workspace, tables):
    """Retain the selected stdlib's nominal declarations without reconstructing historical types."""
    wanted = {"stdlib.FileAccess", "stdlib.IoError", "stdlib.ReadOutcome"}
    enums = [row for row in tables["constants"].values() if row["name"] in wanted]
    assert {row["name"] for row in enums} == wanted
    expected = {}
    operations = []
    for row in enums:
        name = row["name"]
        local_id = name.rsplit(".", 1)[1]
        enum = row["canonicalDeclaration"]["enumeration"]
        operations.append({
            "op": "put_enum", "id": local_id, "name": name,
            "copy_policy": "forbidden" if enum.get("copyForbidden") else "copyable",
            "variants": [{"payload": [], **variant} for variant in enum["variants"]],
        })
        expected[local_id] = row["constantHash"]
    workspace = apply(client, workspace, "retained-enums", operations)
    assert workspace["identities"] == expected

    records = {}
    operations = []
    for row in tables["structures"].values():
        declaration = row["canonicalDeclaration"]
        name = declaration["name"].rsplit(".", 1)[1]
        if name not in ("File", "TransferError"):
            continue
        fields = []
        for field in declaration["fields"]:
            kind = field["kind"]
            shape = {"constant_hash": kind["constantHash"]} if "constantHash" in kind else kind["scalar"]
            fields.append({"name": field["name"], "type": shape})
        operations.append({
            "op": "put_structure", "id": name, "name": declaration["name"],
            "copy_policy": declaration["copyPolicy"], "fields": fields,
            "parents": declaration.get("parents", []),
            **{key: declaration[key] for key in ("cleanup", "resource") if key in declaration},
        })
        records[name] = row["structImplHash"]
    assert set(records) == {"File", "TransferError"}
    workspace = apply(client, workspace, "retained-records", operations)
    assert workspace["identities"] == records
    return workspace, records


def retain_interfaces(client, workspace, tables):
    """Stage the exact read contract and save the write prototype for a missing-declaration control."""
    interfaces = {row["name"]: row for row in tables["interfaces"].values() if row["name"] in IO}
    assert set(interfaces) == set(IO)
    declarations = []
    expected = {}
    for name in IO:
        interface = interfaces[name]
        contract = interface["publicContractHash"]
        contract_id = f"contract_{contract}"
        if contract_id not in expected:
            rules = [
                {"kind": row["kind"], "predicate": row["predicate"]["expression"]}
                for row in tables["contract_rules"].values() if row["contractHash"] == contract
            ]
            declarations.append({"op": "put_contract", "id": contract_id, "rules": rules})
            expected[contract_id] = contract
        local_id = name.rsplit(".", 1)[1]
        signature = tables["function_signatures"][interface["functionSignatureHash"]]["functionSignatureContent"]
        declarations.append({"op": "put_interface", "id": local_id, "name": name,
                             "signature": signature, "public_contract": local(contract_id)})
        expected[local_id] = interface["interfaceHash"]
    write = declarations.pop()
    assert write["id"] == "write_all"
    write["public_contract"] = expected[write["public_contract"]["local"]]
    workspace = apply(client, workspace, "retained-io-before-write", declarations)
    assert workspace["identities"] == {key: pin for key, pin in expected.items() if key != "write_all"}
    return workspace, interfaces, write


def retain_append(client, workspace, tables, publication):
    """Retain the selected vector prototype when the same stdlib supplies I/O."""
    if APPEND not in publication["exports"]:
        return workspace, None
    interface, = (row for row in tables["interfaces"].values() if row["name"] == APPEND)
    contract = interface["publicContractHash"]
    signature = tables["function_signatures"][interface["functionSignatureHash"]]["functionSignatureContent"]
    rules = [{"kind": row["kind"], "predicate": row["predicate"]["expression"]}
             for row in tables["contract_rules"].values() if row["contractHash"] == contract]
    workspace = apply(client, workspace, "retained-append", [
        {"op": "put_contract", "id": "append_contract", "rules": rules},
        {"op": "put_interface", "id": "append", "name": APPEND,
         "signature": signature, "public_contract": local("append_contract")},
    ])
    assert workspace["identities"] == {"append_contract": contract, "append": interface["interfaceHash"]}
    return workspace, interface


def check_append(report, interface, publication):
    dispatch = report["dispatch"]
    append = dispatch["append_provider"]
    if interface is None:
        assert append["status"] == "REJECTED", append
        return None
    assert append["status"] == "CHECKED_CONDITIONAL", append
    assert append["source_hash"] == dispatch["append_source_hash"], append
    assert append["requirement"] == {
        "package_slot": "stdlib", "qualified_interface": APPEND,
        "required_interface_hash": interface["interfaceHash"],
        "required_contract_hash": interface["publicContractHash"],
        "function_signature_hash": interface["functionSignatureHash"],
    }, append
    call = append["call"]
    assert call["required_contract_hash"] == interface["publicContractHash"], call
    assert publication["exports"][APPEND] == f"llmlang_source_{call['callee_impl_hash']}", call
    selected = call["binding"]["interface"]
    assert selected["interface_hash"] == interface["interfaceHash"], selected
    assert selected["version_hash"] == publication["version_hash"], selected
    assert re.fullmatch("[0-9a-f]{64}", append["query_hash"]), append
    return append["query_hash"]


def expect_refusal(client, workspace, key, source, message, *, code="ValidationFailed", functions=None):
    """Require an atomic authoring refusal and return the scoped diagnostic."""
    address = {"workspace_id": workspace["workspace_id"]}
    before = client.call("inspect_workspace", address)
    raw_before = client.call("inspect_spg", {**address, "mode": "raw"})["tables"]
    assert before["revision"] == workspace["revision"]
    if functions is None:
        assert not before["exports"] and not raw_before["functions"] and not raw_before["bindings"]
    else:
        assert raw_before["functions"] == functions
    error = apply(client, workspace, key, [{
        "op": "put_function", "id": "run_frame", "signature": "() -> U8",
        "canonical_body": source, "provided_contract": EMPTY, **TARGET,
    }], succeeds=False)
    assert error["code"] == code and message in error["message"], error
    assert client.call("inspect_workspace", address) == before
    assert client.call("inspect_spg", {**address, "mode": "raw"})["tables"] == raw_before
    return error.get("verification", {}).get("compiler_frame_io")


def check_report(report, publication, interfaces, records, tables):
    """Compare the exact conditional requirements and replayed provider bindings to the receipt."""
    assert report is not None
    assert report["stdlib_version"] == publication["version_hash"]
    for name, requirement in zip(IO, report["requirements"], strict=True):
        interface = interfaces[name]
        assert requirement == {
            "package_slot": "stdlib", "qualified_interface": name,
            "required_interface_hash": interface["interfaceHash"],
            "required_contract_hash": interface["publicContractHash"],
            "function_signature_hash": interface["functionSignatureHash"],
        }, requirement
    dispatch = report["dispatch"]
    for name, pin in [("validator", VALIDATOR), ("renderer", RENDERER)]:
        assert dispatch[name] == {
            "reference": {"impl_hash": pin, "required_contract_hash": EMPTY},
            "status": "MISSING_UNIFIED_PROVIDER",
        }, dispatch
    evidence = report["provider_evidence"]
    assert evidence["status"] == "CHECKED_CONDITIONAL", evidence
    assert evidence["target"] == [TARGET["arch"], TARGET["os"]]
    assert evidence["stdlib"] == {key: publication[key] for key in ("version_hash", "imports")}
    assert evidence["file"] == records["File"]
    cleanup_interface, = (row["interfaceHash"] for row in tables["interfaces"].values()
                          if row["name"] == "stdlib.File.dispose")
    for build in publication["build_inputs"].values():
        cleanup, = (binding["impl_hash"] for binding in build["bindings"]
                    if binding["interface_hash"] == cleanup_interface)
        assert evidence["cleanup"] == cleanup, evidence
    for name, call in zip(IO, evidence["calls"], strict=True):
        binding = call["binding"]
        interface = interfaces[name]
        assert publication["exports"][name] == f"llmlang_source_{call['callee_impl_hash']}"
        assert call["required_contract_hash"] == interface["publicContractHash"]
        assert binding["interface"]["interface_hash"] == interface["interfaceHash"]
        assert binding["interface"]["version_hash"] == publication["version_hash"]
        assert {binding["target_arch"], binding["binding_arch"]} == {TARGET["arch"]}
        assert {binding["target_os"], binding["binding_os"]} == {TARGET["os"]}
    receive = evidence["receive_bounds"]
    assert receive["status"] == "CHECKED_CONDITIONAL" and receive["capacity"] == 1285
    assert receive["read_query_hash"] == evidence["read_query_hash"]
    assert receive["arithmetic"]["termination"] == "unproved"
    windows = dispatch["window_bounds"]
    assert windows["status"] == "CHECKED_CONDITIONAL", windows
    assert windows["source_hash"] == dispatch["window_source_hash"]
    assert windows["receive_query_hash"] == receive["query_hash"]
    assert windows["arithmetic"]["end_before_guards_max"] == 65540
    assert re.fullmatch("[0-9a-f]{64}", windows["query_hash"]), windows
    for name in ["query_hash", "stdin_ownership_query_hash", "stdout_ownership_query_hash",
                 "read_query_hash", "read_native_query_hash", "write_all_query_hash", "write_all_native_query_hash"]:
        assert re.fullmatch("[0-9a-f]{64}", evidence[name]), (name, evidence)
    ownership = report["ownership"]
    assert ownership["status"] == "CHECKED_CONDITIONAL", ownership
    assert ownership["source"] == {
        "source_hash": windows["source_hash"], "provided_contract": EMPTY,
        "input_owner": "input", "output_owner": "stdout",
    }
    assert ownership["target"] == evidence["target"] and ownership["file"] == records["File"]
    assert ownership["signature"] == "() -> U8"
    assert ownership["requirements"] == report["requirements"]
    assert ownership["calls"] == evidence["calls"]
    assert ownership["provider_query_hash"] == evidence["query_hash"]
    for descriptor, name in enumerate(("stdin", "stdout")):
        stream = ownership[name]
        assert stream["ownership_query_hash"] == evidence[f"{name}_ownership_query_hash"], stream
        assert stream["source"]["duplicate_operands"] == [descriptor, 1030, 3], stream
        assert stream["source"]["requested_access"] == descriptor, stream
        assert stream["fcntl"]["binding"]["interface"]["name"] == "syscalls.fcntl", stream
        assert stream["primitive"]["binding"]["interface"]["name"] == "builtin.syscall", stream
    cleanup = ownership["cleanup"]
    assert cleanup["selection"]["impl_hash"] == evidence["cleanup"]
    assert cleanup["selection"]["interface_hash"] == cleanup_interface
    assert cleanup["selection"]["version_hash"] == publication["version_hash"]
    assert cleanup["close"]["binding"]["interface"]["name"] == "syscalls.close", cleanup
    assert cleanup["close"]["binding"]["provider_inputs_hash"] == (
        ownership["stdin"]["fcntl"]["binding"]["provider_inputs_hash"]
    )
    assert ownership["premises"]["outer_error_unwind_termination"] == "unproved"
    paths = {path["terminal"]: path for path in ownership["paths"]}
    assert len(paths) == 15
    for name, (status, owners) in {
        "stdin_failure": (2, []), "read_full": (1, ["input"]), "read_error": (2, ["input"]),
        "paired_window_refusal": (1, ["input"]), "single_validator_refusal": (1, ["input"]),
        "empty_output": (1, ["input"]), "stdout_failure": (2, ["input"]),
        "write_success": (0, ["output", "input"]), "write_error": (2, ["output", "input"]),
    }.items():
        path = paths[name]
        assert path["status"] == status and path["observed"]["release_attempts"] == owners, path
    assert paths["stdout_failure"]["observed"]["writes"] == []
    assert paths["write_error"]["observed"]["writes"] == ["error"]
    assert paths["write_success"]["steps"][-4:] == [
        {"event": "write", "value": "success"}, {"event": "end_loan", "value": "output"},
        {"event": "release_attempt", "value": "output"}, {"event": "release_attempt", "value": "input"},
    ]
    assert re.fullmatch("[0-9a-f]{64}", ownership["query_hash"]), ownership
    return evidence["query_hash"], windows["query_hash"], ownership["query_hash"]


def stage_frame_dependencies(client, workspace, tables, publication, source, *, functions=None):
    """Retain the exact local call declarations, including a missing-write control."""
    workspace, records = retain_types(client, workspace, tables)
    workspace, interfaces, write = retain_interfaces(client, workspace, tables)
    assert expect_refusal(client, workspace, "missing-write", source,
                          "requires the exact stdlib.io.write_all prototype",
                          code="InvalidArguments", functions=functions) is None
    workspace = apply(client, workspace, "retained-write", [write])
    assert workspace["identities"] == {"write_all": interfaces[IO[-1]]["interfaceHash"]}
    workspace, append = retain_append(client, workspace, tables, publication)
    return workspace, interfaces, records, append


def check_staged_frame(client, workspace, tables, publication, source, interfaces, records, append, *, functions=None):
    """Require the verified-preflight refusal and check the conditional evidence."""
    report = expect_refusal(
        client, workspace, "exact-archived-frame", source,
        "requires verified resource transfer, cleanup and validator/renderer providers",
        functions=functions,
    )
    query = check_report(report, publication, interfaces, records, tables)
    return (*query, check_append(report, append, publication))


def check_backend(server, directory, backend, root, receipt, source):
    """Stage the dependency before checking the exact archived frame and its negative controls."""
    with session(server, directory, backend) as client:
        tables = import_receipt(client, root, receipt)
        publication = receipt["publications"]["stdlib"]
        workspace = apply(client, create(client, COMPILER), "pinned-stdlib", [{
            "op": "put_import", "library": "stdlib", "type": "native_package",
            "version": publication["version_hash"],
        }])
        workspace, interfaces, records, append = stage_frame_dependencies(
            client, workspace, tables, publication, source,
        )
        launcher = check_stock_launcher(client, workspace)
        print(f"{backend}: Linux main {launcher} checked its receive prefix and refused its missing frame binding. "
              "The archived direct call also refused.",
              flush=True)
        query = check_staged_frame(client, workspace, tables, publication, source, interfaces, records, append)
        for name, old, new, message in [
            ("changed-loop", "used == limit", "used < limit",
             "preserve exclusive bounds, progress and outcome order"),
            ("changed-window", "used - split < 9", "used - split < 8",
             "preserve the ordered header and both bounded record windows"),
            ("annotated-window", "let output = if", "#[allow(unused)] let output = if",
             "requires an unannotated output initializer"),
            ("changed-render", "helper_body , true", "helper_body , false",
             "must preserve both validation guards"),
        ]:
            changed = source.replace(old, new, 1)
            assert changed != source, name
            assert expect_refusal(client, workspace, name, changed, message) is None
        aliased = source.replace("let mut stdout", "let mut input", 1).replace("& mut stdout", "& mut input", 1)
        assert aliased != source
        assert expect_refusal(client, workspace, "shadowed-owner", aliased,
                              "frame ownership requires distinct lexical input and output owners") is None
        print(f"{backend}: exact run_frame refused, I/O query {query[0]}, window query {query[1]}, "
              f"ownership query {query[2]}, six controls unchanged")
        if query[3] is not None:
            print(f"{backend}: combined stdlib append query {query[3]}")
        return query


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("receipt_directory", type=Path, help="regenerate_linux_io.py output")
    args = parser.parse_args()
    root = args.receipt_directory.resolve()
    receipt = json.loads((root / "replay.json").read_text())
    assert receipt["schema"] == "llmlang-linux-io-regeneration/v2" and receipt["target"] == TARGET
    source = archived_source()
    with TemporaryDirectory(prefix="bootstrap-current-frame-preflight-") as work:
        queries = {
            check_backend(args.server.resolve(), Path(work) / backend, backend, root, receipt, source)
            for backend in ("file", "sqlite")
        }
    assert len(queries) == 1, queries


if __name__ == "__main__":
    main()
