"""Exercise only the two documented catalog edits against an ordinary local Toolchain."""
import argparse
import json
from hashlib import file_digest
from pathlib import Path
import sys
import subprocess
from tempfile import TemporaryDirectory
from time import perf_counter_ns

from run import P


def control(client, label, fixture, operation, revision):
    from mcp_e2e import apply_request, local, scope
    ws = client.call("create_package", {"name": label, "language_version": P["language_version"]})
    def implementation(name, value):
        return {"op": "put_function", "id": name, "signature": "() -> I64",
                "canonical_body": f"{{ return {value}; }}", "provided_contract": local("contract")}
    baseline = [
        {"op": "set_version", "version": "1.0.0", "expected_version": None},
        {"op": "put_contract", "id": "contract", "rules": [{"kind": "ensures", "predicate": "result >= 0"}]},
        implementation("original", fixture["initial"]),
        implementation("retained", fixture["goal"]),
        {"op": "put_interface", "id": "export", "name": "answer", "public_contract": local("contract")},
        {"op": "bind", "interface": local("export"), "implementation": local("original"),
         "expected_implementation": None},
    ]
    prepared = client.call("apply_change_set", apply_request(ws["workspace_id"], ws["revision"], label + "-seed", baseline))
    operations = []
    if operation == "replace_body":
        target = local("updated")
        operations.append(implementation("updated", fixture["goal"]) | {"provided_contract": prepared["identities"]["contract"]})
    elif operation == "pin_provider":
        target = prepared["identities"]["retained"]
    else:
        raise ValueError("outside this authorized fixture")
    operations.append({"op": "bind", "interface": prepared["identities"]["export"],
                       "implementation": target, "expected_implementation": prepared["identities"]["original"]})
    stale = revision != fixture["current"]
    selected_revision = ws["revision"] if stale else prepared["revision"]
    reply = client.call("apply_change_set", apply_request(ws["workspace_id"], selected_revision, label + "-attempt",
                                                            operations), succeeds=not stale)
    if stale:
        assert reply["code"] == "StaleRevision"
        observed = client.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})
        assert observed["revision"] == prepared["revision"]
        return {"apply": reply["code"], "revision_preserved": True}
    published = client.call("commit_workspace", scope(reply))
    assert published["snapshot_id"]
    return {"apply": "accepted", "revision_advanced": reply["revision"] != prepared["revision"],
            "publication": "published"}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", type=Path, required=True)
    parser.add_argument("--server", type=Path, required=True)
    parser.add_argument("--model-receipt", type=Path, required=True)
    parser.add_argument("--timing", type=Path)
    args = parser.parse_args()
    for name in (*P["inputs"], "draft/build/server/mcp_client.py", "draft/build/server/run_timing.py"):
        git = ["git", "-C", str(args.source)]
        pinned = f"{P['baseline']}:{name}"
        archived = subprocess.check_output([*git, "show", pinned])
        assert archived == (args.source / name).read_bytes()
        if name in P["inputs"]:
            assert subprocess.check_output([*git, "rev-parse", pinned], text=True).strip() == P["inputs"][name]
    with args.server.open("rb") as artifact:
        assert file_digest(artifact, "sha256").hexdigest() == P["server_sha256"]
    sys.path.insert(0, str(args.source / "draft/build/server/tests"))
    from mcp_e2e import server, shutdown_suite_daemons
    result = {}
    joined = {}
    session_times = {}
    model = json.loads(args.model_receipt.read_bytes())
    assert model["model_sha256"] == P["assets"]["stories15M.bin"] and len(model["observations"]) == 9
    with TemporaryDirectory(prefix="lmql-roster-toolchain-") as scratch:
        try:
            with server(args.server, Path(scratch)) as client:
                for scope, fixture in P["fixtures"].items():
                    for operation in fixture["valid"]:
                        for rev in ("r1", "r0"):
                            key = f"{scope}-{operation.replace('_', '-')}-{rev}"
                            result[key] = control(client, "rtlmql-" + key, fixture, operation, rev)
                for attempt in model["observations"]:
                    context = attempt["context"]
                    fixture = P["fixtures"][context]
                    number = f"{context}-{attempt['arm']}"
                    operation = attempt["operation"]
                    if operation not in fixture["valid"]:
                        joined[number] = {"catalog": "unavailable-operation", "toolchain_submitted": False}
                    else:
                        start = perf_counter_ns()
                        published = control(client, "rtlmql-live-" + number, fixture, operation, attempt["revision"])
                        session_times[number] = perf_counter_ns() - start
                        joined[number] = {"catalog": "listed-operation", "toolchain_submitted": True, **published}
        finally:
            shutdown_suite_daemons()
    if args.timing:
        args.timing.write_text(json.dumps(session_times, indent=2, sort_keys=True) + "\n")
    return {"fixed_positive_and_stale": result, "actual_local_model": joined}


if __name__ == "__main__":
    print(json.dumps(main(), indent=2, sort_keys=True))
