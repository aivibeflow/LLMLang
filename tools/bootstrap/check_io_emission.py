"""Cross-store ordinary Linux I/O publication and assembled wrapper checks."""
from pathlib import Path
import sys

import check_linux_descriptor_transfer as transfer
from check_linux_descriptor_transfer import IO, frames, io, old, package_tables, verify


def author(server, work, store):
    with frames.graph_session(server, work / ("author-" + store), store) as c:
        review = old.read(io.REVIEW)
        b = io.author_builtin(c, review["descriptor_catalog"])
        s, pins = io.author_syscalls(c, b, review, old.read(io.LSEEK_REVIEW),
                                     metadata=old.read(io.METADATA_REVIEW))
        assert s["version_hash"] == IO and len(pins) == 9
        io.check_named_syscalls(c, pins)
        tables = package_tables(c, "syscalls")
        paths = [io.clean_git_package(work / store / p["package_name"], p) for p in (b, s)]
        return paths, s, pins, tables, io.build(c, s, False)["build_inputs"]


def replay(server, work, store, source):
    paths, pub, pins, tables, inputs = source
    state = work / ("restore-" + store)
    with frames.graph_session(server, state, store) as c:
        for path in paths:
            imported = c.call("import_package", dict(path=str(path)))
            assert imported["verification_status"] == "unchecked"
        assert imported["version_hash"] == IO and imported["imports"] == pub["imports"]
    with frames.graph_session(server, state, store) as c:
        assert package_tables(c, "syscalls") == tables
        io.check_named_syscalls(c, pins)
        ws = c.call("open_workspace", dict(package_name="syscalls"))
        for _ in range(2):
            report = verify(c, ws)["report"]["report"]
            assert report["status"] == "ASSUMPTIONS_RECORDED"
            calls = report["ordinary_transfers"]
            assert set(calls) == {p["implementation_hash"] for p in pins.values()}
            for p in pins.values():
                call = calls[p["implementation_hash"]]
                assert call["status"] == "CONDITIONAL"
                for key in ("obligation_hash", "primitive_contract_hash", "query_hash"):
                    assert call[key] == p[key]
                edge = tables["verification_obligations"][call["obligation_hash"]]
                assert edge["callerImplHash"] == p["implementation_hash"]
        for role, args in {
            "read": "fd, count, buf", "write": "fd, buf, fd", "open": "path, mode, flags",
            "openat": "flags, path, dfd, mode", "fcntl": "cmd, fd, arg",
            "lseek": "whence, offset, fd", "stat": "statbuf, filename", "fstat": "statbuf, fd",
            "close": "0",
        }.items():
            row = tables["functions"][pins[role]["implementation_hash"]]
            sig = tables["function_signatures"][row["functionSignatureHash"]]["functionSignatureContent"]
            changed = row["canonicalBody"].split(", ", 1)[0] + ", " + args + ") }"
            assert changed != row["canonicalBody"]
            ops = io.linux_function("syscalls", role, sig, changed)
            fail = io.apply(c, ws, "wrong_" + role, [io.PLAIN, ops[0]], succeeds=False)
            assert fail["code"] in ("InvalidArguments", "ValidationFailed"), fail
        assert c.call("inspect_workspace", dict(workspace_id=ws["workspace_id"]))["revision"] == ws["revision"]
        assert io.build(c, pub, False, inputs)["build_inputs"] == inputs
        print(store, "9 conditional queries and 9 refusals", inputs["generated_source_sha256"], flush=True)


def managed(server, root):
    """Compare fresh conditional stdio evidence without accepting an archived verdict."""
    with frames.graph_session(server, root / "author-managed", "file") as c:
        pubs = transfer.publish(c, True)
        paths = [io.clean_git_package(root / "managed" / p["package_name"], p) for p in pubs]
    historical = old.read(io.REVIEW.with_name("implementation-080-descriptor-transfer.json"))
    previous = None
    for store in ("file", "sqlite"):
        state = root / ("managed-" + store)
        with frames.graph_session(server, state, store) as c:
            for pub, path in zip(pubs, paths):
                item = c.call("import_package", dict(path=str(path)))
                assert item["verification_status"] == "unchecked"
                assert all(item[k] == pub[k] for k in ("version_hash", "imports"))
            table = package_tables(c, "stdlib")
            ws = c.call("open_workspace", dict(package_name="stdlib"))
            queries = transfer.check_transfers(verify(c, ws)["report"]["report"])
            assert transfer.check_transfers(verify(c, ws)["report"]["report"]) == queries
            assert pub["version_hash"] == historical["version"]
            assert pub["imports"] == historical["imports"]
            assert old.digest(table["bindings"]) == historical["bindings"]
            assert old.digest(table["verification_obligations"]) == historical["obligations"]
            assert queries.keys() == historical["implementation_queries"].keys()
            transfer.challenge(c, ws, table)
            built = io.build(c, pub, False)
            current = queries, built["build_inputs"]
            if previous is not None:
                assert current == previous
            previous = current
            print(store, "fresh managed queries", queries,
                  "matches archive", queries == historical["implementation_queries"], flush=True)
            transfer.observe(state, built, True)


if __name__ == "__main__":
    server = Path(sys.argv[1]).resolve(strict=True)
    root = Path(sys.argv[2]).resolve()
    if not __debug__ or root.exists():
        raise SystemExit("requires assertions and a fresh work directory")
    root.mkdir(parents=True)
    file = author(server, root, "file")
    sqlite = author(server, root, "sqlite")
    assert file[2:] == sqlite[2:]
    replay(server, root, "sqlite", file)
    replay(server, root, "file", sqlite)
    managed(server, root)
