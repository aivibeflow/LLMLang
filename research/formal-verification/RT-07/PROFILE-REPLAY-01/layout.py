"""Compare exact-layout component scope with ordinary flat history."""
import json
import os
from pathlib import Path
import shlex
import sys
import tempfile
from unittest.mock import patch

from collect import (CARCARA, HERE, SERVER, cold, observe, server, shutdown_suite_daemons, traced_z3)
from exact_composed_construction_target import envelope
from exact_construction_target import factory
from exact_layout_target import EDITION
from exact_state_contract_target import PACKAGE, ZERO, contract, record, rule
from mcp_e2e import apply_request, local, scope
from state_mutation_target import binary, field


def create(client, value):
    owned = f"() -> Structure<{PACKAGE}.Envelope>"
    plain = {"op": "put_contract", "id": "plain", "rules": []}
    components = ("left", "right")
    accounts = record("account", "Account", [("balance", "I64"), ("port", "U16")], attached=local("account_rules"))
    accounts[1]["fields"] = [{"name": "port", "options": [{"byte_order": "net"}]}]
    body = envelope(value or 0, 0)
    signature = owned
    if value is None:
        body = envelope(3, 5).replace("3i64", "input")
        signature = "(input: I64) -> Structure<exact_state.Envelope>"
    workspace = client.call("create_package", {"name": PACKAGE, "language_version": EDITION})
    request = apply_request(workspace["workspace_id"], 0, "composed-constructor", [
        {"op": "set_version", "version": "1", "expected_version": None}, plain,
        contract("account_rules", "structure", [{"name": "self", "shape": {"fields": [
            {"path": ["balance"], "type": "I64"},
        ]}}], [rule("invariant", "operation_exit", binary("ge", field("balance"), ZERO))]),
        contract("envelope_rules", "structure", [{"name": "self", "shape": {"fields": [
            {"path": [name, "balance"], "type": "I64"} for name in components
        ]}}], [rule("invariant", "operation_exit", binary("le", {**field("balance"), "path": ["left", "balance"]},
                                                          {**field("balance"), "path": ["right", "balance"]}))]),
        *accounts,
        *record("envelope", "Envelope", [(name, {"struct_impl_hash": local("account")}) for name in components],
                [(name, local("account_layout")) for name in components], attached=local("envelope_rules")),
        *factory("make", body, signature),
    ])
    return request, client.call("apply_change_set", request, succeeds=value is not None)


def collect(root):
    wrapper, logs = traced_z3(root)
    log = root / "checker.jsonl"
    proxy = root / "carcara"
    script = HERE.parent / "ALETHE-CONSTRUCTION-PREMISES-01/checker-proxy.py"
    proxy.write_text("#!/bin/sh\nexec " + shlex.join([sys.executable, str(script)]) + ' "$@"\n')
    proxy.chmod(0o700)
    result = {}
    with patch.dict(os.environ, Z3=str(wrapper), LLMLANG_CERTIFICATE_CARCARA=str(proxy),
                    LLMLANG_CERTIFICATE_CVC5=str(root / "absent"), AL_POINTS_CARCARA=str(CARCARA),
                    AL_POINTS_OBSERVATIONS=str(log)):
        for name, value in [("fresh", 0), ("negative", -1), ("above", 1), ("dynamic", None), ("supply", 0)]:
            state = root / name
            if name == "supply":
                for row in result["fresh"]["rows"]:
                    filename = "leaf" if row["component_path"] else "enclosing"
                    proof = HERE.parent / "NESTED-CONSTRUCTION-CERTIFICATES-01" / (filename + ".alethe")
                    candidate = state / "proof-cache/certificates" / row["certificate_query_digest"]
                    candidate.parent.mkdir(parents=True, exist_ok=True)
                    candidate.write_bytes(proof.read_bytes())
            with server(SERVER, state) as client:
                request, work = create(client, value)
                if value is None:
                    result[name] = dict(request=request, refusal=work)
                    continue
                obs = observe(client, work, logs, log)
                reply = client.call("commit_workspace", scope(work), succeeds=value == 0)
                result[name] = dict(obs, request=request, ids=work["identities"], gate=reply.get("code", "published"))
                if name == "supply":
                    result["history"] = cold(root, Path(reply["package_path"]), logs, log)
    return result


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as folder:
        try:
            print(json.dumps(collect(Path(folder)), indent=2))
        finally:
            shutdown_suite_daemons()
