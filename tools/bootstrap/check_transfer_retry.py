"""Replay conditional File progress at the selected Linux application profile."""
from copy import deepcopy
import json
import os
import re
import resource
import select
import signal
import subprocess
import sys
import time
from hashlib import sha256
from pathlib import Path

import current_linux_examples as group
from file_read_site import observe_file
from check_lexical_read import scoped_read
from check_linux_loans import check_digest
from check_linux_stdlib_closure import refuse_read_exact
from check_memory_read_exact import ERROR, OUTCOME
from unified_cycle_e2e import verify, publish

io = group.io


def blocked_read(pid, fd, start, count):
    """Synchronize with a real sleeping read. The timeout bounds the harness only."""
    proc = Path("/proc") / str(pid)
    deadline = time.monotonic() + 8
    while time.monotonic() < deadline:
        args = (proc / "syscall").read_text().split()
        if args[0] == "0" and (proc / "stat").read_text().split()[2] == "S":
            assert [int(x, 0) for x in args[1:4]] == [fd, start, count], args
            return
        time.sleep(0.002)
    raise AssertionError("read did not block")


def observe(work, built, level):
    imports = "".join(f"use restored::{built['exports']['stdlib.io.' + name]} as {name};\n"
                      for name in ("stdin", "stdout", "read", "write_all", "close"))
    imports += f"use restored::{{Constant_{ERROR} as Cause, Constant_{OUTCOME} as Outcome}};\n"
    source = imports + Path(__file__).with_name("transfer_retry_witness.rs").read_text()
    exe = io.compile_witness(work, built, f"O{level}", "retry", source)
    events = []
    with subprocess.Popen([exe, "read"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, bufsize=0) as child:
        def line():
            assert select.select([child.stdout], [], [], 10)[0], "reader timed out"
            return child.stdout.readline().decode().strip()
        try:
            fd, base = map(int, line().split())
            assert fd >= 3
            for offset, payload, outcome in [(0, b"ab", "Ok(Bytes(2))"), (2, None, "Err(Interrupted)"),
                                             (2, b"cd", "Ok(Bytes(2))"), (4, b"", "Ok(Eof)")]:
                blocked_read(child.pid, fd, base + offset, 6 - offset)
                if payload is None:
                    os.kill(child.pid, signal.SIGUSR1)
                elif payload:
                    assert child.stdin.write(payload) == 2
                else:
                    child.stdin.close()
                observed = line()
                assert observed == f"{offset} {6-offset} {outcome}", observed
                events.append(observed)
            assert child.wait(timeout=10) == 0
        finally:
            if child.poll() is None:
                child.kill()

    writes = []
    for inject in (False, True):
        trace = work / f"trace-{level}-{inject}"
        output = work / f"out-{level}-{inject}"
        cmd = ["strace", "-qq", "-o", trace, "-e", "trace=write", "-e", "raw=write"]
        with output.open("wb") as out:
            if inject:
                # Deliver a signal on the skipped second write. During its handler
                # raise only this tracee's soft limit so the retry is also short.
                cmd += ["-e", "inject=write:error=EINTR:signal=SIGUSR1:when=2", exe, "inject"]
                with subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=out, stderr=subprocess.PIPE) as t:
                    try:
                        assert select.select([t.stderr], [], [], 10)[0]
                        pid = int.from_bytes(t.stderr.read(4), "little")
                        status = Path(f"/proc/{pid}/status").read_text()
                        assert re.search(rf"^PPid:\s+{t.pid}$", status, re.M)
                        assert Path(f"/proc/{pid}/exe").resolve() == exe
                        assert resource.prlimit(pid, resource.RLIMIT_FSIZE, (4, 4)) == (2, 4)
                        _, errors = t.communicate(b"1", timeout=10)
                        assert t.returncode == 0 and not errors, errors
                    finally:
                        if t.poll() is None:
                            t.stdin.close()
                            t.kill()
            else:
                subprocess.run(cmd + [exe, "write"], stdout=out, timeout=10, check=True)
        # Remove ASLR while checking actual pointer identity across the retry.
        lines = [s for s in trace.read_text().splitlines() if s.startswith("write(")]
        if inject:
            assert re.match(r"write\(0x2, 0x[0-9a-f]+, 0x4\)\s+= 0x4$", lines.pop(2))
        results = [(0, 6, "0x2")]
        if inject:
            results.extend([(2, 4, "-1 EINTR"), (2, 4, "0x2")])
        transferred = 4 if inject else 2
        results.append((transferred, 6 - transferred, "-1 EFBIG"))
        assert len(lines) == len(results) and output.read_bytes() == b"abcdef"[:transferred]
        for i, (line, (offset, count, ret)) in enumerate(zip(lines, results)):
            match = re.match(rf"write\((0x\w+), (0x\w+), (0x\w+)\)\s+= {ret}\b", line)
            assert match and ("INJECTED" in line) == (ret == "-1 EINTR"), line
            args = [int(x, 16) for x in match.groups()]
            if not i:
                fd, base, _ = args
                assert fd >= 3
            assert args == [fd, base + offset, count]
        writes.append(dict(injected_eintr=inject, calls=results, transferred=transferred, cause="Other"))
    return dict(status="unchecked", source=sha256(source.encode()).hexdigest(), read=events, writes=writes)


