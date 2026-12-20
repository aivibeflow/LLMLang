"""Author one LLMLang package and check its workload under real allocator families."""

import argparse
from hashlib import file_digest
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PLAN = json.loads((HERE / "criteria.json").read_text())
SIZES = PLAN["packet_sizes_bytes"]
SERVER_PIN = "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9"
SERVER_SOURCE = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
PROVIDERS = PLAN["providers"]
SYMBOLS = {"malloc", "calloc", "realloc", "free", "posix_memalign"}
SOURCE_TABLES = ("manifest.json", "package.json", "bindings.json", "exports.json", "interfaces.json",
                 "function_signatures.json", "functions.json", "contracts.json", "contract_rules.json",
                 "verification_obligations.json", "verification_runs.json", "versions.json")
SOURCE_FILES = ("prepare.body.json", "consume.body.json", "run.body.json", "driver.rs.in", "criteria.json", "run.py")

sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
sys.path.insert(0, str(ROOT / "draft/build/server"))
from atomic_builtins import EDITION, publish
from mcp_e2e import apply_request, local, scope, server, shutdown_suite_daemons


def identity(path):
    """Hash exact inputs and binaries without copying them into scratch."""
    with path.open("rb") as stream:
        return {"sha256": file_digest(stream, "sha256").hexdigest(), "bytes": path.stat().st_size}


def execute(*args, env=None):
    """Run a bounded operation and report complete diagnostics on failure."""
    done = subprocess.run(args, env=env, capture_output=True, text=True, timeout=35)
    assert (done.returncode, done.stderr) == (0, ""), (done.args, done.returncode, done.stdout, done.stderr)
    return done.stdout


def author(client, builtin):
    """Publish source bodies through the same API as hosted thread integration tests."""
    workspace = client.call("create_package", {"name": "packets", "language_version": EDITION})
    plain = local("plain")
    ops = [
        {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
    ]
    signatures = {
        "prepare": "(size: Usize, seed: I64) -> Option<ByteAllocation>",
        "consume": "(owner: ByteAllocation, size: Usize, salt: I64) -> I64",
        "run": "(serial: Bool) -> I64",
    }
    for name, signature in signatures.items():
        interface = f"{name}_api"
        ops.extend([
            {"op": "put_function", "id": name, "signature": signature,
             "canonical_body": json.loads((HERE / f"{name}.body.json").read_text())["canonicalBody"], "provided_contract": plain},
            {"op": "put_interface", "id": interface, "name": f"packets.{name}", "public_contract": plain},
            {"op": "bind", "interface": local(interface), "implementation": local(name),
             "expected_implementation": None},
        ])
    edited = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, "packets", ops))
    return client.call("commit_workspace", scope(edited))


def expected_checksums():
    """Derive each packet checksum directly from packet parameters and an index."""
    values = []
    for size, seed, salt in zip(SIZES, (13, 29), (41, 67)):
        values.append(sum(((7 * i + seed + salt) % 251) * (1 + i % 7) for i in range(size)))
    return values


def observe(driver, provider_name, provider, mode):
    """Authenticate actual ABI bindings and independently check work and ownership."""
    env = {key: value for key, value in os.environ.items()
           if not key.startswith(("LD_", "MALLOC_", "MIMALLOC_", "TCMALLOC_"))}
    if provider_name != "glibc":
        env["LD_PRELOAD"] = str(provider)
    actual = execute(driver, mode, env=env).splitlines()
    bindings = {}
    for row in actual[:5]:
        prefix, symbol, filename = row.split(maxsplit=2)
        assert prefix == "provider" and Path(filename).samefile(provider), (provider_name, row)
        bindings[symbol] = Path(filename).resolve().name
    assert bindings.keys() == SYMBOLS, bindings
    label, caller, result = actual[5].split()
    assert label == "result"
    parent = int(caller)
    result = int(result)
    assert result == (-2 if mode == "refusal" else expected_checksums()[0] * 100_000_000
                      + expected_checksums()[1]), (mode, result)

    rows = []
    pointers, owners, releases = {}, {}, {}
    for line in actual[6:]:
        label, operation, size, tid, address = line.split()
        assert label == "event"
        operation, size, tid, address = map(int, (operation, size, tid, address))
        assert size in SIZES and tid > 0
        if operation == 1:
            assert tid == parent and size not in pointers and address and address not in pointers.values()
            pointers[size] = address
            action = "allocate"
        elif operation == 2:
            assert size not in releases and pointers[size] == address
            releases[size] = tid
            action = "release"
        else:
            assert operation == 3 and tid == parent and address == 0 and size == SIZES[1], line
            action = "refuse"
        if tid != parent:
            owners.setdefault(tid, f"worker-{size}")
        rows.append({"action": action, "bytes": size, "thread": "caller" if tid == parent else owners[tid]})

    order = [(row["action"], row["bytes"]) for row in rows]
    if mode == "refusal":
        assert order == [("allocate", SIZES[0]), ("refuse", SIZES[1]), ("release", SIZES[0])]
        assert releases == {SIZES[0]: parent}, rows
    else:
        assert order[:2] == [("allocate", size) for size in SIZES]
        assert sorted(order[2:]) == [("release", size) for size in SIZES]
        assert len(set(releases.values())) == (1 if mode == "serial" else 2)
        assert (parent in releases.values()) == (mode == "serial"), (mode, order)
    return {"mode": mode, "result": result, "bindings": bindings, "events": rows,
            "distinct_workers": len(owners), "release_addresses_match": True}


