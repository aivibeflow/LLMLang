"""Replay the admitted stdio transfer and the separate integer-only libc calls."""

import argparse
from pathlib import Path
import subprocess

from check_linux_approved_scalars import (
    PUBLICATIONS,
    callers,
    wrappers,
    check_publication,
    frames,
    io,
    old,
    package_tables,
    verify,
)
from active_linux_file_seek_e2e import SEEK_FROM
from linux_descriptor_conditions import cases

STDIO = "bf5e4bc943b2dd7279a4dd5cb53692ea4c44f3a129e96e04eae39fa7aacb8f23"
IO = "e827c23eea2c12aad0b060fb77ce0e52331ef04db0886ba8633af48b8f4dfe7d"


def publish(c, managed):
    review = old.read(io.REVIEW)
    b = io.author_builtin(c, review["descriptor_catalog"])
    if not managed:
        s = wrappers(c, b)
        return b, s, callers(c, b, s)
    seek = old.read(io.LSEEK_REVIEW)
    s, _ = io.author_syscalls(c, b, review, seek, metadata=old.read(io.METADATA_REVIEW))
    assert s["version_hash"] == IO
    io.author_stdio(c, s, review)
    lib, _, _ = io.author_file_seek(c, seek)
    assert lib["version_hash"] == STDIO
    return b, s, lib


def challenge(c, workspace, table):
    """Challenge the original named sources after warming the exact verification cache."""
    cases = [
        ("stdin", "fcntl (0u32 , 1030u32 , 3u64)", "dup (0u32)"),
        ("stdin", "fcntl (0u32 , 1030u32 , 3u64)", "dup3 (0u32 , 4u32 , 0i32)"),
        ("stdin", "1030u32 , 3u64", "1030u32 , 0u64"),
        ("stdin", "Ok (stream) }", "let stale = stream ; Ok (stream) }"),
        ("close", "let status =", "let alias = & file ; let status ="),
        (
            "close",
            "let status =",
            "let _ = resource :: release (& mut file , | fd | unsafe { syscalls :: close (fd) }) ; let status =",
        ),
        ("close", "let status =", "let stale = file ; let status ="),
    ]
    for i, (name, before, after) in enumerate(cases):
        (interface,) = (k for k, v in table["interfaces"].items() if v["name"] == "stdlib.io." + name)
        (impl,) = (r["implHash"] for r in table["bindings"].values() if r["interfaceHash"] == interface)
        row = table["functions"][impl]
        source = row["canonicalBody"]
        assert source.count(before) == 1, (name, before)
        signature = table["function_signatures"][row["functionSignatureHash"]]["functionSignatureContent"]
        fn = io.linux_function("stdlib", name, signature, source.replace(before, after))[0]
        failure = io.apply(c, workspace, "bad_owner_" + str(i), [io.PLAIN, fn], succeeds=False)
        assert failure["code"] in ("InvalidArguments", "ValidationFailed"), failure
        reasons = [
            "File stdio requires exact syscalls.fcntl duplication",
            "File stdio requires exact syscalls.fcntl duplication",
            "resource acquisition requires the exact descriptor duplication operands",
            "File stdio must acquire once and inspect the resulting descriptor",
        ] + ["named explicit File close changed the release or its error outcomes"] * 3
        assert reasons[i] in failure["message"], failure
    assert (
        c.call("inspect_workspace", {"workspace_id": workspace["workspace_id"]})["revision"]
        == workspace["revision"]
    )


def check_transfers(report, *, syscalls=IO, stdlib=STDIO):
    proofs = report["descriptor_transfers"]
    assert len(proofs) == 3
    seen = set()
    for pin, proof in proofs.items():
        q = proof["query"]
        assert proof["status"] == "CHECKED_CONDITIONAL"
        assert old.digest(["llmlang-stdio-descriptor-transfer/v1", q]) == proof["query_hash"]
        assert q["implementation"] == pin
        fd, cmd, minimum = q["source"]["duplicate_operands"]
        seen.add(fd)
        assert (cmd, minimum) == (1030, 3)
        assert q["fcntl"]["binding"]["interface"]["version_hash"] == syscalls
        assert q["cleanup"]["selection"]["version_hash"] == stdlib
        for key, field in [("owned_close_queries", "file_close"), ("seek_queries", "file_seek")]:
            assert q[key] == {i: p["query_hash"] for i, p in report[field].items()} and len(q[key]) == 1
        assert q["local_frame"] == dict(
            standard_slot_consumed=False,
            unrelated_owner_writes=0,
            description="same_as_standard",
            position="shared_if_seekable",
            close_consumes_on=["success", "errno"],
            retry=False,
        )
        paths = q["paths"]
        assert set(paths) == {
            "duplicate_errno",
            "flags_errno",
            "incompatible_access",
            "returned_then_drop",
            "returned_then_close",
            "seek_then_close",
        }
        for label, p in paths.items():
            issued = label != "duplicate_errno"
            explicit = label.endswith("_close")
            assert p["peer_owner_preserved_until_cleanup"] and p["peer_acquisition"] == 0
            assert p["second_acquisition"] == (1 if issued else None)
            assert p["second_close_attempts"] == int(issued)
            assert p["exclusive_seek"] == (label == "seek_then_close")
            assert p["transferred"] == (explicit or label == "returned_then_drop")
            assert p["second_disposition"] == (
                "explicit_close" if explicit else "cleanup" if issued else "empty"
            )
    assert seen == {0, 1, 2}
    return {key: v["query_hash"] for key, v in proofs.items()}


