"""Check the maintained terminal-acquisition profile without executing a descriptor operation."""
import argparse
import hashlib
import json
from pathlib import Path
import platform
import sys
import tempfile

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
BODIES = json.loads((HERE / "ordinary-bodies.json").read_text())
TARGET = {"arch": "x86_64", "os": "linux"}


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def pending(client, root, variant):
    from mcp_e2e import apply_request, local, read_object

    packages = root / "draft/packages"
    for name in ("builtin", "syscalls", "darwin_io", "stdlib"):
        published = client.call("import_package", {"path": str(packages / name)})
    workspace = client.call("open_workspace", {"snapshot_id": published["snapshot_id"]})
    operations = [
        {"op": "set_version", "version": published["version"] + "-pob006-" + variant.replace("_", "-"),
         "expected_version": published["version"]},
        {"op": "put_contract", "id": "goal", "rules": [{"kind": "ensures", "predicate": "result >= 0"}]},
        {"op": "put_function", "id": "exit", "signature": "safe () -> I32",
         "canonical_body": BODIES[variant]["canonicalBody"], "provided_contract": local("goal"), **TARGET},
        {"op": "put_contract", "id": "public", "rules": []},
        {"op": "put_interface", "id": "api", "name": "stdlib.pob_006_cleanup_edge",
         "public_contract": local("public")},
        {"op": "bind", "interface": local("api"), "implementation": local("exit"),
         "expected_implementation": None, **TARGET},
    ]
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], workspace["revision"],
                                                         "pob006-probe", operations))
    implementation = edited["identities"]["exit"]
    uri = f"llmlang://workspace/{edited['workspace_id']}/object/functions/{implementation}"
    stored = read_object(client, uri)["row"]["canonical_body"]
    assert "".join(stored.split()) == "".join(BODIES[variant]["canonicalBody"].split())
    return edited, stored


def observe(client, root, variant):
    from mcp_e2e import published_verification_runs, scope

    edited, stored = pending(client, root, variant)
    request = scope(edited)
    verified = client.call("verify_workspace", request)
    report = verified["report"]["report"]
    ids = edited["identities"]
    checks = [row for row in report.get("native_cleanup_checks", []) if row["implementation_hash"] == ids["exit"]]
    unsupported = [row for row in report.get("unsupported", []) if row["implementation_hash"] == ids["exit"]]
    accepted = variant == "terminal"
    assert verified["report"]["ok"] == accepted, (variant, report.get("status"), unsupported, verified["failures"])
    result = client.call("commit_workspace", request, succeeds=accepted)
    if accepted:
        assert len(checks) == 2 and not unsupported
        roles = {row["kind"]: row for row in checks}
        body = roles["body_conformance"]
        assert body["returns"] == [37, 36]
        assert roles["public_refinement"]["provider_cleanup_proof_hash"] == body["provider_cleanup_proof_hash"]
        cleanup = body["cleanup"]
        assert cleanup["caller"] == ids["exit"] and cleanup["owner_binding"] == "file"
        assert cleanup["acquisition"]["binding"]["interface"]["name"] == "syscalls.fcntl"
        assert cleanup["disposal"]["binding"]["interface"]["name"] == "stdlib.File.dispose"
        assert cleanup["release"]["binding"]["interface"]["name"] == "syscalls.close"
        primitive = [row for row in report["syscall_boundaries"]
                     if row.get("syscall_contract_hash") == cleanup["release_syscall_contract"]]
        assert all(row["status"] == "ASSUMED" for row in primitive) and primitive
        runs = published_verification_runs(Path(result["package_path"]))
        records = {(row["kind"], row["obligationHash"], run["status"]) for run, row in runs
                   if row.get("callerImplHash") == ids["exit"] and row["kind"] in ("body_conformance", "public_refinement")}
        assert {kind for kind, _, status in records if status == "VERIFIED"} == {"body_conformance", "public_refinement"}
        admission = {"published": True, "obligations": sorted(records), "release_boundary": primitive}
    else:
        assert not checks and result["code"] == "VerificationFailed", (variant, checks, result)
        admission = {"published": False, "code": result["code"]}
    return {"identities": ids, "stored_canonical_body": stored, "status": report["status"],
            "admission": admission, "proof_checks": checks, "unsupported": unsupported,
            "failure_kinds": sorted({row["kind"] for row in verified["failures"]})}


def main():
    parser = argparse.ArgumentParser()
    for name in ("root", "server", "output"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    for key in ("root", "server"):
        setattr(args, key, getattr(args, key).resolve())
    for directory in ("draft/build/server", "draft/build/server/tests"):
        sys.path.insert(0, str(args.root / directory))
    from mcp_e2e import server, stop_suite_daemon

    assert digest(args.server) == PROTOCOL["server_sha256"]
    for relative, expected in PROTOCOL["pinned_files"].items():
        assert digest(args.root / relative) == expected, relative
    results = {}
    with tempfile.TemporaryDirectory(prefix="pob006-terminal-gate-") as temp:
        for variant in ("terminal", "wrong_return", "two_acquisitions"):
            state = Path(temp) / variant
            try:
                with server(args.server, state) as client:
                    results[variant] = observe(client, args.root, variant)
            finally:
                stop_suite_daemon(state)
    raw = {"baseline": PROTOCOL["baseline"], "server_sha256": digest(args.server),
           "body_sha256": digest(HERE / "ordinary-bodies.json"), "python": platform.python_version(),
           "variants": results}
    args.output.write_text(json.dumps(raw, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
