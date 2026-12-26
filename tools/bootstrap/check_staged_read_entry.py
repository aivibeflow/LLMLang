"""Check a proposed closed File entry through ordinary MCP, without publishing a failed proposal."""
from concurrent.futures import ThreadPoolExecutor
from copy import deepcopy
import json
from pathlib import Path
import subprocess
import sys

from check_transfer_retry import io, group
from check_linux_loans import check_digest
from unified_file_buffer_e2e import retain_open
from unified_cycle_e2e import entry, verify, publish

APP = "scoped_reader"
PLAIN = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
SIGNATURE = 'safe (path: ByteSlice) -> {"result":["Unit",{"struct_impl_hash":"352142371c90d3c8ba641b4865c19352641d95d1e3817189c227a78268f577dd"}]}'
MAIN = '{ match scoped_reader::lexical_read(b"input") { Ok(()) => 0, Err(_) => 1, } }'


def operations():
    source = Path(__file__).with_name("lexical_read.llmlang").read_text()
    body = io.linux_function(APP, "lexical_read", SIGNATURE, source)
    body[0]["provided_contract"] = body[1]["public_contract"] = PLAIN
    root = entry(APP, "main", "() -> ExitStatus", MAIN, PLAIN)
    for index in (0, 2):
        root[index].update(io.TARGET)
    return body + root


def replay(c, ws):
    ops = operations()
    error = io.apply(c, ws, "staged-entry", ops, succeeds=False)
    packet = error["verification"]
    assert error["code"] == "ValidationFailed" and packet["status"] == "STAGED_ENTRY_REFUSED", error
    check_digest("adr060/staged-application/v1", packet)
    assert not any(packet[k] for k in ("admitted", "stored", "environment_applied"))
    assert packet["root"]["selection"] == "main"
    assert packet["startup"]["static_initializers"] == 0
    assert not packet["startup"]["runtime_participants_checked"]
    assert not packet["startup"]["emitted_entry_checked"]
    assert "llmlang_main" in packet["startup"]["hosted_wrapper"]
    assert packet["root"]["candidate_inputs"]["imports"] == {"stdlib:native_package": group.VERSIONS["stdlib"]}
    main, helper = packet["prospective_call"]
    check_digest("adr060/proposed-entry/v1", {**packet["root"], "query_hash": main.removeprefix("proposed:")})
    assert main == packet["site"] and main != helper and helper.startswith("proposed:")
    links = packet["links"]
    assert len(links) == 13 and len(packet["participants"]) == 13
    assert {name for root, name, _ in links if root == helper} == {"stdlib.io.open", "stdlib.io.read"}
    assert len(packet["dependencies"]) == 4
    expected = json.loads((group.DRAFT / "reports/implementation-074-read-interval.json").read_bytes())
    interval = expected["lexical"]["interval"]
    assert packet["environment"] == interval["environment_hash"]
    assert packet["graph"] != expected["different_process"]["graph"]
    assert sorted({tuple(m) for s in interval["slices"].values() for m in s["members"]}) == list(map(tuple, packet["participants"]))
    return packet


def controls(c, ws):
    failures = {}
    for name, idx, key, value in [
        ("wrong_entry", 6, "implementation", io.local("lexical_read")),
        ("stale_entry", 6, "expected_implementation", "0"*64),
        ("wrong_binding", 5, "implementation", io.local("lexical_read")),
        ("wrong_scope", 3, "arch", "aarch64"),
        ("wrong_contract", 4, "public_contract", "0"*64),
        ("unrelated", 3, "canonical_body", "{ return 0; }"),
        ("changed_path", 3, "canonical_body", MAIN.replace("input", "other")),
        ("thread", 3, "canonical_body", MAIN.replace("match", "spawn(); match")),
        ("clone", 3, "canonical_body", MAIN.replace("match", "syscalls::clone(0); match")),
        ("opaque", 3, "canonical_body", MAIN.replace("match", "opaque(); match")),
        ("callback", 3, "canonical_body", MAIN.replace("match", "callback(); match")),
        ("early_close", 0, "canonical_body", "stdlib::io::close(input); continue"),
        ("alias", 0, "canonical_body", "leak(&mut input); continue"),
        ("mode", 0, "canonical_body", "syscalls::fcntl(1, 4, 0); continue"),
        ("wrong_suffix", 0, "canonical_body", "dst[0..]"),
    ]:
        ops = operations()
        if idx == 0:
            old = "dst[transferred as USize..]" if name == "wrong_suffix" else "continue"
            value = ops[0][key].replace(old, value)
        assert value != ops[idx][key]
        ops[idx][key] = value
        result = io.apply(c, ws, "negative-" + name, ops, succeeds=False)
        assert result["verification"]["status"] == "REJECTED", result
        failures[name] = result["verification"]["message"]
    observed = c.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})
    assert observed["revision"] == ws["revision"] and observed["entry_point"] is None
    return failures