def proof(premises, steps, goal):
    assert all(0 <= i < len(premises) for i in steps)
    rows = [premises[i] for i in steps]
    assert [sum(x["coefficients"][j] for x in rows) for j in range(3)] == goal["coefficients"]
    assert sum(x["upper"] for x in rows) <= goal["upper"]


def progress(client, ws, fn, evidence):
    site = evidence["site"]
    q = evidence["conditional_progress"]
    check_digest("linux-read-exact-progress/v1", q)
    assert q["site_query"] == site["query_hash"]
    assert q["status"] == "CONDITIONAL_SCALAR_ONLY"
    assert q["interrupted_errno"] == -4 and q["reader_call"] == site["requirement"]
    for key in ("all_return_confinement", "release", "isolation", "errno_contents", "termination"):
        assert q[key] == "unproved"
    body = q["candidate"]["body"]
    assert body["reader"]["reference"] == site["reader"]
    assert body["operands"][1] == dict(exclusive_suffix_parameter=1, start="transferred", index_type="usize")
    assert body["branches"] == [
        {"bytes": "advance_by_count"},
        {"eof_or_empty_request": {"cause": "UnexpectedEof", "transferred": "preserve"}},
        {"interrupted": "retry_without_advance"},
        {"other_error": {"cause": "propagate", "transferred": "preserve"}}]
    for field, count in (("bounds", 11), ("partition", 4)):
        rows = q[field]["obligations"]
        assert len(set(row["name"] for row in rows)) == count == len(rows)
        for row in rows:
            proof(row["premises"], row["steps"], row["conclusion"])
    same = q["no_update"]
    assert same["variables"] == ["length", "cursor", "next_cursor"]
    assert [[*r["coefficients"], r["upper"]] for r in same["premises"]] == [
        [1, 0, 0, 2**64-1], [0, -1, 0, 0], [-1, 1, 0, -1], [0, -1, 1, 0], [0, 1, -1, 0]]
    assert len(same["goals"]) == 6
    for _, steps, goal in same["goals"]:
        proof(same["premises"], steps, goal)
    mutations = []
    for old, new in [("continue", "transferred += 1u64"), ("continue", "transferred = 0u64"),
                     ("transferred as USize", "0 as USize"), ("+= count", "+= 1u64"),
                     ("transferred < length", "transferred <= length"),
                     ("cause , transferred", "cause , transferred : 0u64")]:
        source = fn["canonical_body"]
        assert source.count(old) == 1
        bad = dict(fn, canonical_body=source.replace(old, new))
        rejection = io.apply(client, ws, f"bad-progress-{len(mutations)}", [bad], succeeds=False)
        assert rejection["code"] in ("ValidationFailed", "InvalidArguments") and "verification" not in rejection
        assert rejection["message"] == "File read_exact changed its exclusive suffix, progress update or outcome branches"
        mutations.append([old, new, rejection["message"]])
    caller = evidence["caller_composition"]
    assert caller["status"] == "CONDITIONAL_COMPOSITION" and caller["admitted"] is False, caller
    check_digest("adr060/file-caller/v1", caller)
    check_digest("llmlang-read-exact-return-layout/v1", caller["result_layout"])
    assert caller["frame_query"] == evidence["returning_frame"]["query_hash"]
    assert caller["ownership"]["backedges"] == ["bytes", "interrupted"]
    buffer = caller["buffer"]
    assert not buffer["discharged_at_concrete_entry"] and buffer["site"] == site["query_hash"]
    assert buffer["loan"]["entry_loan"] == dict(buffer_parameter=1, extent_parameter=2,
                                              requires="exclusive_writable_range")
    checks = buffer["geometry"]["queries"]
    for case in ("extent", "retry", "reborrow", "exit"):
        assert checks[case]["result"] == "unsat"
    for case in ("different_allocation", "expired", "aliased", "uninitialized", "off_by_one", "retained"):
        assert checks[case]["result"] == "sat"
    return dict(site=site, frame=evidence["returning_frame"], progress=q, caller=caller, rejected=mutations)


