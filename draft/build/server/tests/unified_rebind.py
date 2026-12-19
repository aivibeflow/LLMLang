"""Exercise modular caller proof reuse through the HTTP MCP conformance daemon."""

import argparse
import os
from pathlib import Path
import shlex
import shutil
from tempfile import TemporaryDirectory
from unittest.mock import patch

from mcp_e2e import local
from unified_cycle_e2e import apply, publish, verify
from unified_duplicates_e2e import create, session


def check_contract_rebind(client):
    provider, consumer = "rebind_provider", "rebind_consumer"
    requirement = {"op": "put_contract", "id": "positive",
                   "rules": [{"kind": "ensures", "predicate": "result >= 1"}]}
    function = {"op": "put_function", "id": "value", "signature": "() -> I32"}
    interface = {"op": "put_interface", "id": "api", "name": f"{provider}.value",
                 "signature": "() -> I32", "public_contract": local("positive")}
    bind = {"op": "bind", "interface": local("api"), "implementation": local("value"),
            "expected_implementation": None}
    staged = apply(client, create(client, provider), "provide", requirement, interface,
                   {**function, "provided_contract": local("positive"),
                    "canonical_body": "{ return 7i32; }"}, bind)
    original = publish(client, staged)
    slot = {"op": "put_import", "type": "native_package", "library": provider}
    retained = apply(client, create(client, consumer), "require", requirement, interface,
                     {**slot, "version": original["version_hash"]})
    positive = retained["identities"]["positive"]
    caller = apply(client, retained, "call",
                   {**function, "provided_contract": positive,
                    "canonical_body": f"{{ return {provider}::value(); }}"},
                   {**interface, "name": f"{consumer}.value", "public_contract": positive}, bind)
    before = verify(client, caller)
    published = publish(client, caller)
    selection = {"package_name": consumer}
    discovery = "find_functions_by_parameter_types"
    first_page = {"scope": selection, "parameters": [], "limit": 1}
    cursor = client.call(discovery, first_page)["next_cursor"]

    pins = staged["identities"]
    active = client.call("open_workspace", {"package_name": provider})
    rebound = apply(client, active, "rebind",
                    {**function, "provided_contract": pins["positive"],
                     "canonical_body": "{ return 8i32; }"},
                    {**bind, "interface": pins["api"], "expected_implementation": pins["value"]})
    replacement = publish(client, rebound)
    assert replacement["version_hash"] != original["version_hash"]

    active = client.call("open_workspace", {"package_name": consumer})
    updated = apply(client, active, "repin", {**slot, "version": replacement["version_hash"]})
    after = verify(client, updated)
    old = before["dependency_upgrade"]["checks"][0]
    new = after["dependency_upgrade"]["checks"][0]
    assert old["candidate_contract_hash"] == new["candidate_contract_hash"] == positive
    assert old["caller_impl_hash"] == new["caller_impl_hash"]
    assert old["impl_hash"] != new["impl_hash"]
    assert old["verification_context_hash"] != new["verification_context_hash"]
    assert old["implementation_proof"]["query_hash"] != new["implementation_proof"]["query_hash"]
    proof, = after["report"]["report"]["checks"]
    assert proof["modular_query_hash"] == before["report"]["report"]["checks"][0]["modular_query_hash"]
    assert proof["body_procedure"] in proof["reused_procedures"]
    committed = publish(client, updated)
    assert committed["version_hash"] == published["version_hash"]
    assert committed["imports"] == {f"{provider}:native_package": replacement["version_hash"]}

    stale = client.call("build_package", {
        **selection, "target": "linux-x86_64",
        "expected_version_hash": published["version_hash"], "expected_imports": published["imports"],
    }, succeeds=False)
    assert stale["code"] == "MissingDependency", stale
    stale = client.call(discovery, {**first_page, "cursor": cursor}, succeeds=False)
    assert stale["code"] == "InvalidArguments", stale
    assert client.call(discovery, first_page)["next_cursor"] != cursor
    return selection


def check_changed_solver(binary):
    """Keep the solver version but change the executable selected by the daemon."""
    solver = shutil.which(os.environ.get("Z3", "z3"))
    assert solver, "Z3 is required"
    with TemporaryDirectory() as work:
        wrapper = Path(work) / "selected-z3"
        script = f'#!/bin/sh\nexec {shlex.quote(solver)} "$@"\n'
        wrapper.write_text(script)
        wrapper.chmod(0o700)
        with patch.dict(os.environ, {"Z3": str(wrapper)}), session(binary, Path(work) / "state", "memory") as client:
            selection = check_contract_rebind(client)
            workspace = client.call("open_workspace", selection)
            before = verify(client, workspace)
            wrapper.write_text(script + "# changed solver image\n")
            after = verify(client, workspace)
            old, = before["report"]["report"]["checks"]
            new, = after["report"]["report"]["checks"]
            assert old["body_procedure"] in old["reused_procedures"]
            assert old["modular_query_hash"] == new["modular_query_hash"]
            assert not new.get("reused_procedures"), new
            old = before["dependency_upgrade"]["checks"][0]["implementation_proof"]
            new = after["dependency_upgrade"]["checks"][0]["implementation_proof"]
            assert old["query_hash"] == new["query_hash"]
            assert old["tools"]["Z3"]["version"] == new["tools"]["Z3"]["version"]
            assert old["tools"]["Z3"]["executable_sha256"] != new["tools"]["Z3"]["executable_sha256"]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    check_changed_solver(parser.parse_args().binary)
    print("Unified caller reuse, exact input replay and solver replacement passed over MCP.")