def run(server, base, graph, store):
    work = base / store
    with group.session(server, work, store, request_timeout=600) as c:
        group.restore(c, graph)
        ws = io.apply(c, io.create(c, APP), "import", [dict(
            op="put_import", type="native_package", library="stdlib", version=group.VERSIONS["stdlib"])])
        tables = group.package_tables(c, "stdlib")
        creation, = [r for r in tables["constants"].values() if r["name"] == "stdlib.FileCreation"]
        variants = [{"payload": [], **v} for v in creation["canonicalDeclaration"]["enumeration"]["variants"]]
        altered = io.apply(c, ws, "changed-enum", [dict(op="put_enum", id="creation",
                           name=creation["name"], copy_policy="copyable", variants=variants[::-1])], succeeds=False)
        assert altered["code"] in ("InvalidArguments", "ValidationFailed") and "verification" not in altered, altered
        ws, _ = retain_open(c, ws, tables)
        packet = replay(c, ws)
        failures = controls(c, ws)
        failures["changed_enum"] = altered["message"]
        old = deepcopy(ws)
        old["revision"] -= 1
        stale = io.apply(c, old, "wrong-context", operations(), succeeds=False)
        assert "verification" not in stale and "revision" in stale["message"].lower(), stale
        failures["stale_revision"] = stale["code"]
        # A separate executable control must not lend authority to the proposed entry.
        name = "entry_control"
        staged = io.apply(c, io.create(c, name), "control", [
            io.PLAIN, *entry(name, "main", "() -> ExitStatus", "{ return 0i32; }", io.local("plain"))])
        verify(c, staged)
        pub = publish(c, staged)
        path = io.clean_git_package(work / "git-control", pub)
        print(store, packet["query_hash"], len(failures), flush=True)
    with group.session(server, work, store, request_timeout=600) as c:
        assert replay(c, ws) == packet
    with group.session(server, base / (store + "-control"), store, request_timeout=600) as c:
        restored = c.call("import_package", {"path": str(path)})
        assert restored["version_hash"] == pub["version_hash"]
        opened = c.call("open_workspace", {"package_name": name})
        verify(c, opened)
        built = io.build(c, restored, False)
        assert built["verification_status"] == "unchecked"
        inputs = built["build_inputs"]
        assert inputs["capability_graph_digest"] != packet["graph"]
        stale = deepcopy(inputs)
        stale["capability_graph_digest"] = packet["graph"]
        group.search.active.catalog.refuse(c, restored, expected_build_inputs=stale)
        subprocess.run([built["artifact"]], check=True, timeout=10)
        control = dict(version=pub["version_hash"], graph=inputs["capability_graph_digest"], status="unchecked")
    return dict(proposal=packet, refusals=failures, separate_control=control)


def main(server, base):
    base.mkdir(parents=True)
    graph = {}
    for name in ("builtin", "syscalls", "stdlib"):
        root = group.PROVIDERS if name == "stdlib" else group.BASE
        pub = dict(group.selected(name), package_path=root / name)
        graph[name] = dict(pub, package_path=io.clean_git_package(base / "git" / name, pub))
    with ThreadPoolExecutor(2) as pool:
        jobs = [pool.submit(run, server, base, graph, store) for store in ("file", "sqlite")]
        file, sqlite = [j.result() for j in jobs]
    assert file == sqlite
    (base / "entry.json").write_text(json.dumps(file, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("requires assertions")
    main(Path(sys.argv[1]).resolve(strict=True), Path(sys.argv[2]).resolve())