def check_obligations(client, std, raw, checked):
    # Reconcile the immutable rows independently of native exports and status.
    def call(table, caller, callee, required):
        (key, row), = [(key, edge) for key, edge in table["verification_obligations"].items()
                       if edge["kind"] == "call_compatibility" and edge["callerImplHash"] == caller]
        assert row["calleeImplHash"] == callee and row["callerRequiredContractHash"] == required
        return key, row

    local = group.package_tables(client, "stdlib")
    wrappers = group.package_tables(client, "syscalls")
    reader = checked["read"][0]["file_read"]
    primitive = reader["primitive"]
    call(local, std["write_all"]["selected"], std["write"]["selected"], std["write"]["public"])
    for name, premise in (("read", reader["provider_correspondence"]),
                          ("write", checked["write_all"]["source"]["writer_premise"])):
        call(local, std[name]["selected"], raw[name]["selected"], raw[name]["public"])
        key, edge = call(wrappers, raw[name]["selected"], primitive["callee_impl_hash"],
                         primitive["required_contract_hash"])
        assert key == premise["primitive_obligation_hash"]
        assert edge["verificationContextHash"] == premise["verification_context_hash"]


def reject_transfers(client, ws, std):
    table = group.package_tables(client, "stdlib")
    for name in ("read", "write"):
        pin = std[name]
        source = table["functions"][pin["selected"]]["canonicalBody"]
        signature = table["function_signatures"][pin["signature"]]["functionSignatureContent"]
        for index, (old, new) in enumerate([
            ("- 4i64 =>", "- 27i64 =>"),  # EFBIG cannot stand for EINTR
            ("- 4i64 =>", "- 4i64 | - 27i64 =>"),
            ("- 1i64 |", "- 4i64 |"),  # earlier arm shadows EINTR
            (":: Other ,", ":: Interrupted ,"),
            (":: Interrupted ,", ":: Other ,"),
            ("result as U64", "1u64"),
        ]):
            assert source.count(old) == 1
            bad = io.linux_function("stdlib", name, signature, source.replace(old, new))[0]
            bad["provided_contract"] = pin["provided"]
            error = io.apply(client, ws, f"bad-{name}-transfer-{index}", [bad], succeeds=False)
            assert error["code"] in ("ValidationFailed", "InvalidArguments") and "verification" not in error, error
            if index < 5:
                assert "unique EINTR mapping" in error["message"], error
            else:
                assert ("outcome branches" if name == "read" else "transfer") in error["message"], error


def reject_stale(client, pub, inputs, raw, result):
    local = result["lexical"]["check"]["source"]["bindings"]
    for role, other in (("open", "cleanup"), ("reader", "open"), ("cleanup", "reader")):
        current = local[role]
        assert current["implementation"] == result["caller"][role]
        if role != "cleanup":
            row = result["stdlib"]["read" if role == "reader" else "open"]
            assert (row["interface"], row["signature"], row["public"]) == (
                current["interface"], current["signature"], current["contract"])
        stale = deepcopy(inputs)
        entry, = [b for b in stale["bindings"] if b["package_name"] == "stdlib"
                  and b["interface_hash"] == current["interface"]]
        assert entry["impl_hash"] == current["implementation"]
        entry["impl_hash"] = local[other]["implementation"]
        group.search.active.catalog.refuse(client, pub, expected_build_inputs=stale)

    for name, other in (("read", "write"), ("write", "read")):
        stale = deepcopy(inputs)
        edge, = [b for b in stale["bindings"] if b["package_name"] == "syscalls"
                 and b["interface_hash"] == raw[name]["interface"]]
        assert edge["impl_hash"] == raw[name]["selected"]
        edge["impl_hash"] = raw[other]["selected"]
        group.search.active.catalog.refuse(client, pub, expected_build_inputs=stale)


