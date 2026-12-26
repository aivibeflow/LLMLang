"""Check the two ADR-080 syscall projections and their independent 0009 selections."""
from hashlib import sha256
import json
from pathlib import Path
import shutil
import sys
from tempfile import TemporaryDirectory

from maintained_parameter_search_e2e import CATALOG, DRAFT, LINUX, session
from unified_stdlib_byte_sequence_e2e import clean_git_package

INDEX = "function_features.pb"
MESSAGE = "ValidationFailed: unsupported callback intermediate type USize (fixed 64-bit)"
HELLO = "0009-syscall-hello-world"
GRAPHS = json.loads(Path(__file__).with_name("fixtures").joinpath("usize_feature_graphs.json").read_text())
BASE = {"syscalls.fcntl", "syscalls.lseek", "syscalls.close"}
# Digests of all 17 raw tables before the diagnostic change, including contracts,
# binding and call-compatibility keys, canonical bodies and verification tables.
CASES = {
    "linux-framing": ("linux-examples", BASE, 9,
                      "f9b11b176ca0fcbcd8d83a1a7054d3d4ea3b301f74eb72bbbd33f20881fa2729"),
    "linux-descriptors": ("linux-descriptors", BASE | {
        "syscalls.fsync", "syscalls.ftruncate", "syscalls.dup3", "syscalls.dup", "syscalls.fchmod",
    }, 14, "27e0e15fa8f64602ed8a4c9aaa5133965888c02e400c850dc2a5a07bcc78e0b9"),
}


def inspect(c, case):
    _, names, count, digest = CASES[case]
    tables = c.call("inspect_spg", dict(package_name="syscalls", mode="raw"))["tables"]
    assert sha256(json.dumps(tables, sort_keys=True, separators=(",", ":")).encode()).hexdigest() == digest
    assert len(tables["verification_obligations"]) == count and not tables["verification_runs"]
    bindings = {row["implHash"]: tables["interfaces"][row["interfaceHash"]]
                for row in tables["bindings"].values()}
    rows = c.call("inspect_spg", dict(package_name="syscalls", table="function_features"))["tables"]["function_features"]
    assert len(rows) == count and {r["impl_hash"] for r in rows.values()} == bindings.keys()
    affected = set()
    for key, row in rows.items():
        pin = row["impl_hash"]
        assert key == pin + ":" + row["analysis_context_digest"]
        if bindings[pin]["name"] in names:
            assert row["diagnostics"] == [MESSAGE] and row["status"] == "incomplete"
            assert row["direct_features"] is None
            affected.add(bindings[pin]["name"])
        else:
            assert MESSAGE not in row["diagnostics"]
    assert affected == names
    return rows


def run(server, work, case, store, previous):
    paths = CATALOG["profiles"][CASES[case][0]]
    selected = [*paths[:2], next(p for p in paths if p.endswith("/" + HELLO))]
    assert selected[1] == f"packages/profiles/{case}/syscalls"
    state = work / "state"
    with session(server, state, store) as c:
        for path in selected:
            name = Path(path).name
            source = clean_git_package(work / name, dict(package_name=name, package_path=DRAFT / path))
            if name == "syscalls":
                stale = shutil.copytree(source, work / "stale")
                data = (stale / INDEX).read_bytes()
                assert data.count(MESSAGE.encode()) == len(CASES[case][1])
                (stale / INDEX).write_bytes(data.replace(MESSAGE.encode(), MESSAGE.replace("64-", "32-").encode()))
                refused = c.call("import_package", dict(path=str(stale)), succeeds=False)
                assert "stale or noncanonical function feature index" in refused["message"]
            pub = c.call("import_package", dict(path=str(source)))
            assert pub["version_hash"] == CATALOG["pins"][path]
            live = state / "packages" / name / "@unified"
            assert all((source / f.name).read_bytes() == f.read_bytes() for f in live.iterdir() if f.is_file())
        rows = inspect(c, case)
        builds = {}
        for name in ("syscalls", HELLO):
            args = dict(package_name=name, target=LINUX, optimize=False)
            result = c.call("build_package", args)
            assert result["verification_status"] == "unchecked"
            builds[name] = result["build_inputs"]
            graph = GRAPHS[selected[1] if name == "syscalls" else selected[2]]
            assert builds[name]["capability_graph_digest"] == graph["current"]
            if name == "syscalls":
                assert sorted(r["impl_hash"] for r in rows.values() if r["diagnostics"] == [MESSAGE]) == graph["affected"]
                old = dict(builds[name], capability_graph_digest=graph["previous"])
                assert old != builds[name]
                stale = c.call("build_package", dict(args, expected_build_inputs=old), succeeds=False)
                assert stale["code"] == "MissingDependency" and "recorded build inputs" in stale["message"]
            if name == HELLO:
                # This caller only selects write, whose projection did not change.
                assert builds[name]["capability_graph_digest"] == graph["previous"]
                assert builds[name]["imports"] == {"syscalls:native_package": CATALOG["pins"][selected[1]]}
                if previous:
                    assert previous["version_hash"] == builds[name]["version_hash"]
                    assert previous["imports"] != builds[name]["imports"]
                    stale = c.call("build_package", dict(args, expected_build_inputs=previous), succeeds=False)
                    assert stale["code"] == "MissingDependency" and "recorded build inputs" in stale["message"]
        print(store, case, len(rows), "rows, Git recovery and unchecked Linux builds passed", flush=True)
        return rows, builds


if __name__ == "__main__":
    baseline = {}
    for backend in ("file", "sqlite"):
        prior = None
        for profile in CASES:
            with TemporaryDirectory() as temp:
                observed = run(Path(sys.argv[1]).resolve(), Path(temp), profile, backend, prior)
                assert baseline.setdefault(profile, observed) == observed
                prior = observed[1][HELLO]
