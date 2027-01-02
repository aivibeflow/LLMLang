"""Run the exact maintained movable errno leaf through bounded verifier discovery profiles."""

import argparse
import ast
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PIN = "5ea41b84eb935eda46ec55804948314c5e7487cc"
SERVER_SRC = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
SERVER_SHA = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
TARGET = "linux-x86_64"
SUITE = "draft/build/server/tests"
WORKFLOW = ".github/workflows/llmlang-server.yml"
NATIVE = ("bash", "sh", "git", "cc", "gcc", "as", "ld", "ar", "ranlib", "nm", "objcopy", "strip", "readelf")
EXCLUDED = ("dotnet", "boogie", "java", "javac", "why3")


def digest(path):
    """Stream artifact or tool bytes into a stable identity."""
    with path.open("rb") as source:
        return file_digest(source, "sha256").hexdigest()


def pinned(checkout, relative):
    """Require exact retained input bytes at the preregistered revision."""
    raw = subprocess.check_output(["git", "-C", checkout, "show", f"{PIN}:{relative}"])
    assert (checkout / relative).read_bytes() == raw
    return raw


def inspect_scope(checkout):
    """Bind retained job selection, source entry and independent observer predicates."""
    names = ("mcp_e2e.py", "mcp_test_daemon.py", "shared_errno_target.py",
             "libc_fixtures.py", "c_import_target.py", "fixtures/stackless_handoff.c",
             "fixtures/movable_errno_destination.c")
    inputs = {name: pinned(checkout, f"{SUITE}/{name}") for name in names}
    workflow = pinned(checkout, WORKFLOW)
    assert b"io" in workflow
    functions = {node.name: node for node in ast.parse(inputs["mcp_e2e.py"]).body if isinstance(node, ast.FunctionDef)}
    assert any(isinstance(node, ast.Name) and node.id == "check_shared_errno" for node in ast.walk(functions["exercise_io"]))
    target = {node.name: node for node in ast.parse(inputs["shared_errno_target.py"]).body if isinstance(node, ast.FunctionDef)}
    subject = target["author_checked_movable_errno"]
    exports = {node.args[0].value: node.args[2].value for node in ast.walk(subject)
               if isinstance(node, ast.Call) and isinstance(node.func, ast.Name) and node.func.id == "export"
               and isinstance(node.args[0], ast.Constant) and node.args[0].value in {"main", "entry"}}
    assert set(exports) == {"main", "entry"}
    for marker in ("errno_get() != 0i32", "errno_set(61i32)", "task_fiber_switch_worker()", "errno_get() != 61i32",
                   "errno_set(93i32)", "task_fiber_yield()", "errno_get() == 93i32", "19i64"):
        assert marker in exports["entry"]
    assert all(marker in exports["main"] for marker in ("errno_set(87i32)", "Some(19i64)", "errno_get() == 87i32"))
    c = inputs["fixtures/movable_errno_destination.c"].decode()
    assert "slot != destination_tls" in c and "*slot = 101;" in c
    assert "*slot != 101" in c and "memory_order_relaxed) != 1" in c
    assert not subprocess.check_output(["git", "-C", checkout, "diff", "--name-only", SERVER_SRC, PIN,
                                       "--", "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"])
    package_tree = subprocess.check_output(["git", "-C", checkout, "rev-parse", f"{PIN}:draft/packages"], text=True).strip()
    assert not subprocess.check_output(["git", "-C", checkout, "diff", "--name-only", PIN, "--", "draft/packages"])
    return ({name: sha256(data).hexdigest() for name, data in (inputs | {WORKFLOW: workflow, "draft/build/server/run_timing.py": pinned(checkout, "draft/build/server/run_timing.py")}).items()}, package_tree, exports)


