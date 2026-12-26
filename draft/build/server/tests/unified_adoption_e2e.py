"""Check admission across real daemon builds and an interrupted publication."""

import argparse
from contextlib import closing
from copy import deepcopy
import json
import os
from pathlib import Path
import sqlite3
import subprocess
from tempfile import TemporaryDirectory

from mcp_e2e import scope
from unified_cycle_e2e import author, check_publication_links, verify
from unified_duplicates_e2e import session


def persisted(root, store):
    if store == "file":
        return {key: (root / (key + ".pb")).read_bytes() for key in ("state", "pending")
                if (root / (key + ".pb")).exists()}
    with closing(sqlite3.connect((root / "state.sqlite3").as_uri() + "?mode=ro", uri=True)) as db:
        return dict(db.execute("SELECT key,payload FROM server_state"))


def refused(client, tool, request):
    error = client.call(tool, request, succeeds=False)
    assert error["code"] == "UnsupportedProfile" and "AG-3" in error["message"], error


def recovery(args, root, store, provider):
    root.mkdir(mode=0o700)
    request = {"root": str(root), "request": {"sqlite": store == "sqlite",
               "tool": "import_package", "args": {"path": provider["package_path"]}}}
    # Use the existing process-exit hook only for the crash. Both subsequent
    # startups and every evidence check use ordinary daemon binaries.
    child = subprocess.run([args.unit, "--exact",
                            "transaction_tests::unified_replacements_recover_after_process_exit"],
                           env={**os.environ, "LLMLANG_TEST_TRANSACTION_STEP": "publication-switched",
                                "LLMLANG_TEST_TRANSACTION_INPUT": json.dumps(request)},
                           capture_output=True, timeout=60)
    assert child.returncode == 76, child
    before = persisted(root, store)
    assert "pending" in before
    try:
        with session(args.production, root, store):
            raise AssertionError("ineligible daemon activated a switched publication")
    except AssertionError as error:
        assert "AG-3" in str(error), error
    assert persisted(root, store) == before
    with session(args.conformance, root, store) as client:
        restored = client.call("inspect_spg", {"package_name": provider["package_name"]})
        assert restored["version_hash"] == provider["version_hash"]
        assert restored["imports"] == provider["imports"]
    assert set(persisted(root, store)) == {"state"}


def stale_provider(client, provider, name, ws, inputs=None):
    # Keep the root, provider pin and capability index unchanged. A warm
    # graph or proof cache cannot supply bytes missing from the live store.
    dump = Path(provider["package_path"]) / "functions.dump"
    data = dump.read_bytes()
    checks = [
        ("inspect_spg", {**name, "mode": "inline", "table": "functions"}),
        ("inspect_spg", {**name, "include_record_graph": True}),
        ("inspect_spg", {"package_name": provider["package_name"], "table": "functions"}),
    ]
    if inputs is not None:
        checks.extend([
            ("apply_change_set", {**scope(ws), "idempotency_key": "damaged",
                "operations": [{"op": "put_contract", "id": "plain", "rules": []}]}),
            ("verify_workspace", scope(ws)),
            ("commit_workspace", scope(ws)),
            ("build_package", {**name, "target": "linux-x86_64", "expected_build_inputs": inputs}),
        ])
    try:
        dump.write_bytes(data[:-1])
        for tool, request in checks:
            error = client.call(tool, request, succeeds=False)
            assert error["code"] == "ValidationFailed" and "live publication " + provider["package_name"] in error["message"], (tool, error)
        assert client.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})["revision"] == ws["revision"]
    finally:
        dump.write_bytes(data)
    restored = client.call("inspect_spg", {**name, "mode": "inline", "table": "functions"})
    assert restored["imports"] == {provider["package_name"] + ":native_package": provider["version_hash"]}
    assert all(row["named_text"]["text"] for row in restored["tables"]["functions"].values())


