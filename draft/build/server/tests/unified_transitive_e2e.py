"""Exercise replacement and exact replay of a three-package graph over HTTP MCP."""
import argparse
from pathlib import Path
import shutil
from tempfile import TemporaryDirectory

from mcp_e2e import local, scope
from unified_cycle_e2e import apply, publish, verify
from unified_duplicates_e2e import create, session


def pin(name, version):
    return {"op": "put_import", "library": name, "type": "native_package", "version": version}


def interface(name, identifier):
    return {"op": "put_interface", "id": identifier, "name": f"{name}.value",
            "signature": "() -> I32", "public_contract": local("plain")}


def author(client, name, previous=None, other=None):
    requirements = []
    body = "7i32"
    if previous is not None:
        provider = previous["package_name"]
        requirements.extend([pin(provider, previous["version_hash"]), interface(provider, "required")])
        body = f"{provider}::value()"
    if other is not None:
        requirements.append(pin(other["package_name"], other["version_hash"]))
    staged = apply(
        client, create(client, name), f"declare-{name}",
        {"op": "put_contract", "id": "plain", "rules": []}, *requirements,
        interface(name, "export"),
        {"op": "put_function", "id": "value", "signature": "() -> I32",
         "canonical_body": f"{{ return {body}; }}", "provided_contract": local("plain")},
        {"op": "bind", "interface": local("export"), "implementation": local("value"),
         "expected_implementation": None},
    )
    return publish(client, staged), staged["identities"]


def change_leaf(client, ids):
    workspace = client.call("open_workspace", {"package_name": "leaf"})
    staged = apply(
        client, workspace, "replace-leaf",
        {"op": "put_function", "id": "next", "signature": "() -> I32",
         "canonical_body": "{ return 8i32; }", "provided_contract": ids["plain"]},
        {"op": "bind", "interface": ids["export"], "implementation": local("next"),
         "expected_implementation": ids["value"]},
    )
    return publish(client, staged)


def restore(client, archive):
    for name in ("leaf", "middle", "caller"):
        assert client.call("import_package", {"path": str(archive / name)})["package_name"] == name


def exercise(binary, store):
    with TemporaryDirectory() as base:
        root = Path(base)
        request = {"package_name": "caller", "target": "linux-x86_64"}
        with session(binary, root / "source", store) as client:
            leaf, ids = author(client, "leaf")
            middle, _ = author(client, "middle", leaf)
            caller, _ = author(client, "caller", middle)
            for package in (leaf, middle, caller):
                shutil.copytree(package["package_path"], root / package["package_name"])
            before = client.call("build_package", request)["build_inputs"]
            assert {edge["library"] for edge in before["resolved_dependencies"]} == {"middle", "leaf"}
            replay = {**request, "expected_build_inputs": before}
            staged = client.call("open_workspace", {"package_name": "caller"})
            verify(client, staged)
            replacement = change_leaf(client, ids)
            assert replacement["version_hash"] != leaf["version_hash"]
            opened = client.call("open_workspace", {"package_name": "middle"})
            changed = apply(client, opened, "repin", pin("leaf", replacement["version_hash"]))
            current = publish(client, changed)
            assert current["version_hash"] == middle["version_hash"]
            assert current["imports"] != middle["imports"]
            assert client.call("commit_workspace", scope(staged), succeeds=False)["code"] == "Conflict"
            assert client.call("build_package", replay, succeeds=False)["code"] == "MissingDependency"
            after = client.call("build_package", request)["build_inputs"]
            assert before["version_hash"] == after["version_hash"]
            assert before["imports"] == after["imports"]
            assert before["resolved_dependencies"] != after["resolved_dependencies"]

        with session(binary, root / "restored", store) as client:
            restore(client, root)
            assert client.call("build_package", replay)["build_inputs"] == before
            # A second path requiring the old leaf must block the same-version
            # update of middle before the live directory switches.
            author(client, "diamond", middle, leaf)
            change_leaf(client, ids)
            opened = client.call("open_workspace", {"package_name": "middle"})
            changed = apply(client, opened, "conflict", pin("leaf", replacement["version_hash"]))
            for tool, args in [
                ("verify_workspace", scope(changed)),
                ("commit_workspace", scope(changed)),
                ("import_package", {"path": current["package_path"], "expected_current": {
                    "version_hash": middle["version_hash"], "imports": middle["imports"],
                }}),
            ]:
                error = client.call(tool, args, succeeds=False)
                assert error["code"] == "MissingDependency", error
                for text in ("diamond -> leaf", "diamond -> middle -> leaf",
                             leaf["version_hash"], replacement["version_hash"]):
                    assert text in error["message"], error
        with session(binary, root / "restored", store) as client:
            catalog = client.call("inspect_spg", {})["packages"]
            active, = (row for row in catalog if row["name"] == "middle")
            assert active["version_hash"] == middle["version_hash"]
            assert active["imports"] == middle["imports"]
            unavailable = client.call("inspect_spg", {"package_name": "middle"}, succeeds=False)
            assert unavailable["code"] == "MissingDependency"
            assert leaf["version_hash"] in unavailable["message"]

        # Receipts cannot satisfy missing dependencies or reconstruct a root.
        for index, missing in enumerate(("leaf", "middle", "caller")):
            with session(binary, root / f"without-{missing}", store) as client:
                names = ("leaf", "middle", "caller")
                for name in names[:index]:
                    client.call("import_package", {"path": str(root / name)})
                if missing != "caller":
                    error = client.call("import_package", {"path": str(root / names[index + 1])}, succeeds=False)
                    assert error["code"] == "MissingDependency", error
                client.call("build_package", replay, succeeds=False)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--state-store", choices=("file", "sqlite"), default="file")
    args = parser.parse_args()
    exercise(args.binary.resolve(), args.state_store)
    print("Unified transitive replay, missing inputs and conflicting replacements passed.")
