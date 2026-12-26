"""Reconcile current rows in the wave 9 selections and recover the 12 additional selections via MCP."""
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from bootstrap_current_unified_boundary_e2e import archived_function_rows, check_source_identities
from mcp_e2e import TestSession, connect_http
from mcp_test_daemon import daemon
from unified_active_named_e2e import COUNTS, PROVIDERS, ROOTS, reauthor
from unified_profile_named_e2e import DRAFT, FIXTURES, ROWS
from unified_stdlib_byte_sequence_e2e import clean_git_package

EXTRA = json.loads((FIXTURES / "wave9_named_profiles.json").read_bytes())
WAVE = json.loads((DRAFT / "reports/implementation-073-075-integration-wave9.json").read_bytes())
DESCRIPTOR = "packages/profiles/linux-descriptors/"
BOOT = "packages/profiles/linux-descriptor-bootstrap/"
FRAME = "packages/profiles/linux-syscall-examples/"
OPS = "packages/profiles/linux-examples/"
BUILTIN = str((PROVIDERS / "builtin").relative_to(DRAFT))


def inventory():
    base = {str(((PROVIDERS if n in ("builtin", "syscalls", "stdlib") else DRAFT / "packages") / n)
                .relative_to(DRAFT)): count for n, count in COUNTS.items()}
    hosted = {k for k in ROWS if k.startswith("build/server/tests/fixtures/")}
    assert sum(ROWS[k]["rows"] for k in hosted) == 23
    prior = {k: v["rows"] for k, v in ROWS.items() if k not in hosted}
    assert not base.keys() & prior.keys()
    prior.update(base)
    assert not prior.keys() & EXTRA.keys()
    counts = {**prior, **{k: v["rows"] for k, v in EXTRA.items()}}
    expected = {k: v["rows"] for k, v in WAVE["unified"].items()}
    # Only the ordinary application stdlib grew in this subset. The two
    # descriptor executables are independently checked by their own replay.
    app = "packages/profiles/linux-examples/stdlib"
    assert expected[app] == 43
    expected[app] += 1
    assert counts == expected
    assert len(prior) == 25 and len(EXTRA) == 12
    pins = {}
    foreign = set()
    for path, count in counts.items():
        rows = archived_function_rows(DRAFT / path)
        assert len(rows) == count, path
        pins[path] = set(rows)
        for pin, (*_, text) in rows.items():
            if text.startswith("extern "):
                assert path == "packages/profiles/darwin/darwin_io"
                foreign.add(pin)
            else:
                assert text.startswith("{") and text.endswith("}"), (path, pin)
    old = set.union(*(pins[k] for k in prior))
    new = set.union(*(pins[k] for k in EXTRA))
    assert (sum(prior.values()), len(old), sum(counts.values()), len(old | new)) == (418, 328, 535, 350)
    assert (len(new), len(new & old), len(new - old), len(foreign)) == (92, 70, 22, 10)
    assert not new & foreign
    print("535 product rows in wave 9 selections, 350 distinct (340 bodies, 10 declarations), 23 fixture rows separate")
    print("117 added bodies, 92 distinct, 70 shared with prior product selections, 22 additional")


def selections():
    common = [BUILTIN, DESCRIPTOR + "syscalls"]
    groups = {
        "bootstrap": common + [BOOT + "stdlib", BOOT + "bootstrap_scalar_stdio"],
        "applications": common + [DESCRIPTOR + "libc", OPS + "balance_ops", OPS + "calculator_ops",
                                  DESCRIPTOR + "stdlib"] + sorted(k for k in EXTRA if k.startswith("examples/")),
        "frames": [FRAME + n for n in ("syscall_example_ops", "child_frame", "stream_frame")],
    }
    # syscalls is needed in both graphs. Count and reauthor it only in applications.
    subjects = [k for group, paths in groups.items() for k in paths if subject(group, k)]
    assert sorted(subjects) == sorted(EXTRA)
    return groups


def subject(group, path):
    return path in EXTRA and not (group == "bootstrap" and path == DESCRIPTOR + "syscalls")


def replay(server, work, group, paths, store):
    state = work / group / store
    before = {}
    for restart in (False, True):
        with daemon(server, "--state-store", store, "--state-dir", state, shutdown_timeout=120) as (url, token), \
                connect_http(url, token=token, timeout=1200) as connection:
            client = TestSession(connection, state)
            if not restart:
                assert not client.call("inspect_spg", {})["packages"]
                for key, path in paths.items():
                    item = EXTRA.get(key) or ROWS.get(key) or {"version": ROOTS["builtin"], "imports": {}}
                    pub = client.call("import_package", {"path": str(path)})
                    assert (pub["version_hash"], pub["imports"]) == (item["version"], item["imports"]), key
                    print(store, group, key, pub["verification_status"], flush=True)
            for key, path in paths.items():
                if not subject(group, key):
                    continue
                name = path.name
                assert sha256((path / "functions.dump").read_bytes()).hexdigest() == EXTRA[key]["functions_dump"]
                wire = archived_function_rows(path)
                raw = client.call("inspect_spg", {"package_name": name, "mode": "raw"})
                tables = raw["tables"]
                check_source_identities(tables, raw["manifest"], wire)
                if restart:
                    assert tables == before[key], key
                    reauthor(client, name, tables, wire)
                else:
                    before[key] = tables
    functions = {k: v["functions"] for k, v in before.items()}
    return sha256(json.dumps(functions, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def main(server):
    inventory()
    with TemporaryDirectory() as tmp, ThreadPoolExecutor(max_workers=2) as pool:
        work = Path(tmp)
        for group, keys in selections().items():
            paths = {k: clean_git_package(work / group / Path(k).name,
                                         {"package_name": Path(k).name, "package_path": DRAFT / k})
                     for k in keys}
            file, sqlite = [pool.submit(replay, server, work, group, paths, s) for s in ("file", "sqlite")]
            digest = file.result()
            assert digest == sqlite.result(), group
            print(group, digest, flush=True)


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve())
