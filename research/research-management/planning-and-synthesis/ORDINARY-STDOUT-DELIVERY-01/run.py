"""Build two ordinary delivery forms for the same published stdout writer."""

import argparse
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import platform
import re
import shutil
import signal
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
BODIES = {name: entry["canonicalBody"] for name, entry in json.loads((HERE / "bodies.json").read_bytes()).items()}
PACKAGE = "rt_synthesis_stdio"
SYMBOL = "llmlang_c_synthesis_stdout_writer"
DEPENDENCIES = ("builtin", "syscalls", "darwin_io", "stdlib")
ROUTES = ("direct", "shared")
SYSTEM_LIBRARIES = {"libc.so.6", "libgcc_s.so.1", "libm.so.6", "libdl.so.2", "libpthread.so.0", "ld-linux-x86-64.so.2"}
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))

from mcp_e2e import apply_request, local, scope, server, shutdown_suite_daemons, stop_suite_daemon


def digest(path):
    with path.open("rb") as handle:
        return file_digest(handle, "sha256").hexdigest()


def git(*args):
    return subprocess.check_output(["git", "-C", ROOT, *args])


def check_pins(executable):
    assert digest(executable) == PROTOCOL["server_sha256"]
    assert not git("diff", "--name-only", PROTOCOL["server_source"], PROTOCOL["baseline"], "--",
                   "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock")
    for name, oid in PROTOCOL["pinned_inputs"].items():
        assert git("rev-parse", f"{PROTOCOL['baseline']}:{name}").decode().strip() == oid
        path = ROOT / name
        if path.is_dir():
            indexed = git("ls-tree", "-rz", oid).split(b"\0")
            for row in indexed:
                if row:
                    head, child = row.decode().split("\t", 1)
                    mode, kind, blob = head.split()
                    assert mode == "100644" and kind == "blob"
                    assert git("cat-file", "blob", blob) == (path / child).read_bytes()
        else:
            assert git("cat-file", "blob", oid) == path.read_bytes()


def import_dependencies(client):
    receipts = {}
    for name in DEPENDENCIES:
        path = ROOT / "draft/packages" / name
        metadata = json.loads((path / "package.json").read_bytes())
        receipt = client.call("import_package", {"path": str(path)})
        assert metadata["name"] == name and receipt["snapshot_id"] == metadata["snapshot_id"]
        selection = metadata["selection"]
        assert receipt["version"] == selection.get("binding_version", selection.get("version"))
        receipts[name] = {"snapshot": receipt["snapshot_id"], "version": receipt["version"]}
    return receipts


def author(executable, root):
    with server(executable, root) as client:
        dependencies = import_dependencies(client)
        work = client.call("create_package", {"name": PACKAGE, "language_version": "2.5.8.1.1"})
        ops = [
            {"op": "set_version", "version": "1", "expected_version": None},
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "pin_dependency", "name": "stdlib", "version": dependencies["stdlib"]["version"],
             "expected_version": None},
        ]
        target = {"arch": "x86_64", "os": "linux"}
        for name, signature in (("writer", "() -> I32"), ("main", "() -> ExitStatus")):
            ops.extend((
                {"op": "put_function", "id": name, "signature": signature, "canonical_body": BODIES[name],
                 "provided_contract": local("plain"), **target},
                {"op": "put_interface", "id": f"{name}_interface", "name": name, "public_contract": local("plain")},
                {"op": "bind", "interface": local(f"{name}_interface"), "implementation": local(name),
                 "expected_implementation": None, **target},
            ))
        ops.extend((
            {"op": "put_export", "interface": local("writer_interface"),
             "declaration": {"abi": "linux-x86_64-sysv", "symbol": SYMBOL}},
            {"op": "set_entry_point", "implementation": local("main"), "expected_implementation": None},
        ))
        edited = client.call("apply_change_set", apply_request(work["workspace_id"], 0, "publish-stdout-fork", ops))
        verified = client.call("verify_workspace", scope(edited))
        assert verified["report"]["ok"]
        publication = client.call("commit_workspace", scope(edited))
        published = Path(publication["package_path"])
        wanted = {name: edited["identities"][name] for name in ("writer", "main", "writer_interface")}
        manifest = json.loads((published / "manifest.json").read_bytes())
        assert manifest["dependencies"] == {"stdlib": dependencies["stdlib"]["version"]}
        projection = client.call("inspect_spg", {"snapshot_id": publication["snapshot_id"]})
        relations = [row for row in projection["call_graph"]["edges"]
                     if row["caller"] == wanted["main"] and row["callee"] == wanted["writer"]]
        assert len(relations) == 1
        record = json.loads((published / "package.json").read_bytes())
        assert record["snapshot_id"] == publication["snapshot_id"] and record["selection"]["entry_point"] == wanted["main"]
        functions = {row["implHash"]: row for row in json.loads((published / "functions.json").read_bytes())}
        rows = {name: functions[wanted[name]]["canonicalBody"] for name in ("writer", "main")}
        exported = json.loads((published / "exports.json").read_bytes())
        assert any(row["interfaceHash"] == wanted["writer_interface"] for row in exported)
        metadata = {"dependencies": dependencies, "snapshot": publication["snapshot_id"],
                    "verification_status": verified["report"]["report"]["status"], "identities": wanted,
                    "exact_entry_to_writer_edge": relations[0], "export_declarations": exported,
                    "retained_body_sha256": {name: sha256(body.encode()).hexdigest() for name, body in rows.items()}}
        return published, metadata