def main():
    """Capture exact compiler artifacts and run fresh owned-packet processes."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "rustc", *PROVIDERS):
        parser.add_argument(f"--{name}", required=True, type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    assert identity(args.server)["sha256"] == SERVER_PIN
    archived = json.loads((HERE.parent / "ALLOCATOR-CONCURRENT-01/evidence.json").read_text())
    libraries = {name: identity(getattr(args, name)) for name in PROVIDERS}
    for name, item in libraries.items():
        assert item["sha256"] == archived["libraries"][name]["sha256"], (name, item)

    rows, builds = [], []
    snapshots, tables = {}, {}
    try:
        with TemporaryDirectory(prefix="llmlang-parallel-packets-") as directory:
            work = Path(directory)
            with patch.dict(os.environ, {"RUSTC": str(args.rustc)}):
                with server(args.server, work / "state") as client:
                    builtin = publish(client.call, host_threads=True)
                    package = author(client, builtin)
                    for name, snapshot in (("builtin", builtin), ("packets", package)):
                        imported = client.call("import_package", {"path": snapshot["package_path"]})
                        assert imported["snapshot_id"] == snapshot["snapshot_id"]
                        path = Path(snapshot["package_path"])
                        snapshots[name] = snapshot["snapshot_id"]
                        tables[name] = {entry: identity(path / entry) for entry in SOURCE_TABLES}
                    for level in PLAN["native_optimization"]:
                        output = client.call("build_package", {"snapshot_id": package["snapshot_id"],
                                             "target": "linux-x86_64", "optimize": bool(level)})
                        assert output["verification_status"] == "unchecked", output
                        assert not output.get("runtime_provider"), output
                        target = Path(output["artifact"])
                        symbol = output["exports"]["packets.run"]
                        driver_source = work / "driver.rs"
                        driver_source.write_text((HERE / "driver.rs.in").read_text().replace("@RUN_SYMBOL@", symbol))
                        driver = work / "driver"
                        execute(args.rustc, "--edition=2021", "-C", "opt-level=2",
                                "--extern", f"llmlang_native={target}", driver_source, "-o", driver)
                        builds.append({"level": level, "archive": identity(target), "driver": identity(driver),
                                       "source": identity(driver_source), "symbol": symbol})
                        for name in PROVIDERS:
                            for trial, mode in enumerate([
                                *["parallel"] * PLAN["parallel_trials_per_cell"], "serial", "refusal"
                            ], start=1):
                                observation = observe(driver, name, getattr(args, name), mode)
                                rows.append({"provider": name, "level": level, "trial": trial, **observation})
                        target.unlink()
                        driver.unlink()
            shutdown_suite_daemons()
    finally:
        shutdown_suite_daemons()
    helpers = ("atomic_builtins.py", "libc_errno_location.py", "mcp_client.py",
               "run_timing.py", "tests/mcp_e2e.py", "tests/mcp_test_daemon.py")
    print(json.dumps({
        "study": PLAN["id"], "baseline": PLAN["baseline"], "language": EDITION,
        "host": {"kernel": platform.release(), "arch": platform.machine(), "cpu_affinity": sorted(os.sched_getaffinity(0)),
                 "python": platform.python_version(), "libc": list(platform.libc_ver())},
        "inputs": {name: identity(HERE / name) for name in SOURCE_FILES},
        "authoring_helpers": {name: identity(ROOT / "draft/build/server" / name) for name in helpers},
        "server": identity(args.server) | {"source": SERVER_SOURCE},
        "rustc": identity(args.rustc) | {"version": execute(args.rustc, "-vV").strip()},
        "snapshots": snapshots, "package_tables": tables,
        "providers": libraries, "checksums": expected_checksums(), "builds": builds, "observations": rows,
    }, indent=2))


if __name__ == "__main__":
    main()