def reject_writers(client, ws, std):
    table = group.package_tables(client, "stdlib")
    loop = std["write_all"]
    source = table["functions"][loop["selected"]]["canonicalBody"]
    signature = table["function_signatures"][loop["signature"]]["functionSignatureContent"]
    controls = []
    for old, replacement in [("continue", "transferred += 1u64"), ("continue", "transferred = 0u64"),
                             ("transferred as USize", "0 as USize"), ("+= count", "+= 1u64"),
                             ("cause , transferred", "cause , transferred : 0u64")]:
        assert source.count(old) == 1, old
        bad = io.linux_function("stdlib", "write_all", signature, source.replace(old, replacement))[0]
        bad["provided_contract"] = loop["provided"]
        rejection = io.apply(client, ws, f"bad-write-{len(controls)}", [bad], succeeds=False)
        assert rejection["message"] == "File write_all changed its writer, shared suffix, progress update or error branches", rejection
        controls.append([old, replacement, rejection["message"]])
    return controls


def selections(client, package, names):
    t = group.package_tables(client, package)
    rows = {}
    for role in names:
        qualified = package + ("." if package == "syscalls" else ".io.") + role
        interface, = [row for row in t["interfaces"].values() if row["name"] == qualified]
        pin, = [b["implHash"] for b in t["bindings"].values() if b["interfaceHash"] == interface["interfaceHash"]]
        row = t["functions"][pin]
        assert row["providedContractHash"] == interface["publicContractHash"]
        assert row["functionSignatureHash"] == interface["functionSignatureHash"]
        rows[role] = dict(interface=interface["interfaceHash"], selected=pin, signature=row["functionSignatureHash"],
                          provided=row["providedContractHash"], public=interface["publicContractHash"])
    return rows


def providers(report, std, raw, q):
    assert report["status"] == "PARTIALLY_VERIFIED"
    for role in ("read", "write", "write_all", "open", "close"):
        assert report[f"file_{role}_native_source"] == "CHECKED_CONDITIONAL"
    rows = report["syscall_checks"]
    assert len(rows) == 2 and {x["kind"] for x in rows} == {"body_conformance", "public_refinement"}
    reader = rows[0]["file_read"]
    for row in rows:
        assert row["file_read"] == reader and row["status"] == "PROVED_UNDER_ASSUMPTION"
        assert row["implementation_hash"] == std["read"]["selected"] == q["site"]["reader"]["impl_hash"]
        assert row["contract_hash"] == std["read"]["public"] == q["site"]["reader"]["required_contract_hash"]
        assert row["predicate"] == "read_writes_prefix(dst)"
        if row["kind"] == "public_refinement":
            assert row["interface_hash"] == std["read"]["interface"]
    kernel = q["frame"]["kernel"]
    assert kernel["provider_query"] == reader["query_hash"]
    assert kernel["call"] == reader["call"] and kernel["primitive"] == reader["primitive"]
    assert reader["outcomes"]["errno"] == "no_success_frame"
    assert reader["query_hash"] == "345b98ff27ba5f7d4968272e6c81f348f778f67444ae90a9b722b36af4207451"
    assert reader["call"]["binding"]["interface"] == dict(
        interface_hash=raw["read"]["interface"], name="syscalls.read",
        version_hash=group.VERSIONS["syscalls"], required_contract_hash=raw["read"]["public"])
    assert reader["call"]["callee_impl_hash"] == raw["read"]["selected"]
    assert reader["primitive"]["callee_impl_hash"] == "7ac885a17a6fdc78e088dda5da3f867d6743fbae03709e9a25adecb8af9dd037"
    assert reader["primitive"]["binding"]["interface"]["version_hash"] == group.VERSIONS["builtin"]
    loop = report["file_write_all"][std["write_all"]["selected"]]
    source = loop["source"]
    assert source["query_hash"] == "aa25feab0502467f41d2073997da483c7444061b1af8b494af670b612b235717"
    assert source["writer"] == dict(impl_hash=std["write"]["selected"], required_contract_hash=std["write"]["public"])
    assert source["termination"] == "unproved" and source["interrupted"] == "retain_transferred"
    assert source["error"] == "return_cause_and_transferred"
    for _, steps, goal in source["iteration"]["certificates"]:
        proof(source["iteration"]["premises"], steps, goal)
    assert loop["native"]["source_query_hash"] == source["query_hash"]
    check_digest("llmlang-file-write-all-rust/v1", loop["native"])
    opened = report["file_open"][std["open"]["selected"]]
    closed = report["file_close"][std["close"]["selected"]]
    descriptor = "1f16d13be3423b745dc8c413725f4d5fdde788346f16605c20f75fb2ea1fb1c7"
    caller = q["caller"]
    assert caller["reader"] == std["read"]["selected"] and caller["open"] == std["open"]["selected"]
    assert caller["close"] == std["close"]["selected"] and caller["open_query"] == opened["query_hash"]
    assert caller["cleanup"] == opened["cleanup"]
    assert caller["close_edge"] == closed["query"]["close"] and caller["descriptor_catalog"] == descriptor
    assert caller["providers"][0][1]["callee_impl_hash"] == raw["openat"]["selected"]
    assert caller["buffer"]["loan"]["transfer"] == reader["provider_correspondence"]["conditional_transfer"]
    assert opened["status"] == closed["status"] == "CHECKED_CONDITIONAL"
    assert closed["query"]["close_catalog"] == descriptor
    assert closed["query"]["close"]["callee_impl_hash"] == raw["close"]["selected"]
    edges = {"read": reader["provider_correspondence"], "write": source["writer_premise"],
             "openat": opened["providers"]["openat"]}
    for name, edge in edges.items():
        assert edge["status"] == "CONDITIONAL"
        assert edge["ordinary_implementation_hash"] == raw[name]["selected"]
        if name == "openat":
            assert edge["catalog_digest"] == descriptor
        else:
            assert edge["catalog_digest"] == "0d395dec669cc85e2b8cad35177340c53a4eb21149cffe29924253d5d04b8652"
            premise = edge["conditional_transfer"]
            assert premise["result"] == dict(errno_range=[-4095, -1], success_cap=0x7ffff000)
            assert premise["requires_writable_buffer"] == (name == "read")
            assert bool(premise["successful_read_frame"]) == (name == "read")
    return dict(read=rows, write_all=loop, open_query=opened["query_hash"], close_query=closed["query_hash"],
                openat=edges["openat"]["query_hash"], close=closed["query"]["close_query"])