def run_leaf(mode, checkout, executable, temporary, environment, bodies):
    """Use only the exact maintained subject and original destination observer."""
    from c_import_target import make_archive
    from libc_fixtures import load_libc
    from mcp_e2e import TestSession, server, shutdown_suite_daemons
    from shared_errno_target import author_checked_movable_errno, check_checked_movable_errno

    destination = checkout / SUITE / "fixtures/movable_errno_destination.c"
    fixture = checkout / SUITE / "fixtures/stackless_handoff.c"
    observations = {"authoring_refusals": {}, "verification": [], "builds": {}, "runs": {}}
    unit_ids = {}
    programs = {}
    original_call = TestSession.call
    original_run = subprocess.run

    def observe_call(client, method, args, **options):
        reply = original_call(client, method, args, **options)
        if method == "apply_change_set":
            label = args["idempotency_key"]
            if label == "movable-errno":
                declarations = {op["id"]: op for op in args["operations"] if op["op"] == "put_function"}
                stored = original_call(client, "inspect_spg", {"workspace_id": args["workspace_id"]})["tables"]
                for name, body in bodies.items():
                    assert declarations[name]["canonical_body"] == body
                    unit_ids[name] = reply["identities"][name]
                    assert stored["functions"][unit_ids[name]]["canonicalBody"] == body
                observations["positive_subjects"] = unit_ids.copy()
                recorded = observe_call(client, "verify_workspace", {"workspace_id": args["workspace_id"], "expected_revision": reply["revision"]})
                observations["leaf_preview"] = recorded["report"]["report"]["status"]
            if label in {"errno-pointer", "ordinary-c"}:
                assert "movable fiber requires an explicitly movable direct provider" in reply["message"]
                observations["authoring_refusals"][label] = {"code": reply["code"], "message": reply["message"]}
        if method == "verify_workspace":
            report = reply["report"]["report"]
            observations["verification"].append({"status": report["status"], "diagnostic": report.get("diagnostic", ""),
                "primitive_statuses": sorted({row["status"] for row in report.get("primitive_boundaries", [])}),
                "syscall_statuses": sorted({row["status"] for row in report.get("syscall_boundaries", [])})})
        if method == "build_package" and args["snapshot_id"] == observations.get("leaf_snapshot"):
            artifact = Path(reply["artifact"]).resolve()
            level = "O3" if args["optimize"] else "O0"
            provider = reply["runtime_provider"]
            dynamic = subprocess.check_output(["readelf", "-d", artifact], text=True)
            assert f"Shared library: [{provider['soname']}]" in dynamic
            nit = Path(provider["artifact"]).resolve()
            observations["builds"][level] = {"elf_sha256": digest(artifact), "elf_bytes": artifact.stat().st_size,
                "provider_sha256": digest(nit), "provider_soname": provider["soname"],
                "verification_status": reply["verification_status"]}
            programs[str(artifact)] = level
        return reply

    def observe_run(args, **kwargs):
        process = original_run(args, **kwargs)
        if isinstance(args, (list, tuple)) and args and str(args[0]) in programs:
            preload = Path(kwargs["env"]["LD_PRELOAD"]).resolve()
            assert preload.parent == temporary and preload.name.startswith("libdestination-errno-")
            observations["runs"][programs[str(args[0])]] = {
                "exit": process.returncode, "observer_sha256": digest(preload), "maintained_observer": digest(destination)}
        return process

    with patch.dict(os.environ, environment, clear=True), patch.object(TestSession, "call", observe_call), patch.object(subprocess, "run", observe_run):
        assert all(shutil.which(name) is None for name in EXCLUDED)
        try:
            workers = make_archive(temporary, "shared_errno_worker", fixture.read_text(), "-O2")
            with server(executable, temporary / "catalog") as client:
                packages = load_libc(client.call, key="shared-errno", pinned_fiber=True,
                                     stackless_handoff=True, blocking_offload=True)
                leaf = author_checked_movable_errno(client, packages["builtin"], packages["libc"], workers)
                observations["leaf_snapshot"] = leaf["snapshot_id"]
            with server(executable, temporary / "review") as client:
                for package in (*packages.values(), leaf):
                    loaded = client.call("import_package", {"path": package["package_path"]})
                    assert loaded["snapshot_id"] == package["snapshot_id"]
                observations["reimport_verification_status"] = loaded["verification_status"]
                for optimize in (False, True):
                    target = {"target": TARGET, "optimize": optimize}
                    libc = client.call("build_package", {
                        **target, "snapshot_id": packages["libc"]["snapshot_id"], "artifact_kind": "c_shared",
                    }, succeeds=(mode == "managed"))
                    if mode == "restricted":
                        failure = libc["verification"]["report"]["report"]
                        assert libc["code"] == "VerificationFailed"
                        assert libc["message"] == "a total scalar body requires a proof before compilation"
                        assert failure["status"] == "ERROR" and "Boogie was not found" in failure["diagnostic"]
                        observations["build_refusal"] = {
                            "stage": "libc-c-shared", "optimization": "O0",
                            "code": libc["code"], "message": libc["message"], "report_status": failure["status"],
                            "diagnostic": failure["diagnostic"], "wire_sha256": failure["boogie_source_sha256"],
                            "scalar_checks": failure["checks"],
                        }
                        break
                    check_checked_movable_errno(temporary, client, leaf, libc, libc["runtime_provider"], target)
        except AssertionError:
            missing = any(row["status"] == "ERROR" and "Boogie was not found" in row["diagnostic"]
                          for row in observations["verification"])
            if mode != "restricted" or not missing or "leaf_snapshot" in observations:
                raise
            observations["disposition"] = "missing-managed-verifier-before-leaf-publication"
        else:
            assert set(observations["authoring_refusals"]) == {"errno-pointer", "ordinary-c"}
            if mode == "restricted":
                assert "build_refusal" in observations and not observations["builds"] and not observations["runs"]
                observations["disposition"] = "leaf-published-libc-build-refused"
            else:
                assert set(observations["builds"]) == set(observations["runs"]) == {"O0", "O3"}
                assert all(item["exit"] == 0 for item in observations["runs"].values())
                observations["disposition"] = "leaf-published-and-observed"
        finally:
            shutdown_suite_daemons()
    return observations


