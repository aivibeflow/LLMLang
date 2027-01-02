"""Retain stock process deadline dispositions for exact parsed cleanup bodies."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import resource
import runpy
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_text())
PRIORS = "research/language-design/RT-03/PARSED-OWNERSHIP-CLEANUP-01"
TESTS = "draft/build/server/tests"
RECORD = "owned_paths.Owner"
OWNER = f"Structure<{RECORD}>"
SCENARIOS = ((2, 2), (3, 2), (3, 3), (2, None), (3, None))


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def process_rules(expected, expectation, fuel):
    rows = []
    for mode in ((8,) if expected is None else (0, 1, 2, 5, 6, 7)):
        key = f"cleanup-mode-{mode}"
        data = {"id": key, "requirements": [key], "args": ["78"] * mode,
                "stdin": "", "stdout_sink": "capture"}
        if mode == 8:
            finish = [*expectation(1, fuel, 3)["events"], *expectation(2, fuel, 3)["events"],
                      191 if fuel == 2 else 190, *expectation(3, fuel, 3)["events"], 204, 40]
            data.update(exit=0, stdout="".join(f"{item}\n" for item in finish).encode().hex(), stderr="")
        else:
            witness = expectation(mode, expected, 3)
            data.update(exit=witness["returncode"],
                        stdout="".join(f"{item}\n" for item in witness["events"]).encode().hex())
            if mode not in (6, 7):
                data["stderr"] = ""
        rows.append({"kind": "process_case", "predicate": data})
    return rows


def author(client, fuel, expected, builtin, archive, historical, original, expectation):
    from associated_operations_target import PLAIN, borrow, function, publish_as, version
    from c_import_target import binding, declaration
    from mcp_e2e import apply_request, local, read_object

    workspace = client.call("create_package", {"name": "owned_paths", "language_version": "2.5.8.1.1"})
    signature = {
        "event": "(operation: I32) -> I32",
        "dispose": f"safe (self: {borrow(OWNER, 'exclusive')}) -> Unit",
        "inner": f"(owner: {OWNER}, mode: I32) -> {OWNER}",
        "outer": f"(owner: {OWNER}, mode: I32) -> {OWNER}",
        "inner_error": f"(owner: {OWNER}) -> I32", "outer_error": f"(owner: {OWNER}) -> I32",
        "worker": "async () -> I64", "cancel": "() -> Bool", "budget": "() -> Bool",
        "run_case": "(mode: I32) -> Bool", "legacy_entry": "() -> I32",
    }
    changes = [
        version("1"), PLAIN,
        {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
        {"op": "put_contract", "id": "process", "rules": process_rules(expected, expectation, fuel)},
        {"op": "put_structure", "id": "owner", "name": RECORD, "parents": [],
         "fields": [{"name": "tag", "type": "I32"}], "copy_policy": "forbidden", "cleanup": "dispose"},
        {"op": "bind_structure", "name": RECORD, "structure": local("owner"), "expected_structure": None},
        declaration("event_c", "record_cleanup_case", archive), *binding("event_c", target=True),
    ]
    for name, mode in signature.items():
        body = original["main" if name == "legacy_entry" else name]
        changes.extend([function(name, mode, body), *publish_as(
            name, f"{RECORD}.dispose" if name == "dispose" else None,
        )])
    entry = json.loads((HERE / "entry.body.json").read_text())["canonicalBody"]
    changes.extend([function("main", "(args: LaunchArgs) -> ExitStatus", entry, local("process")),
                    *publish_as("main", contract=local("process"))])
    change = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "initial", changes))
    ids = change["identities"]
    source_rows = {}
    for name in signature:
        archival = "main" if name == "legacy_entry" else name
        item = historical["stored_bodies"][archival]
        uri = f"llmlang://workspace/{change['workspace_id']}/object/functions/{ids[name]}"
        row = read_object(client, uri)["row"]
        content = hashlib.sha256(row["canonical_body"].encode()).hexdigest()
        assert content == item["stored_body_sha256"], (name, row, item)
        assert (ids[name] == item["implementation"]) == (name != "legacy_entry"), (name, row, item)
        source_rows[name] = {"implementation": ids[name], "canonical_sha256": content}
    wrapper = read_object(client, f"llmlang://workspace/{change['workspace_id']}/object/functions/{ids['main']}")["row"]
    assert "".join(wrapper["canonical_body"].split()) == "".join(entry.split())
    if fuel == 3:
        revised = original["budget"].replace("fuel = 2i32", "fuel = 3i32")
        change = client.call("apply_change_set", apply_request(change["workspace_id"], change["revision"],
            "fuel-rebind", [
                version("2", "1"), function("budget_v2", signature["budget"], revised, ids["plain"]),
                {"op": "bind", "interface": ids["budget_api"], "implementation": local("budget_v2"),
                 "expected_implementation": ids["budget"]},
            ]))
        actual = change["identities"]["budget_v2"]
        old = historical["revised_budget"]
        body = read_object(client, f"llmlang://workspace/{change['workspace_id']}/object/functions/{actual}")["row"]
        assert actual == old["implementation"] and body["canonical_body"] == old["canonical_body"]
        source_rows["budget_v2"] = {"implementation": actual,
                                    "canonical_sha256": hashlib.sha256(body["canonical_body"].encode()).hexdigest()}
    return change, source_rows, ids["main"], ids["process"]


def run_one(executable, path, fuel, expected, archive, historical, original, expectation):
    from atomic_builtins import publish
    from mcp_e2e import scope, server, stop_suite_daemon

    output = path / "compile.jsonl"
    rustc = Path(shutil.which(os.environ.get("RUSTC", "rustc"))).resolve()
    environment = {"RUSTC": str(HERE / "capture-rustc.py"), "RT03_REAL_RUSTC": str(rustc),
                   "RT03_COMPILE_RECEIPT": str(output), "RT03_DIV_CLEANUP": str(int(expected is None))}
    try:
        with patch.dict(os.environ, environment), server(executable, path) as client:
            builtin = publish(client.call, host_threads=True, movable_scope=True, key="ordinary-owned-paths")
            client.install_archives(archive)
            change, source_rows, main_impl, contract = author(
                client, fuel, expected, builtin, archive, historical, original, expectation,
            )
            request = scope(change)
            ready = client.call("verify_workspace", request)["report"]["report"]
            assert ready["status"] == "PROCESS_CASES_PENDING" and not output.exists()
            tested = {**request, "run_process_cases": True}
            verified = client.call("verify_workspace", tested)
            success = fuel == expected
            assert verified["report"]["ok"] == success, verified
            published = client.call("commit_workspace", tested, succeeds=success)
            if not success:
                assert published["code"] == "VerificationFailed", published
            built = [json.loads(line) for line in output.read_text().splitlines()]
            assert len(built) == 2 and built[0]["rust_source_sha256"] == built[1]["rust_source_sha256"]
            report = verified["report"]["report"]
            return {"selected_impl": main_impl, "contract": contract, "source": source_rows,
                    "formal": report["formal_status"], "status": report["status"],
                    "process_status": report["process_status"], "process_cases": report["process_cases"],
                    "primitive_boundaries": report["primitive_boundaries"], "failures": verified["failures"],
                    "commit": "published" if success else published["code"],
                    "images": dict(zip(("verify", "commit"), built, strict=True))}
    finally:
        stop_suite_daemon(path)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("checkout", type=lambda value: Path(value).resolve())
    parser.add_argument("server", type=lambda value: Path(value).resolve())
    args = parser.parse_args()
    assert sha(args.server) == PLAN["server_sha256"]
    assert not subprocess.check_output(
        ["git", "diff", "--name-only", PLAN["server_source"], PLAN["baseline"], "--",
         "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"], cwd=args.checkout)
    prior = args.checkout / PRIORS
    sources = (*sorted(prior.glob("*.body.json")), prior / "raw-37.json", prior / "check.py",
               args.checkout / f"{TESTS}/mcp_e2e.py", args.checkout / f"{TESTS}/associated_operations_target.py",
               args.checkout / f"{TESTS}/c_import_target.py", args.checkout / "draft/build/server/atomic_builtins.py")
    pins = {}
    for item in sources:
        relative = item.relative_to(args.checkout)
        raw = subprocess.check_output(["git", "show", f"{PLAN['baseline']}:{relative}"], cwd=args.checkout)
        assert raw == item.read_bytes()
        pins[str(relative)] = hashlib.sha256(raw).hexdigest()
    historical = json.loads((prior / "raw-37.json").read_text())
    original = {path.name.split(".")[0]: json.loads(path.read_text())["canonicalBody"]
                for path in prior.glob("*.body.json")}
    expectation = runpy.run_path(str(prior / "check.py"))["expectation"]
    sys.path[:0] = [str(args.checkout / TESTS), str(args.checkout / "draft/build/server")]
    from c_import_target import make_archive
    from mcp_e2e import shutdown_suite_daemons

    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    with TemporaryDirectory(prefix="rt03-process-budget-") as scratch:
        work = Path(scratch)
        archive = make_archive(work, "ordinary_owned_paths_probe", (HERE / "observer.c").read_text(), "-O2")
        archive_id = sha(archive)
        matrix = {}
        try:
            for fuel, expected in SCENARIOS:
                label = f"{fuel}-" + (str(expected) if expected is not None else "timeout")
                with TemporaryDirectory(prefix=f"{label}-", dir=work) as catalog:
                    matrix[label] = run_one(args.server, Path(catalog), fuel, expected, archive, historical,
                                            original, expectation)
        finally:
            shutdown_suite_daemons()
    print(json.dumps({"baseline": PLAN["baseline"], "tools": {"server": sha(args.server),
                      "rustc": subprocess.check_output(["rustc", "--version"], text=True).strip()},
                      "source_pins": pins, "archive": archive_id, "matrix": matrix,
                      "local_files": {name: sha(HERE / name) for name in (
                          "protocol.json", "entry.body.json", "observer.c", "capture-rustc.py", "check.py",
                      )}}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
