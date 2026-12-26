"""Re-author both combined publications and replay each fresh history on the other store."""
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import sys

import check_linux_descriptors as d


def author(server, work, store):
    result = {}
    with d.frames.graph_session(server, work / ("author-" + store), store) as c:
        syscalls, libc = d.compose(c)
        for item in (syscalls, libc):
            name = item["package_name"]
            assert item["version_hash"] == d.VERSIONS[name]
            assert d.catalog.semantics(Path(item["package_path"])) == d.catalog.semantics(d.GROUP / name)
            result[name] = (d.io.clean_git_package(work / ("git-" + store) / name, item), d.package_tables(c, name))
    return result


def reject_changes(c, workspace):
    for name, old, new in (
        ("dup3", "oldfd as U32, newfd as U32", "newfd as U32, oldfd as U32"),
        ("dup3", "newfd as U32, flags", "newfd as U32, 0i32"),
        ("fchmod", "mode as U16", "mode as U8 as U16"),
        ("ftruncate", "U32, length", "U32, length as I32 as I64"),
        ("dup", "syscalls::dup(", "syscalls::fsync("),
        ("fsync", "syscalls::fsync(", "syscalls::dup("),
    ):
        sig, predicate, expr = d.OPERATIONS[name]
        assert old in expr
        fn, *_ = d.io.linux_function("libc", name, sig, "{ unsafe " + expr.replace(old, new) + " }")
        contract = dict(d.io.PLAIN, rules=[dict(kind="ensures", predicate=predicate)])
        d.scalar.reject(c, workspace, "wrong-" + name + str(len(old)), [contract, fn])
    assert c.call("inspect_workspace", dict(workspace_id=workspace["workspace_id"]))["revision"] == workspace["revision"]


def replay(server, work, store, source):
    state = work / ("replay-" + store)
    receipt = json.loads(d.RECEIPT.read_text())
    with d.frames.graph_session(server, state, store) as c:
        c.call("import_package", dict(path=str(d.BASE / "builtin")))
        for name, (path, _) in source.items():
            item = c.call("import_package", dict(path=str(path)))
            assert item["version_hash"] == d.VERSIONS[name] and item["verification_status"] == "unchecked"
    with d.frames.graph_session(server, state, store) as c:
        for name, (path, tables) in source.items():
            assert d.package_tables(c, name) == tables
            ws = d.workspace(c, name)
            report = d.verify(c, ws)["report"]["report"]
            pub = dict(package_name=name, version_hash=d.VERSIONS[name], imports=receipt[name]["imports"])
            built = d.io.build(c, pub, False)
            row = d.evidence(name, path, tables, report, built)
            assert row["runs"] == d.catalog.fingerprint(d.runs(tables))
            # Only a freshly produced toolchain history can differ. All
            # proof queries, selected edges, sources and inputs must match.
            assert row == dict(receipt[name], runs=row["runs"]), name
        reject_changes(c, ws)
        again = d.io.build(c, pub, False, built["build_inputs"])
        assert again["build_inputs"] == built["build_inputs"]
        d.native(state, again, "O0")
        d.native(state, d.io.build(c, pub, True), "O3")
        print(store, "fresh replay, six mutations refused, O0/O3 unchecked")


def main(server, work):
    work.mkdir(parents=True)
    stores = ("file", "sqlite")
    with ThreadPoolExecutor(max_workers=2) as pool:
        jobs = [pool.submit(author, server, work, store) for store in stores]
        a, b = [job.result() for job in jobs]
        for name in a:
            assert d.runs(a[name][1]) == d.runs(b[name][1])
            assert {k for k in a[name][1] if a[name][1][k] != b[name][1][k]} <= {"verification_runs"}
        # Preserve shipped evidence under its own toolchain. Compare every
        # current obligation and outcome independently of run timestamps.
        with d.frames.graph_session(server, work / "stored", "file") as c:
            for name in d.VERSIONS:
                path = (d.BASE if name == "builtin" else d.GROUP) / name
                c.call("import_package", dict(path=str(path)))
                if name == "builtin":
                    continue
                stored = d.runs(d.package_tables(c, name))
                current = d.runs(a[name][1])
                assert d.catalog.fingerprint(stored) == json.loads(d.RECEIPT.read_text())[name]["runs"]
                assert Counter((k, s) for k, _, s in stored) == Counter((k, s) for k, _, s in current)
                print(name, "stored", d.catalog.fingerprint(stored), "fresh", d.catalog.fingerprint(current),
                      Counter((t, s) for _, t, s in current), flush=True)
        jobs = [pool.submit(replay, server, work, store, source) for store, source in zip(stores, (b, a))]
        for job in jobs:
            job.result()


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("requires assertions")
    main(Path(sys.argv[1]).resolve(strict=True), Path(sys.argv[2]).resolve())
