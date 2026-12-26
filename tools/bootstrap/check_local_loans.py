"""Compare source storage diagnostics through ordinary File and SQLite MCP."""
import argparse
import json
from pathlib import Path

from check_linux_loans import (VERSION, author, check_digest, check_provider, check_review,
                               io, linked_workspace, providers, session, stale_imports)


def cases():
    read = """{let mut buffer = [17u8; 8192usize];
        let part = &mut buffer[1usize..8191usize];
        unsafe { syscalls::read(fd, part, 8190usize) }}"""
    write = """{let buffer = b"hello";
        let part = &buffer[2usize..5usize];
        unsafe { syscalls::write(fd, part, 3usize) }}"""
    path = r"""{let buffer = b"!\xc3\xa9\0abcdefg?";
        let part = &buffer[1usize..11usize];
        unsafe { syscalls::openat(-100i32, loan::padded_c_string(part), 0o2000000i32, 0u16) }}"""
    yield "read", read, 8192, [1, 8191], [
        ("17u8", "256u8"), ("17u8", "unknown"), ("8192usize", "8190usize"),
        ("8190usize", "8191usize"), ("1usize..", "8192usize.."), ("&mut", "&"),
        ("let part", "let other = &buffer[..]; let part"),
        ("unsafe", "drop(buffer); unsafe"), ("unsafe", "save(part); unsafe"),
        ("..8191", "..=8191"), ("fd, part", "fd, buffer"),
    ]
    yield "write", write, 5, [2, 5], [
        ("3usize", "4usize"), ("5usize", "6usize"), ("&buffer", "&mut buffer"),
        ("unsafe", "cancel(); unsafe"), ("unsafe", "buffer[2] = 0u8; unsafe"),
    ]
    yield "openat", path, 12, [1, 11], [
        ("11usize", "10usize"), ("11usize", "4usize"), ("11usize", "13usize"),
        (r"\0", "x"), (r"\xc3", r"\0"), (r"\xa9", r"\xff"),
        (r"\xc3\xa9", ".."), (r"\xc3\xa9", "a/"),
        ("0o2000000i32", "0i32"), ("0u16", "1u16"),
        ("unsafe", "drop(buffer); unsafe"), ("padded_c_string(part)", "padded_c_string(buffer)"),
    ]


def exercise(client):
    ws, tables, verified = linked_workspace(client)
    observed = {}
    for role, source, size, bounds, mutations in cases():
        signature = "safe () -> I64" if role == "openat" else "safe (fd: U32) -> I64"
        fn, _, _ = io.linux_function("libc", role, signature, source)
        error = io.apply(client, ws, role + "-storage", [io.PLAIN, fn], succeeds=False)
        assert error["message"] == "local storage cannot discharge foreign loan evidence", error
        proof = error["verification"]
        review, site = proof["loan_review"], proof["local_storage"]
        check_provider(tables, verified, review, role)
        check_review(review, role)
        assert site["status"] == "CHECKED_LOCAL_STORAGE_ONLY" and site["pending"]
        assert site["review_query"] == review["query_hash"] and site["source"] == source
        check_digest("linux-local-storage/v1", site)
        storage = site["storage"]
        assert storage["initialized_bytes"] == size and storage["range"] == bounds
        assert storage["extent"] == bounds[1] - bounds[0] and storage["uses"] == 1
        assert storage["exclusive"] == (role == "read")
        if role == "openat":
            assert storage["origin"] == dict(nul_index=3, padding=7, utf8_component_bytes=2,
                                             dirfd=-100, flags=0o2000000, mode=0)
        observed[role] = proof
        for i, (old, new) in enumerate(mutations):
            assert old in source
            changed = dict(fn, canonical_body=source.replace(old, new))
            result = io.apply(client, ws, f"{role}-bad-{i}", [io.PLAIN, changed], succeeds=False)
            assert result["code"] == "ValidationFailed" and "verification" not in result, result
        stale_imports(client, ws, role + "-local", [io.PLAIN, fn])
        print(role, site["query_hash"], len(mutations), "mutations and two stale imports")
    # Empty terminal ranges consume no bytes. The pathname limit is measured
    # in bytes before the first NUL, independent of owner length.
    read, write, path = [row[1] for row in cases()]
    create = path.replace("0o2000000i32, 0u16", "0o2000301i32, 0o600u16")
    def entire(n):
        return (read.replace("8192usize", f"{n}usize").replace("1usize..8191usize", f"0usize..{n}usize")
                .replace("8190usize", f"{n}usize"))
    for sequence, (role, source, extent) in enumerate([
        ("read", entire(16384), 16384),
        ("read", entire(16385), None),
        ("openat", create, 10),
        ("openat", create.replace("0o600u16", "0u16"), None),
        ("openat", create.replace("0o600u16", "0o666u16"), None),
        ("openat", create.replace("0o2000301", "0o2000101"), None),
        ("openat", create.replace("-100i32", "0i32"), None),
        ("read", read.replace("1usize..8191usize", "8192usize..8192usize").replace("8190usize", "0usize"), 0),
        ("write", write.replace("2usize..", "5usize..").replace("3usize", "0usize"), 0),
        ("openat", path.replace(r"\xc3\xa9", "a" * 255).replace("11usize", "264usize"), 263),
        ("openat", path.replace(r"\xc3\xa9", "a" * 256).replace("11usize", "265usize"), None),
    ]):
        signature = "safe () -> I64" if role == "openat" else "safe (fd: U32) -> I64"
        fn, _, _ = io.linux_function("libc", role, signature, source)
        key = f"{role}-boundary-{sequence}-{extent}"
        error = io.apply(client, ws, key, [io.PLAIN, fn], succeeds=False)
        if extent is None:
            assert error["code"] == "ValidationFailed" and "verification" not in error, error
            continue
        assert error["message"] == "local storage cannot discharge foreign loan evidence", error
        site = error["verification"]["local_storage"]
        check_digest("linux-local-storage/v1", site)
        assert site["storage"]["extent"] == extent and site["pending"]
        assert site["query_hash"] != observed[role]["local_storage"]["query_hash"]
        if source == create:
            assert site["storage"]["origin"] == dict(nul_index=3, padding=7, utf8_component_bytes=2,
                                                     dirfd=-100, flags=0o2000301, mode=0o600)
        observed[key] = site
    return observed


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("server", "catalog", "work"):
        parser.add_argument(key, type=Path)
    parser.add_argument("--libc", type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires assertions")
    server, catalog, work = args.server.resolve(), args.catalog.resolve(), args.work.resolve()
    if args.libc:
        checkout = args.libc.resolve()
    else:
        with session(server, work / "author") as client:
            providers(client, catalog)
            publication = author(client)
        checkout = io.clean_git_package(work, publication)
    results = {}
    for backend in ("file", "sqlite"):
        with session(server, work / backend, backend) as client:
            providers(client, catalog)
            publication = client.call("import_package", dict(path=str(checkout)))
            assert publication["version_hash"] == VERSION
            results[backend] = exercise(client)
    assert results["file"] == results["sqlite"]
    (work / "storage.json").write_text(json.dumps(results["file"], indent=2, sort_keys=True))
