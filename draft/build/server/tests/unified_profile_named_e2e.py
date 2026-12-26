"""Reconstruct the wave 7 named profile rows from clean independent selections."""
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

from bootstrap_current_unified_boundary_e2e import archived_function_rows, check_source_identities
from mcp_e2e import TestSession, connect_http
from mcp_test_daemon import daemon
from unified_active_named_e2e import PROVIDERS, ROOTS, reauthor
from unified_stdlib_byte_sequence_e2e import clean_git_package

DRAFT = PROVIDERS.parents[2]
FIXTURES = Path(__file__).parent / "fixtures"
ROWS = json.loads((FIXTURES / "active_named_profiles.json").read_bytes())


def inventory():
    groups = {}
    for path, item in ROWS.items():
        source = DRAFT / path
        name = source.name
        group = source.parent.name
        if name == "libm":
            group = "numerical"
        elif name == "completion_work":
            group = name
        elif group == "linux-x86_64":
            group = "linux-examples"
        groups.setdefault(group, {})[name] = (source, item)
    assert sum(v["rows"] for v in ROWS.values()) == 308
    return groups


def check_runs(tables, path):
    # Check the exact publication that retained earlier deadline-limited runs.
    # Do not schedule a fresh solver campaign.
    receipt = json.loads((FIXTURES / "libm_publication.json").read_bytes())
    for filename, expected in receipt["files"].items():
        assert sha256((path / filename).read_bytes()).hexdigest() == expected
    runs = tables["verification_runs"].values()
    assert Counter(r["status"] for r in runs) == {"UNKNOWN": 375, "VERIFIED": 1144}
    latest = {r["obligationHash"]: r["status"] for r in sorted(runs, key=lambda r: int(r["checkedAt"]))}
    assert len(latest) == 388 and latest.keys() == tables["verification_obligations"].keys()
    assert set(latest.values()) == {"VERIFIED"}


def replay(server, root, group, members, store):
    work = root / group / store
    state = work / "state"
    work.mkdir(parents=True)
    output = {}
    with daemon(server, "--state-store", store, "--state-dir", state, shutdown_timeout=120) as (url, token), \
            connect_http(url, token=token, timeout=1200) as connection:
        client = TestSession(connection, state)
        assert client.call("inspect_spg", {})["packages"] == []
        pending = members.copy()
        if group in ("linux-core", "linux-examples"):
            for name in ("builtin", "syscalls"):
                pending[name] = (PROVIDERS / name, dict(version=ROOTS[name], imports=(
                    {} if name == "builtin" else {"builtin:native_package": ROOTS["builtin"]})))
        restored = {}
        while pending:
            name = next(n for n, (_, v) in pending.items() if all(
                pin is None or restored.get(slot.split(":")[0]) == pin for slot, pin in v["imports"].items()))
            src, item = pending.pop(name)
            path = clean_git_package(work / name, {"package_name": name, "package_path": src})
            pub = client.call("import_package", {"path": str(path)})
            assert (pub["version_hash"], pub["imports"]) == (item["version"], item["imports"])
            restored[name] = pub["version_hash"]
            if name not in members:
                continue
            assert sha256((path / "functions.dump").read_bytes()).hexdigest() == item["functions_dump"]
            wire = archived_function_rows(path)
            raw = client.call("inspect_spg", {"package_name": name, "mode": "raw"})
            tables = raw["tables"]
            check_source_identities(tables, raw["manifest"], wire)
            bound = {b["implHash"] for b in tables["bindings"].values()}
            assert len(wire) == item["rows"] and len(bound) == item["bound"] and bound <= wire.keys()
            if name == "libm":
                check_runs(tables, path)
            reauthor(client, name, tables, wire)
            output[name] = tables["functions"]
            print(store, group, name, len(wire), pub["verification_status"], flush=True)
            if name in ("waits", "0001-hello-world"):
                result = client.call("build_package", dict(package_name=name, target="linux-x86_64",
                                     expected_version_hash=item["version"], expected_imports=item["imports"],
                                     optimize=store == "sqlite"))
                assert result["verification_status"] == "unchecked"
                observed = subprocess.run([result["artifact"]], check=True, capture_output=True, timeout=15)
                assert observed.stdout == (b"" if name == "waits" else b"Hello, world!\n"), observed
                print(store, name, "native unchecked", flush=True)
    digest = sha256(json.dumps(output, sort_keys=True, separators=(",", ":")).encode()).hexdigest()
    print(store, group, digest, flush=True)
    return digest


def main(server, selected):
    groups = inventory()
    with TemporaryDirectory() as tmp, ThreadPoolExecutor(max_workers=4) as pool:
        jobs = {g: [pool.submit(replay, server, Path(tmp), g, groups[g], store)
                    for store in ("file", "sqlite")] for g in selected or groups}
        for group, (file, sqlite) in jobs.items():
            assert file.result() == sqlite.result(), group


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve(), sys.argv[2:])
