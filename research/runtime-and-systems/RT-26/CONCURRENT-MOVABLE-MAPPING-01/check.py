"""Observe two movable child mappings through the preceding Toolchain fixture."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
PRIOR = Path("research/runtime-and-systems/RT-26/EXECUTOR-ADMISSION-CREDIT-01")


def digest(raw):
    """Identify the exact compiled inputs and artifact bytes."""
    return sha256(raw).hexdigest()


def instrument(source):
    """Add resource observations while retaining existing pipe and task events."""
    sites = (
        ("return setup();", "setup_mapping();\n        return setup();"),
        ("a_moved = pthread_self();",
         """a_moved = pthread_self();
        a_destination = fixture_tid();
        if (a_destination == a_origin || !reserve_mapping(&a_map, 3, 1, 1)) abort();"""),
        ("a_start = pthread_self();",
         """a_start = pthread_self();
        a_origin = fixture_tid();
        measure("mapping_a_origin", 1, 0, 0, 0, 0, 0, 0);"""),
        ('row("cancel_acknowledged", 1);',
         """row("cancel_acknowledged", 1);
        if (atomic_load(&held) != 3 || !a_map.area) abort();
        mapping_sample("mapping_cancellation_hold", 1, &a_map, cpu_ns());"""),
        ("return try_read(0);",
         """if (fixture_tid() != a_destination) abort();
        int read_a = try_read(0);
        release_mapping(&a_map, 1);
        return read_a;"""),
        ("return try_read(1);",
         """if (fixture_tid() != a_origin || atomic_load(&held) != 3) abort();
        int mapped = reserve_mapping(&b_map, 2, 2, 2);
        if (mapped) mapping_sample("mapping_a_during_b", 1, &a_map, cpu_ns());
        int read_b = try_read(1);
        if (mapped) release_mapping(&b_map, 2);
        return read_b;"""),
        ('row("a_duplicate_refused", 1);',
         """row("a_duplicate_refused", 1);
        if (atomic_load(&held) || a_map.area || b_map.area) abort();
        measure("mapping_final", 0, 0, 0, 0, 0, 0, 0);"""),
    )
    for before, after in sites:
        assert source.count(before) == 1, before
        source = source.replace(before, after, 1)
    return (HERE / "mapping.c").read_text() + "\n" + source


def native_cases(client, commit, expected):
    """Build the exact snapshot and execute each ordinary process profile."""
    build = client.call("build_package", {"snapshot_id": commit["snapshot_id"],
                                          "target": "linux-x86_64", "optimize": True})
    artifact = Path(build["artifact"])
    assert build["verification_status"] == "unchecked"
    artifact_binding = {"sha256": digest(artifact.read_bytes()), "bytes": artifact.stat().st_size,
                        "snapshot": commit["snapshot_id"]}
    cases = {}
    for key, mode in (("open-before-ack", 0), ("open-after-ack", 1), ("closed-after-ack", 2)):
        for guard in (0, 1):
            output = subprocess.run([artifact], capture_output=True, timeout=15,
                                    env=os.environ | {"LLMLANG_CREDIT_CASE": str(mode),
                                                      "LLMLANG_MAPPING_GUARD": str(guard)})
            assert output.returncode == 0 and not output.stderr, (key, guard, output)
            rows = [json.loads(line) for line in output.stdout.splitlines()]
            old = [row for row in rows if not row[0].startswith("mapping_")]
            assert old == expected[key]["rows"], (key, guard, old)
            cases[f"{key}/{guard}"] = {"pipe_observations": old, "event_order": [row[0] for row in rows],
                                       "mapping_observations": [row for row in rows if row[0].startswith("mapping_")]}
    return artifact_binding, cases


def run(root, executable):
    """Author the unchanged bodies, cold import them and run six native cases."""
    prior = runpy.run_path(str(root / PRIOR / "check.py"))
    pins = {name: digest((root / PRIOR / name).read_bytes()) for name in ("check.py", "probe.c", "bodies.json", "native-37.json")}
    for name, expected in pins.items():
        data = subprocess.check_output(["git", "-C", root, "show", f"{PROTOCOL['baseline']}:{PRIOR/name}"])
        assert digest(data) == expected
    assert prior["digest"](executable) == prior["PROTOCOL"]["server_sha256"]
    prior["checkout_scope"](root)
    help_path = root / prior["HELPS"]
    sys.path.insert(0, str(help_path))
    import c_import_target
    from mcp_e2e import server, shutdown_suite_daemons
    compile_archive = c_import_target.make_archive
    source_text = (root / PRIOR / "probe.c").read_text()
    provider = instrument(source_text)

    def archive(work, name, source, optimize):
        assert name == "credit_probe" and source == source_text
        return compile_archive(work, name, provider, optimize)

    baseline = json.loads((root / PRIOR / "native-37.json").read_bytes())["native"]["cases"]
    with TemporaryDirectory(prefix="rt26-concurrent-mapping-") as tmp:
        work = Path(tmp)
        scratch = work / "scratch"
        scratch.mkdir()
        with patch.dict(os.environ, {"TMPDIR": str(scratch)}):
            try:
                with server(executable, work / "author") as client:
                    with patch.object(c_import_target, "make_archive", archive):
                        builtin, commit, compiled, author = prior["prepare"](client, work)
                with server(executable, work / "consumer") as client:
                    for package in (builtin, commit):
                        imported = client.call("import_package", {"path": package["package_path"]})
                        assert imported["snapshot_id"] == package["snapshot_id"]
                    client.install_archives(compiled)
                    artifact, cases = native_cases(client, commit, baseline)
            finally:
                shutdown_suite_daemons()
    return {"pins": pins, "artifact": artifact, "author": author,
            "provider_sha256": digest(provider.encode()), "cases": cases}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("checkout", type=Path)
    parser.add_argument("server", type=Path)
    args = parser.parse_args()
    print(json.dumps(run(args.checkout.resolve(), args.server.resolve()), indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