def main():
    """Pin the tools and generate paired receipts with unchanged cases."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server", "rustc", "z3", "boogie", "dotnet"):
        parser.add_argument("--" + name, type=Path, required=True)
    args = parser.parse_args()
    tools = {name: getattr(args, name).resolve() for name in ("server", "rustc", "z3", "boogie", "dotnet")}
    checksum = {name: digest(path) for name, path in tools.items()}
    assert checksum["server"] == SERVER_SHA
    paths, package_tree, bodies = inspect_scope(args.checkout.resolve())
    sys.path.insert(0, str(args.checkout.resolve() / SUITE))
    native = {name: Path(shutil.which(name)).resolve() for name in NATIVE}
    rows = {}
    for mode in ("managed", "restricted"):
        with TemporaryDirectory(prefix=f"llmlang-errno-{mode}-") as scratch:
            root = Path(scratch)
            allow = root / "tools"
            allow.mkdir()
            for name, path in native.items():
                (allow / name).symlink_to(path)
            env = {"PATH": str(allow), "TMPDIR": scratch, "RUSTC": str(tools["rustc"]),
                   "Z3": str(tools["z3"]), "LC_ALL": "C"}
            if mode == "managed":
                env.update(BOOGIE=str(tools["boogie"]), DOTNET_ROOT=str(tools["dotnet"].parent))
            rows[mode] = run_leaf(mode, args.checkout.resolve(), tools["server"], root, env, bodies)
    assert rows["managed"]["disposition"] == "leaf-published-and-observed"
    assert rows["restricted"]["disposition"] == "leaf-published-libc-build-refused"
    assert rows["managed"]["positive_subjects"] == rows["restricted"]["positive_subjects"]
    print(json.dumps({"baseline": PIN, "python": platform.python_version(), "source_hashes": paths,
                      "package_tree": package_tree, "tools": checksum, "cases": rows}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
