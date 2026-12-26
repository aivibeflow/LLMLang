"""Ordinary staging beside an admitted syscall, including actual retained contracts."""
import json
from pathlib import Path
import sys

from check_pipe_pod import abi, ex, exclusive, io, pair, record


def inspect(c, ws, close):
    checked = c.call("verify_workspace", io.scope(ws))["report"]
    assert checked["ok"], str(checked)[:1400]
    report = checked["report"]
    print(report["status"], report.keys(), flush=True)
    edge = report["ordinary_transfers"][close]
    assert edge["status"] == "CONDITIONAL"
    review = json.loads(io.REVIEW.read_text())
    proof = edge["correspondence"]
    assert proof["catalog_digest"] == review["descriptor_catalog"]["digest"]
    assert proof["reviewed_implementation_hash"] == review["descriptors"]["close"]["implementation_hash"]
    return edge["obligation_hash"]


def stage(c, builtin):
    poll = record.definitions()
    poll[2]["name"] = "syscalls.PollFd"
    ws = io.apply(c, io.create(c, "syscalls"), "inputs", [
        *poll, *pair("syscalls"),
        dict(op="put_import", library="builtin", type="native_package", version=builtin["version_hash"]),
        dict(op="put_interface", id="raw", name="builtin.syscall", signature=io.SIGNATURE,
             public_contract=io.local("plain")),
    ])
    ids = ws["identities"].copy()
    ops = [io.PLAIN, *io.linux_function("syscalls", "close", "(fd: U32) -> I64", "{ builtin::syscall(3, fd) }")]
    for name, sig, source in (
        ("clear", *record.forms(ids)["clear"]),
        ("reader", "(place: " + exclusive(ids["pair_frame"]) + ") -> I32", "{ return place.reader; }"),
    ):
        ops.append(io.linux_function("syscalls", name, sig, source)[0])
    ws = io.apply(c, ws, "ordinary", ops)
    ids.update(ws["identities"])
    return ws, ids


def negative(c, ws, ids):
    for role, slot, signature, source, guard, message in (
        ("pipe2", "pair_frame", "flags: I32", "{ builtin::syscall(293, place, flags) }",
         "flags == 524288", "protected ordered pair acquisition"),
        ("poll", "frame", "count: U32, timeout: I32", "{ builtin::syscall(7, place, count, timeout) }",
         "count == 1 and timeout == 10", "live protected reader"),
    ):
        sig = "(place: " + exclusive(ids[slot]) + ", " + signature + ") -> I64"
        for guarded in (False, True):
            contract = dict(io.PLAIN, rules=[dict(kind="requires", predicate=guard)]) if guarded else io.PLAIN
            ops = [contract, *io.linux_function("syscalls", role, sig, source)]
            err = ex.refusal(c, ws, role + str(guarded), ops)
            assert message in err["message"] and "process-wide restart exclusion" in err["message"], err
            assert "verification" not in err


def exercise(binary, work):
    work.mkdir(parents=True)
    builtin = abi.graph_at(work)["builtin"]
    results = []
    for store in ("file", "sqlite"):
        with ex.session(binary, work / store, store) as c:
            ex.group.restore(c, {"builtin": builtin})
            abi.primitive(ex.package_tables(c, "builtin"))
            ws, ids = stage(c, builtin)
            before = inspect(c, ws, ids["close"])
            negative(c, ws, ids)
            pub = io.publish(c, ws)
            tables = c.call("inspect_spg", dict(package_name="syscalls", mode="raw"))["tables"]
            assert set(tables["functions"]) == {ids[k] for k in ("reader", "clear", "close")}
            assert tables["verification_obligations"][before]["calleeImplHash"] == abi.PIN
            path = io.clean_git_package(work / ("git-" + store), pub)
        with ex.session(binary, work / ("fresh-" + store), store) as c:
            ex.group.restore(c, {"builtin": builtin, "syscalls": dict(pub, package_path=path)})
            assert c.call("inspect_spg", dict(package_name="syscalls", mode="raw"))["tables"] == tables
            reopened = c.call("open_workspace", dict(package_name="syscalls"))
            assert inspect(c, reopened, ids["close"]) == before
            negative(c, reopened, ids)
            print(store, pub["version_hash"], ids["close"], before)
            results.append((pub["version_hash"], ids, before))
    assert results[0] == results[1]


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("requires assertions")
    exercise(Path(sys.argv[1]).resolve(strict=True), Path(sys.argv[2]).resolve())