def exercise(args, root, store):
    state = root / "author"
    with session(args.conformance, state, store) as client:
        provider, package = author(client)
        name = {"package_name": package["package_name"]}
        ws = client.call("open_workspace", name)
        assert verify(client, ws)["report"]["report"]["status"] == "VERIFIED"
        request = {**name, "target": "linux-x86_64"}
        built = client.call("build_package", request)
        assert built["verification_status"] == "unchecked"
        inputs = built["build_inputs"]
        assert inputs["version_hash"] == package["version_hash"]
        assert inputs["imports"] == package["imports"]
        assert inputs["resolved_dependencies"] == built["resolved_dependencies"]
        assert {b["package_name"] for b in inputs["bindings"]} == {
            provider["package_name"], package["package_name"]}
        stale_provider(client, provider, name, ws, inputs)
        replay = client.call("build_package", {**request, "expected_build_inputs": inputs})
        assert replay["build_inputs"] == inputs
    before = persisted(state, store)
    with session(args.production, state, store) as client:
        assert client.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})["revision"] == ws["revision"]
        stale_provider(client, provider, name, ws)
        refused(client, "create_package", {"name": "new", "unified": True, "language_version": "2.5.8.1.1"})
        refused(client, "open_workspace", name)
        refused(client, "verify_workspace", scope(ws))
        refused(client, "commit_workspace", scope(ws))
        refused(client, "apply_change_set", {**scope(ws), "idempotency_key": "restored",
                "operations": [{"op": "put_contract", "id": "plain", "rules": []}]})
        refused(client, "import_package", {"path": provider["package_path"]})
        refused(client, "build_package", request)
    assert persisted(state, store) == before
    with session(args.conformance, state, store) as client:
        assert verify(client, ws)["report"]["report"]["status"] == "VERIFIED"
    with session(args.conformance, root / "cold", store) as client:
        bad = client.call("import_package", {"path": package["package_path"]}, succeeds=False)
        assert bad["code"] == "MissingDependency", bad
        assert not client.call("inspect_spg", {})["packages"]
        for selected in (provider, package):
            imported = client.call("import_package", {"path": selected["package_path"]})
            assert imported["verification_status"] == "unchecked"
            assert imported["version_hash"] == selected["version_hash"]
        check_publication_links(client, package)
        for field in ("generated_source_sha256", "language_component_registry_digest", "bindings",
                      "version_hash", "imports", "resolved_dependencies"):
            changed = deepcopy(inputs)
            if field == "bindings":
                changed[field][0]["impl_hash"] = "f" * 64
            elif field == "imports":
                changed[field][next(iter(changed[field]))] = "f" * 64
            elif field == "resolved_dependencies":
                changed[field] = []
            else:
                changed[field] = "f" * 64
            result = client.call("build_package", {**request, "expected_build_inputs": changed}, succeeds=False)
            assert result["code"] == "MissingDependency", (field, result)
        # Omission is distinct from an explicitly recorded null policy.
        for field in inputs:
            incomplete = {key: value for key, value in inputs.items() if key != field}
            result = client.call("build_package", {**request, "expected_build_inputs": incomplete}, succeeds=False)
            assert result["code"] == "MissingDependency", (field, result)
        replayed = client.call("build_package", {**request, "expected_build_inputs": inputs})
        assert replayed["build_inputs"] == inputs and replayed["verification_status"] == "unchecked"
        run = subprocess.run([replayed["artifact"]], capture_output=True, timeout=10)
        assert run.returncode == 3, run
    recovery(args, root / "recovery", store, provider)
    print(store, "admission, receipt refusals, execution and switched recovery passed", flush=True)


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Assertions are required")
    parser = argparse.ArgumentParser(description=__doc__)
    for binary in ("production", "conformance", "unit"):
        parser.add_argument(binary, type=Path)
    args = parser.parse_args()
    for store in ("file", "sqlite"):
        with TemporaryDirectory() as root:
            exercise(args, Path(root), store)
