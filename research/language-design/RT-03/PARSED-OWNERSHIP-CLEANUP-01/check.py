"""Check exact ordinary native production routes for a bounded cleanup casework."""
import argparse
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import platform
import resource
from shutil import which
import signal
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
BASELINE = "f25984aa44fd6294f31c4b1700fb23e963d99f24"
SERVER_SOURCE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
SERVER_SHA256 = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
TESTS = "draft/build/server/tests"
SOURCES = (
    "draft/adr/052-ownership-and-memory-model.md",
    "draft/adr/063-structure-cleanup.md",
    "draft/build/server/atomic_builtins.py",
    "draft/build/server/mcp_client.py",
    "draft/src/server/builtin.rs",
    "draft/src/server/native.rs",
    "draft/src/server/native_local_tasks.rs",
    f"{TESTS}/mcp_e2e.py",
    f"{TESTS}/mcp_test_daemon.py",
    f"{TESTS}/associated_operations_target.py",
    f"{TESTS}/c_import_target.py",
)
RECORD = "owned_paths.Owner"
OWNER = f"Structure<{RECORD}>"


def hash_file(path):
    with path.open("rb") as source:
        return file_digest(source, "sha256").hexdigest()


def require(condition, message):
    if not condition:
        raise ValueError(message)


def expectation(case, fuel, steps):
    """Derive the event order from owner location and the admitted exit."""
    def drops(tag):
        return [100 + tag, 200 + tag]

    if case == 7:
        cancel = expectation(1, fuel, steps)["events"]
        budget = expectation(2, fuel, steps)["events"]
        unwind = expectation(6, fuel, steps)
        budget_result = 90 if fuel >= steps else 91
        return {**unwind, "events": cancel + budget[:-1] + [budget_result] + unwind["events"]}
    events = [10, 20]
    if case == 4:
        return {"status": "aborted", "returncode": -signal.SIGABRT, "events": events + [60]}
    if case == 6:
        return {"status": "panic_unwind", "returncode": 101, "events": events + [61] + drops(1) + drops(9),
                "diagnostic": "attempt to add with overflow"}
    if case == 5:
        return {"status": "exited", "returncode": 0, "events": events + [50] + drops(5) + drops(9) + [40]}
    tag = {1: 2, 3: 4}.get(case, 1)
    events += drops(9) + [tag + 1000]
    if case == 3:
        return {"status": "timeout_unknown", "returncode": None, "events": events + [100 + tag]}
    if case == 1:
        events += [70, 71] + drops(tag) + [72]
        return {"status": "exited", "returncode": 0, "events": events}
    if case == 2:
        enough = fuel >= steps
        events += [81] * min(fuel, steps) + [83 if enough else 82]
        return {"status": "exited" if enough else "budget_unknown", "returncode": 0 if enough else 20,
                "events": events + drops(tag) + [40]}
    return {"status": "exited", "returncode": 0, "events": events + drops(tag) + [40]}


def observe(artifact, case, deadline):
    try:
        process = subprocess.run(
            [artifact], capture_output=True, timeout=deadline, check=False,
            env={**os.environ, "LLMLANG_CLEANUP_CASE": str(case)},
        )
        status = {-signal.SIGABRT: "aborted", 20: "budget_unknown", 101: "panic_unwind"}.get(process.returncode, "exited")
        stdout, stderr, returncode = process.stdout, process.stderr, process.returncode
    except subprocess.TimeoutExpired as error:
        status, stdout, stderr, returncode = "timeout_unknown", error.stdout or b"", error.stderr or b"", None
    result = {"status": status, "returncode": returncode, "events": [int(line) for line in stdout.splitlines()]}
    if status == "panic_unwind":
        diagnostic = "attempt to add with overflow"
        require(diagnostic.encode() in stderr, f"unexpected panic diagnostic: {stderr!r}")
        result["diagnostic"] = diagnostic
    else:
        require(not stderr, f"native fixture wrote unexpected stderr: {stderr!r}")
    return result


def probe(client, baseline_snapshot, ids, signature, label, name, body):
    """Stop at the actual enforcing ordinary stage and preserve its diagnostic."""
    from associated_operations_target import function
    from mcp_e2e import apply_request, local, scope

    workspace = client.call("open_workspace", {"snapshot_id": baseline_snapshot})
    request = apply_request(workspace["workspace_id"], workspace["revision"], label, [
        {"op": "set_version", "version": {"nested_owner_return": "3", "reuse_after_move": "4",
                                          "cross_call_unwind": "5", "source_trap": "6"}[label],
         "expected_version": "1"},
        function(label, signature, body, ids["plain"]),
        {"op": "bind", "interface": ids[f"{name}_api"], "implementation": local(label),
         "expected_implementation": ids[name]},
    ])
    args = request
    for stage in ("apply_change_set", "commit_workspace", "build_package"):
        result = client.client.call_tool(stage, args)
        if result.get("isError"):
            error = result.get("structuredContent") or json.loads(result["content"][0]["text"])
            return {"stage": stage, "code": error["code"], "message": error["message"]}
        parsed = result["structuredContent"]
        args = (scope(parsed) if stage == "apply_change_set" else
                {"snapshot_id": parsed["snapshot_id"], "target": "linux-x86_64", "optimize": True}
                if stage == "commit_workspace" else {})
    raise ValueError(f"{label} unexpectedly reached a native artifact")