def different_process(client, graph, result):
    # A real process sharing the identical stdlib selection and destructor
    # cannot supply process closure for the absent lexical caller.
    name = group.echo.NAME
    tables = {k: group.package_tables(client, k) for k in graph}
    entry, = tables[name]["functions"]
    built = io.build(client, graph[name], False)
    group.check_build(name, built, tables)
    inputs = built["build_inputs"]
    selected = {b["impl_hash"] for b in inputs["bindings"]}
    assert entry in selected and result["caller"]["cleanup"] in selected
    assert not selected.intersection([result["caller"]["open"], result["caller"]["reader"]])
    altered = deepcopy(inputs)
    altered["capability_graph_digest"] = result["lexical"]["interval"]["slices"]["reader"]["graph"]
    assert altered != inputs
    group.search.active.catalog.refuse(client, graph[name], expected_build_inputs=altered)
    return dict(entry=entry, version=inputs["version_hash"], imports=inputs["imports"],
                graph=inputs["capability_graph_digest"], bindings=inputs["bindings"],
                status=built["verification_status"], environment_applied=False)


def replay(server, root, graph, store):
    work = root / store
    result = {}
    with group.session(server, work, store, request_timeout=900) as client:
        group.restore(client, graph)
        ws = client.call("open_workspace", dict(package_name="stdlib"))
        std = selections(client, "stdlib", ["open", "close", "read", "write", "write_all", "stdin", "stdout"])
        raw = selections(client, "syscalls", ["openat", "close", "read", "write"])
        prior = json.loads((group.DRAFT / "reports/implementation-074-bounded-transfer.json").read_bytes())
        for name, row in raw.items():
            edge = prior["edges"]["syscalls." + name]
            assert all(v == edge[k] for k, v in row.items())
        result.update(stdlib=std, syscalls=raw)
        def inspect(fn, evidence):
            result.update(progress(client, ws, fn, evidence))
        refuse_read_exact(client, ws, inspect_progress=inspect)
        result["lexical"] = scoped_read(client, ws, result)
        reject_transfers(client, ws, std)
        result["writer_controls"] = reject_writers(client, ws, std)
        assert client.call("inspect_workspace", dict(workspace_id=ws["workspace_id"]))["revision"] == ws["revision"]
        for _ in range(2):
            report = verify(client, ws)["report"]["report"]
            checked = providers(report, std, raw, result)
            assert checked == result.setdefault("providers", checked)
        check_obligations(client, std, raw, checked)
        for level in (0, 3):
            built = io.build(client, graph["stdlib"], level == 3)
            assert built["verification_status"] == "unchecked"
            for name, row in std.items():
                assert built["exports"]["stdlib.io." + name] == "llmlang_source_" + row["selected"]
            inputs = built["build_inputs"]
            if level == 0:
                reject_stale(client, graph["stdlib"], inputs, raw, result)
            for edge in inputs["resolved_dependencies"]:
                dep = graph[edge["library"]]
                assert edge["version_hash"] == dep["version_hash"] and edge["imports"] == dep["imports"]
            assert all(dict(package_name="syscalls", interface_hash=row["interface"],
                            impl_hash=row["selected"]) in inputs["bindings"] for row in raw.values())
            for row in std.values():
                assert dict(package_name="stdlib", interface_hash=row["interface"],
                            impl_hash=row["selected"]) in inputs["bindings"]
            result[str(level)] = sha256(json.dumps(inputs, sort_keys=True).encode()).hexdigest()
            caller_inputs = {key: inputs[key] for key in ("version_hash", "imports")}
            assert caller_inputs == result["caller"]["provider_inputs"]
            regular = observe_file(work, built, level)
            assert regular == result.setdefault("regular", regular)
            observed = observe(work, built, level)
            assert observed == result.setdefault("linux", observed)
            print(store, level, observed["read"], flush=True)
        result["different_process"] = different_process(client, graph, result)
        committed = publish(client, ws)
        assert committed["version_hash"] == graph["stdlib"]["version_hash"]
        assert committed["imports"] == graph["stdlib"]["imports"]
    with group.session(server, work, store, request_timeout=900) as client:
        reopened = client.call("open_workspace", dict(package_name="stdlib"))
        def compare(fn, evidence):
            assert evidence["returning_frame"] == result["frame"]
            assert evidence["caller_composition"] == result["caller"]
        refuse_read_exact(client, reopened, expected_site=result["site"]["query_hash"], inspect_progress=compare)
        assert scoped_read(client, reopened, result) == result["lexical"]
        assert different_process(client, graph, result) == result["different_process"]
        assert providers(verify(client, reopened)["report"]["report"], std, raw, result) == result["providers"]
    return result