def check_raw(report):
    for name, missing in [
        ("dup", "fresh_acquisition_from_borrowed_source"),
        ("dup3", "atomic_replacement_with_destination_authority"),
    ]:
        row = PUBLICATIONS["libc"]["operations"][name]
        checks = [r for r in report["syscall_checks"] if r["implementation_hash"] == row["implementation"]]
        assert len(checks) == 2
        conditions = cases(name, checks[0]["errno_adapter"])
        assert len(conditions) == (20 if name == "dup3" else 15)
        for r in checks:
            assert r["status"] == "PROVED_UNDER_ASSUMPTION"
            assert r["descriptor_authority"] == dict(
                status="UNSUPPORTED",
                profile="linux_file_descriptor",
                scalar_query_hash=row["query"],
                missing_relation=missing,
            )
    return {n: PUBLICATIONS["libc"]["operations"][n]["query"] for n in ("dup", "dup3")}


def observe(work, built, managed, level="O0"):
    name = "transfer" if managed else "raw"
    names = ("stdin", "close", "seek") if managed else ("dup", "dup3", "errno_get", "errno_set")
    prefix = "stdlib.io." if managed else "libc."
    imports = "".join(f"use restored::{built['exports'][prefix+n]} as {n};\n" for n in names)
    if managed:
        imports += f"use restored::Constant_{SEEK_FROM} as Origin;\n"
    witness = Path(__file__).with_name("linux_descriptor_" + name + "_witness.rs")
    exe = io.compile_witness(work, built, level, name, imports + witness.read_text())
    if not managed:
        subprocess.run([exe], cwd=work, check=True, timeout=15)
        return
    data = work / "regular"
    data.write_bytes(b"abcdefgh")

    def traced(case, mode, inject=None, access="rb"):
        trace = work / (case + ".log")
        command = ["strace", "-qq", "-o", trace, "-e", "trace=fcntl,close,lseek"]
        if inject:
            command.extend(["-e", "inject=" + inject])
        with data.open(access) as stream:
            subprocess.run(command + [exe, mode], stdin=stream, check=True, timeout=15)
            if mode == "good":
                assert stream.tell() == 7
        lines = trace.read_text().splitlines()
        start = next(i for i, l in enumerate(lines) if l.startswith("fcntl(0, F_DUPFD_CLOEXEC, 3)"))
        assert sum("INJECTED" in l for l in lines) == int(bool(inject))
        return lines[:start], lines[start:]

    initial, lines = traced("live", "good")
    assert len([l for l in lines if l.startswith("close(")]) == 3
    first_close = 1 + sum(l.startswith("close(") for l in initial)
    first_fcntl = 1 + sum(l.startswith("fcntl(") for l in initial)
    for case, mode, inject, access, count in [
        ("no_slot", "error", f"fcntl:error=EMFILE:when={first_fcntl}", "rb", 0),
        ("flags", "error", f"fcntl:error=EIO:when={first_fcntl+1}", "rb", 1),
        ("access", "error", None, "ab", 1),
        ("close", "closed", f"close:error=EINTR:when={first_close}", "rb", 1),
    ]:
        _, lines = traced(case, mode, inject, access)
        closed = [l for l in lines if l.startswith("close(")]
        assert len(closed) == count, lines
        if count:
            slot = int(lines[0].split("=")[1].strip())
            assert slot >= 3 and closed[0].startswith(f"close({slot})"), lines
        if case == "close":
            assert "INJECTED" in closed[0] and "EINTR" in closed[0]


def run(server, work, managed):
    with frames.graph_session(server, work / "author", "file") as c:
        pubs = publish(c, managed)
        paths = [io.clean_git_package(work / p["package_name"], p) for p in pubs]
    identities = []
    for store in ("file", "sqlite"):
        folder = work / store
        with frames.graph_session(server, folder, store) as c:
            for pub, path in zip(pubs, paths):
                imported = c.call("import_package", dict(path=str(path)))
                assert all(imported[k] == pub[k] for k in ("version_hash", "imports"))
            package = pub["package_name"]
            ws = c.call("open_workspace", dict(package_name=package))
            table = package_tables(c, package)
            check = check_transfers if managed else check_raw
            cold = verify(c, ws)["report"]["report"]
            warm = verify(c, ws)
            assert warm["cache_stats"]["generation"]["hits"] > 0
            identities.append(check(cold))
            assert identities[-1] == check(warm["report"]["report"])
            if managed:
                receipt = dict(
                    implementation_queries=identities[-1],
                    version=pub["version_hash"],
                    imports=pub["imports"],
                    bindings=old.digest(table["bindings"]),
                    obligations=old.digest(table["verification_obligations"]),
                )
                assert receipt == old.read(io.REVIEW.with_name("implementation-080-descriptor-transfer.json"))
                challenge(c, ws, table)
            else:
                check_publication(pub, table, cold)
            observe(folder, io.build(c, pub, False), managed)
            print(package, store, identities[-1], flush=True)
    assert identities[0] == identities[1]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("kind", choices=["managed", "raw"])
    args = parser.parse_args()
    if not __debug__ or args.work.exists():
        parser.error("requires assertions and a fresh work directory")
    run(args.server.resolve(), args.work.resolve(), args.kind == "managed")