def run_native(executable, root, bodies, plan):
    from associated_operations_target import borrow, function, publish_as
    from atomic_builtins import EDITION, publish
    from c_import_target import binding, declaration, make_archive
    from mcp_e2e import apply_request, local, read_object, scope, server, shutdown_suite_daemons

    signatures = {
        "event": "(operation: I32) -> I32",
        "dispose": f"safe (self: {borrow(OWNER, 'exclusive')}) -> Unit",
        "inner": f"(owner: {OWNER}, mode: I32) -> {OWNER}",
        "outer": f"(owner: {OWNER}, mode: I32) -> {OWNER}",
        "inner_error": f"(owner: {OWNER}) -> I32",
        "outer_error": f"(owner: {OWNER}) -> I32",
        "worker": "async () -> I64",
        "cancel": "() -> Bool",
        "budget": "() -> Bool",
        "run_case": "(mode: I32) -> Bool",
        "main": "() -> ExitStatus",
    }
    archive = make_archive(root, "ordinary_owned_paths_probe", (HERE / "observer.c").read_text(), "-O2")
    try:
        with server(executable, root / "catalog") as client:
            builtin = publish(client.call, host_threads=True, movable_scope=True, key="ordinary-owned-paths")
            workspace = client.call("create_package", {"name": "owned_paths", "language_version": EDITION})
            operations = [
                {"op": "set_version", "version": "1", "expected_version": None},
                {"op": "put_contract", "id": "plain", "rules": []},
                {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
                {"op": "put_structure", "id": "owner", "name": RECORD, "parents": [],
                 "fields": [{"name": "tag", "type": "I32"}], "copy_policy": "forbidden", "cleanup": "dispose"},
                {"op": "bind_structure", "name": RECORD, "structure": local("owner"), "expected_structure": None},
                declaration("event_c", "record_cleanup_case", archive), *binding("event_c", target=True),
            ]
            for name, signature in signatures.items():
                operations.extend([function(name, signature, bodies[name]),
                                   *publish_as(name, f"{RECORD}.dispose" if name == "dispose" else None)])
            edited = client.call("apply_change_set",
                                 apply_request(workspace["workspace_id"], 0, "casework", operations))
            ids = edited["identities"]
            authored = {}
            for name, template in bodies.items():
                identity = ids[name]
                uri = f"llmlang://workspace/{edited['workspace_id']}/object/functions/{identity}"
                row = read_object(client, uri)["row"]
                normalized = template.replace("record::owned_paths::Owner", f"Record_{ids['owner']}")
                require("".join(row["canonical_body"].split()) == "".join(normalized.split()),
                        f"stored body differs for {name}: {row['canonical_body']}")
                authored[name] = {
                    "implementation": identity,
                    "template_sha256": sha256(template.encode()).hexdigest(),
                    "stored_body_sha256": sha256(row["canonical_body"].encode()).hexdigest(),
                }
            client.install_archives(archive)

            def publish_and_run(change, fuel, cases):
                verdict = client.call("verify_workspace", scope(change))["report"]["report"]
                committed = client.call("commit_workspace", scope(change))
                restored = client.call("import_package", {"path": committed["package_path"]})
                snapshot = committed["snapshot_id"]
                require(restored["snapshot_id"] == snapshot, "snapshot changed on reimport")
                request = {"snapshot_id": snapshot, "target": "linux-x86_64", "optimize": True}
                artifact = Path(client.call("build_package", request)["artifact"])
                observations = {}
                for case in cases:
                    actual = observe(artifact, case, plan["deadline_seconds"])
                    prediction = expectation(case, fuel, plan["requested_steps"])
                    require(actual == prediction, f"case {case}, fuel {fuel}: {actual} != {prediction}")
                    observations[str(case)] = actual
                return {"build": request, "snapshot": snapshot, "reimport": restored["verification_status"],
                        "verify_workspace": verdict["status"], "reimport_snapshot": restored["snapshot_id"],
                        "native_sha256": hash_file(artifact), "native_bytes": artifact.stat().st_size,
                        "observations": observations}

            initial_fuel, revised_fuel = plan["expected_budget"]
            initial = publish_and_run(edited, initial_fuel, range(8))
            new_body = bodies["budget"].replace(f"fuel = {initial_fuel}i32", f"fuel = {revised_fuel}i32")
            reopened = client.call("open_workspace", {"snapshot_id": initial["snapshot"]})
            revised = client.call("apply_change_set", apply_request(
                reopened["workspace_id"], reopened["revision"], "adjust-budget", [
                    {"op": "set_version", "version": "2", "expected_version": "1"},
                    function("budget_v2", signatures["budget"], new_body, ids["plain"]),
                    {"op": "bind", "interface": ids["budget_api"], "implementation": local("budget_v2"),
                     "expected_implementation": ids["budget"]},
                ],
            ))
            revision_id = revised["identities"]["budget_v2"]
            uri = f"llmlang://workspace/{revised['workspace_id']}/object/functions/{revision_id}"
            row = read_object(client, uri)["row"]
            require("".join(row["canonical_body"].split()) == "".join(new_body.split()),
                    "revised budget body differs")
            final = publish_and_run(revised, revised_fuel, [0, 1, 2, 5, 6, 7])
            require(final["snapshot"] != initial["snapshot"] and revision_id != ids["budget"],
                    "source change did not change the binding and snapshot identities")
            wrong_move = bodies["run_case"].replace(
                "    owned_paths::event(returned.tag + 1000i32);",
                "    owned_paths::event(owner.tag + returned.tag + 1000i32);",
            )
            unwind = bodies["inner"].replace("owned_paths::event(6i32);", 'panic!("research unwind");')
            option_owner = probe(client, initial["snapshot"], ids,
                                 f"(owner: {OWNER}, mode: I32) -> Option<{OWNER}>",
                                 "nested_owner_return", "inner", "{ Some(owner) }")
            require("complete type descriptor" in option_owner["message"],
                    f"unexpected nested owner descriptor refusal: {option_owner}")
            source_trap = probe(client, initial["snapshot"], ids, signatures["inner"], "source_trap", "inner",
                                bodies["inner"].replace("owned_paths::event(6i32);", "builtin::trap();"))
            require("builtin::trap" in source_trap["message"], f"unexpected trap refusal: {source_trap}")
            verify_move = probe(client, initial["snapshot"], ids, signatures["run_case"],
                                "reuse_after_move", "run_case", wrong_move)
            verify_unwind = probe(client, initial["snapshot"], ids, signatures["inner"],
                                  "cross_call_unwind", "inner", unwind)
            moved = "error[E0382]: use of moved value: `owner`"
            require(verify_move["stage"] == "build_package" and moved in verify_move["message"],
                    f"unexpected ownership refusal: {verify_move}")
            verify_move = {**verify_move, "message": moved}
            require("panic" in verify_unwind["message"].lower() or "macro" in verify_unwind["message"].lower(),
                    f"unexpected unwind refusal: {verify_unwind}")
            return {
                "initial": initial, "revised": final, "stored_bodies": authored,
                "revised_budget": {"implementation": revision_id, "canonical_body": row["canonical_body"]},
                "probes": {"reuse_after_move": verify_move, "cross_call_unwind_macro": verify_unwind,
                           "nested_owner_return": option_owner, "source_trap": source_trap},
                "observer_archive_sha256": hash_file(archive),
                "sampled_scratch_bytes": sum(path.stat().st_size for path in root.rglob("*") if path.is_file()),
            }
    finally:
        shutdown_suite_daemons()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server"):
        parser.add_argument(name, type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    root = args.checkout
    require(not subprocess.check_output(["git", "-C", root, "diff", "--name-only", BASELINE, "--", *SOURCES]),
            "maintained inputs differ from the preregistered baseline")
    build_inputs = ("draft/src/server", "draft/src/library",
                    "draft/build/server/Cargo.toml", "draft/build/server/Cargo.lock")
    require(hash_file(args.server) == SERVER_SHA256 and not subprocess.check_output(
        ["git", "-C", root, "diff", "--name-only", SERVER_SOURCE, BASELINE, "--", *build_inputs]),
        "prepared server or checked build inputs differ")
    require(sys.platform == "linux" and platform.machine() == "x86_64", "unsupported target")
    tools = {name: hash_file(path) for name, path in {
        "server": args.server, "boogie": Path(os.environ["BOOGIE"]), "z3": Path(os.environ["Z3"]),
        "cc": Path(which("cc")), "ar": Path(which("ar")), "rustc": Path(which("rustc")),
        "dotnet": Path(os.environ["DOTNET_ROOT"]) / "dotnet",
    }.items()}
    bodies = {path.name.split(".")[0]: json.loads(path.read_bytes())["canonicalBody"]
              for path in HERE.glob("*.body.json")}
    plan = json.loads((HERE / "preregister.json").read_bytes())
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    sys.path.insert(0, str(root / TESTS))
    with TemporaryDirectory(prefix="llmlang-ordinary-owned-paths-") as directory:
        work = Path(directory)
        scratch = work / "scratch"
        scratch.mkdir()
        with patch.dict(os.environ, {"TMPDIR": str(scratch)}):
            result = run_native(args.server, work, bodies, plan)
    print(json.dumps({
        "baseline": BASELINE, "prepared_server_source": SERVER_SOURCE,
        "python": platform.python_version(), "host": platform.uname()._asdict(),
        "python_hash_seed": os.environ.get("PYTHONHASHSEED"),
        "maintained_sources_sha256": {name: hash_file(root / name) for name in SOURCES},
        "observer_source_sha256": hash_file(HERE / "observer.c"), "tool_sha256": tools, **result,
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
