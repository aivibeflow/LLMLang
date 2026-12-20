"""Replay four exact scalar stdio forwards against a cold Linux I/O publication."""

import argparse
import json
from pathlib import Path
import re
from tempfile import TemporaryDirectory

from bootstrap_current_frame_preflight_e2e import (
    EMPTY, TARGET, import_receipt, retain_interfaces, retain_types,
)
from mcp_e2e import DRAFT
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply


OWNER = "bootstrap_scalar_stdio"
NAMES = ("stdin", "stdout", "read", "write_all")


def archive_sources():
    archive = DRAFT / "packages" / OWNER
    rows = json.loads((archive / "functions.json").read_text())
    return {
        name: next(row["canonicalBody"] for row in rows
                   if f"stdlib::io::{name}(" in row["canonicalBody"])
        for name in NAMES
    }


def check_backend(client, root, receipt, sources):
    publication = receipt["publications"]["stdlib"]
    tables = import_receipt(client, root, receipt)
    workspace = apply(client, create(client, OWNER), "pinned-stdlib", [{
        "op": "put_import", "library": "stdlib", "type": "native_package",
        "version": publication["version_hash"],
    }])
    workspace, records = retain_types(client, workspace, tables)
    workspace, interfaces, write = retain_interfaces(client, workspace, tables)
    workspace = apply(client, workspace, "retained-write", [write])
    assert workspace["identities"] == {"write_all": interfaces["stdlib.io.write_all"]["interfaceHash"]}

    address = {"workspace_id": workspace["workspace_id"]}
    inspection = {**address, "mode": "raw"}
    before = client.call("inspect_workspace", address)
    raw = client.call("inspect_spg", inspection)["tables"]
    assert not before["exports"]
    assert not any(raw[table] for table in ("functions", "bindings", "structure_bindings"))
    assert raw["structures"] == {pin: tables["structures"][pin] for pin in records.values()}

    def refuse(label, operation):
        error = apply(client, workspace, label, [operation], succeeds=False)
        assert error["code"] in ("ValidationFailed", "InvalidArguments"), error
        assert client.call("inspect_workspace", address) == before
        assert client.call("inspect_spg", inspection)["tables"] == raw
        return error

    queries = {}
    for name, source in sources.items():
        interface = interfaces[f"stdlib.io.{name}"]
        signature_hash = interface["functionSignatureHash"]
        signature = tables["function_signatures"][signature_hash]["functionSignatureContent"]
        required = interface["publicContractHash"]
        assert (required != EMPTY) == (name == "read")
        selected, = (
            binding for binding in publication["build_inputs"]["O0"]["bindings"]
            if binding["interface_hash"] == interface["interfaceHash"]
        )
        implementation = selected["impl_hash"]
        operation = {"op": "put_function", "id": name, "signature": signature,
                     "canonical_body": source, "provided_contract": EMPTY, **TARGET}
        error = refuse(f"exact-{name}-forward", operation)
        assert "requires linked caller assembly and ownership evidence" in error["message"], error
        report = error["verification"]["bootstrap_stdio_forward"]
        assert report["status"] == "REQUIRES_LINKED_NATIVE_CALLER", report
        evidence = report["provider"]
        assert evidence["status"] == "CHECKED_PROVIDER_AND_RUST_COMPARISON", evidence
        assert evidence["stdlib"]["version_hash"] == publication["version_hash"], evidence
        assert evidence["call_site"] == "/canonical_body/body/call", evidence
        assert evidence["call"]["callee_impl_hash"] == implementation, evidence
        assert evidence["call"]["required_contract_hash"] == required, evidence
        assert f"llmlang_source_{implementation}" in evidence["comparison_rust"], evidence
        obligation = evidence["obligation_candidate"]
        assert obligation["kind"] == "call_compatibility", obligation
        assert obligation["caller_impl_hash"] == report["candidate"]["impl_hash"], obligation
        assert obligation["callee_impl_hash"] == implementation, obligation
        assert obligation["caller_required_contract_hash"] == required, obligation
        queries[name] = evidence["query_hash"]

        wrong_target = refuse(f"wrong-{name}-target", {**operation, "arch": "aarch64"})
        assert "requires its exact Linux scope" in wrong_target["message"], wrong_target
        if name == "read":
            changed = re.sub(r"\bdst\b", "file", source)
            assert changed != source
            wrong_operand = refuse("wrong-read-operand", {**operation, "canonical_body": changed})
            assert not wrong_operand.get("verification", {}).get("bootstrap_stdio_forward")
    assert len(set(queries.values())) == len(NAMES), queries
    return queries


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("receipt_directory", type=Path, help="regenerate_linux_io.py output")
    args = parser.parse_args()
    root = args.receipt_directory.resolve()
    receipt = json.loads((root / "replay.json").read_text())
    assert receipt["schema"] == "llmlang-linux-io-regeneration/v2" and receipt["target"] == TARGET
    sources = archive_sources()
    with TemporaryDirectory(prefix="bootstrap-current-stdio-preflight-") as work:
        results = {}
        for backend in ("file", "sqlite"):
            with session(args.server.resolve(), Path(work) / backend, backend) as client:
                results[backend] = check_backend(client, root, receipt, sources)
        assert results["file"] == results["sqlite"], results
        print(json.dumps(results, sort_keys=True))


if __name__ == "__main__":
    main()