def main(server, root):
    from concurrent.futures import ThreadPoolExecutor
    root.mkdir(parents=True)
    graph = {}
    for name in ("builtin", "syscalls", "stdlib"):
        base = group.PROVIDERS if name == "stdlib" else group.BASE
        pub = dict(group.selected(name), package_path=base / name)
        graph[name] = dict(pub, package_path=io.clean_git_package(root / "git" / name, pub))
    name = group.echo.NAME
    pub = dict(group.selected(name), package_path=group.PROGRAMS / name)
    graph[name] = dict(pub, package_path=io.clean_git_package(root / "git" / name, pub))
    with ThreadPoolExecutor(2) as pool:
        jobs = [pool.submit(replay, server, root, graph, store) for store in ("file", "sqlite")]
        file, sqlite = [j.result() for j in jobs]
    assert file == sqlite
    # Separate model of reported progress, without a physical memory premise.
    model = Path(__file__).with_name("transfer_retry.smt2")
    answers = subprocess.check_output(["z3", model], timeout=15, text=True).split()
    assert answers == "sat unsat unsat sat unsat sat sat sat".split()
    file["arithmetic_cross_check"] = dict(
        sha256=sha256(model.read_bytes()).hexdigest(), answers=answers,
        solver=subprocess.check_output(["z3", "-version"], text=True, timeout=10).strip())
    file["versions"] = {k: v["version_hash"] for k, v in graph.items()}
    data = json.dumps(file, sort_keys=True, indent=2).encode()
    (root / "retry.json").write_bytes(data)
    print(sha256(data).hexdigest())


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("requires assertions")
    main(Path(sys.argv[1]).resolve(strict=True), Path(sys.argv[2]).resolve())