def readelf(path):
    by_name = subprocess.check_output(["readelf", "-Wd", path], text=True)
    programs = subprocess.check_output(["readelf", "-Wl", path], text=True)
    needs = sorted(re.findall(r"\(NEEDED\).*\[([^\]]+)\]", by_name))
    interpreter = re.findall(r"Requesting program interpreter: ([^\]]+)", programs)
    assert len(interpreter) <= 1
    return {"needed": needs, "interpreter": interpreter[0] if interpreter else None}


def elf_component(source, destination):
    shutil.copy2(source, destination)
    data = readelf(destination)
    data |= {"name": destination.name, "bytes": destination.stat().st_size, "sha256": digest(destination)}
    assert data["sha256"] == digest(source)
    return data


def offline_build(executable, root, package, metadata, route, optimize, deployment):
    deployment.mkdir()
    level = 3 if optimize else 0
    deployment_components = {}
    try:
        with server(executable, root) as client:
            assert import_dependencies(client) == metadata["dependencies"]
            fresh = client.call("import_package", {"path": str(package)})
            assert fresh["snapshot_id"] == metadata["snapshot"] and fresh["verification_status"] == "unchecked"
            args = {"snapshot_id": fresh["snapshot_id"], "target": "linux-x86_64", "optimize": optimize}
            if route == "shared":
                args["artifact_kind"] = "c_shared"
            before_build = perf_counter_ns()
            built = client.call("build_package", args)
            build_wall = perf_counter_ns() - before_build
            assert built["snapshot_id"] == fresh["snapshot_id"] and built["verification_status"] == "unchecked"
            artifact = Path(built["artifact"])
            if route == "shared":
                assert built["exports"][f"{PACKAGE}.writer"] == SYMBOL
                entry = deployment / "launch"
                shim = artifact.parent / "launch"
                before_cc = perf_counter_ns()
                subprocess.run(["cc", "-std=c17", "-Wall", "-Wextra", "-Werror", f"-O{level}",
                                "-include", built["header"], HERE / "host.c", "-L.", f"-l:{artifact.name}",
                                "-Wl,-rpath,$ORIGIN", "-o", shim], cwd=artifact.parent, check=True, timeout=30)
                cc_wall = perf_counter_ns() - before_cc
                deployment_components["launcher"] = elf_component(shim, entry)
                deployment_components["shared"] = elf_component(artifact, deployment / artifact.name)
            else:
                entry = deployment / artifact.name
                deployment_components["standalone"] = elf_component(artifact, entry)
                cc_wall = None
            provider = built.get("runtime_provider")
            if provider:
                path = Path(provider["artifact"])
                assert path.name == provider["soname"]
                deployment_components["runtime_provider"] = elf_component(path, deployment / path.name)
            expected_names = {data["name"] for data in deployment_components.values()}
            assert {path.name for path in deployment.iterdir()} == expected_names
            for component in deployment_components.values():
                assert set(component["needed"]) <= expected_names | SYSTEM_LIBRARIES
            details = {"components": deployment_components,
                       "delivery_bytes": sum(component["bytes"] for component in deployment_components.values()),
                       "build_wall_ns": build_wall, "c_launcher_wall_ns": cc_wall,
                       "build_status": built["verification_status"], "import_status": fresh["verification_status"],
                       "snapshot": fresh["snapshot_id"], "export_map": built["exports"]}
    finally:
        stop_suite_daemon(root)
    return entry, details


def run_process(artifact, output):
    result = subprocess.run([str(artifact)], cwd=artifact.parent, stdout=output, stderr=subprocess.PIPE,
                            env={"PATH": "/usr/bin:/bin", "LC_ALL": "C"}, restore_signals=False,
                            check=False, timeout=10)
    return {"exit": result.returncode, "stdout_hex": (result.stdout or b"").hex(), "stderr_hex": result.stderr.hex()}


def check_cases(artifact):
    cases = {"pipe": run_process(artifact, subprocess.PIPE)}
    with open("/dev/full", "wb") as full:
        cases["dev_full"] = run_process(artifact, full)
    read_end, write_end = os.pipe()
    os.close(read_end)
    try:
        cases["closed_pipe"] = run_process(artifact, write_end)
    finally:
        os.close(write_end)
    assert cases == PROTOCOL["cases"], cases
    return cases


def compare(executable, directory, seed):
    previous_signal = signal.signal(signal.SIGPIPE, signal.SIG_IGN)
    old_affinity = os.sched_getaffinity(0)
    chosen_cpu = min(old_affinity)
    os.sched_setaffinity(0, {chosen_cpu})
    rounds = PROTOCOL["measurement"]["paired_rounds_per_level_per_seed"]
    repetitions = PROTOCOL["measurement"]["successful_launches_per_batch"]
    try:
        package, provenance = author(executable, directory / "author")
        profiles = {}
        for optimize in (False, True):
            level = "O3" if optimize else "O0"
            with TemporaryDirectory(prefix=level + "-", dir=directory) as staging:
                staging = Path(staging)
                artifacts = {}
                routes = {}
                for route in ROUTES:
                    with TemporaryDirectory(prefix=f"{route}-cold-", dir=directory) as cold:
                        entry, receipt = offline_build(executable, Path(cold) / "state", package, provenance,
                                                       route, optimize, staging / route)
                    artifacts[route] = entry
                    receipt["correctness"] = check_cases(entry)
                    routes[route] = receipt
                blocks = []
                for block in range(rounds):
                    order = ROUTES[:: -1 if (block + int(seed == 91)) % 2 else 1]
                    samples = {}
                    for route in order:
                        start = perf_counter_ns()
                        proc_rows = [run_process(artifacts[route], subprocess.PIPE) for _ in range(repetitions)]
                        duration = perf_counter_ns() - start
                        assert all(row == PROTOCOL["cases"]["pipe"] for row in proc_rows)
                        samples[route] = {"elapsed_ns": duration, "runs": len(proc_rows),
                                          "observations_sha256": sha256(json.dumps(proc_rows, sort_keys=True).encode()).hexdigest()}
                    blocks.append({"block": block + 1, "order": order, "routes": samples})
                profiles[level] = {"routes": routes, "blocks": blocks}
        return {"seed": seed, "cpu": chosen_cpu, "platform": platform.platform(),
                "python": platform.python_version(), "gcc": subprocess.check_output(["cc", "--version"], text=True).splitlines()[0],
                "readelf": subprocess.check_output(["readelf", "--version"], text=True).splitlines()[0],
                "baseline": PROTOCOL["baseline"], "server_sha256": PROTOCOL["server_sha256"],
                "protocol_sha256": digest(HERE / "protocol.json"), "body_sha256": digest(HERE / "bodies.json"),
                "host_source_sha256": digest(HERE / "host.c"), "provenance": provenance, "profiles": profiles}
    finally:
        os.sched_setaffinity(0, old_affinity)
        signal.signal(signal.SIGPIPE, previous_signal)
        shutdown_suite_daemons()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server", type=Path, required=True)
    parser.add_argument("--seed", type=int, choices=(37, 91), required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    executable = args.server.resolve()
    check_pins(executable)
    with TemporaryDirectory(prefix="ordinary-stdout-delivery-") as directory:
        result = compare(executable, Path(directory), args.seed)
    args.output.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
