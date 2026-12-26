"""Check a proposed closed File entry through ordinary MCP, without publishing a failed proposal."""
from concurrent.futures import ThreadPoolExecutor
from copy import deepcopy
import json
from pathlib import Path
import subprocess
import sys

import check_scoped_path as conversion
from check_transfer_retry import io, group
from check_lexical_read import LEXICAL_READ_SOURCE
from check_linux_loans import check_digest
from unified_file_buffer_e2e import retain_open
from unified_size_spelling_e2e import apply, digest
from unified_sum_calls_e2e import CHAIN, FORWARD, LEAF, form
from unified_cycle_e2e import entry, verify, publish

APP = "scoped_reader"
PLAIN = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
SIGNATURE = 'safe (path: ByteSlice) -> {"result":["Unit",{"struct_impl_hash":"352142371c90d3c8ba641b4865c19352641d95d1e3817189c227a78268f577dd"}]}'
MAIN = '{ match scoped_reader::lexical_read(b"input") { Ok(()) => 0, Err(_) => 1, } }'


def operations():
    source = LEXICAL_READ_SOURCE
    body = io.linux_function(APP, "lexical_read", SIGNATURE, source)
    body[0]["provided_contract"] = body[1]["public_contract"] = PLAIN
    root = entry(APP, "main", "() -> ExitStatus", MAIN, PLAIN)
    for index in (0, 2):
        root[index].update(io.TARGET)
    return body + root


def replay(c, ws):
    ops = operations()
    error = io.apply(c, ws, "staged-entry", ops, succeeds=False)
    assert "verification" in error, error
    packet = error["verification"]
    assert error["code"] == "ValidationFailed" and packet["status"] == "STAGED_ENTRY_REFUSED", error
    check_digest("adr060/staged-application/v4", packet)
    assert not any(packet[k] for k in ("admitted", "stored", "environment_applied"))
    assert packet["root"]["entry_point"] == packet["site"]
    assert packet["startup"]["static_initializers"] == 0
    assert not packet["startup"]["runtime_participants_checked"]
    assert packet["startup"]["emitted_entry_checked"]
    assert "llmlang_main" in packet["startup"]["hosted_wrapper"]
    assert packet["root"]["candidate_inputs"]["imports"] == {"stdlib:native_package": group.VERSIONS["stdlib"]}
    main, helper = packet["direct_call"]
    assert main == packet["site"] and main != helper
    rows = packet["root"]["functions"]
    assert set(rows) == {main, helper}
    for pin, row in rows.items():
        assert row["body_hash"] == digest("llmlang-semantic-ast/v1", row["canonical_body"])
        assert row["provided_contract_hash"] == PLAIN
        assert row["arch"] == "x86_64" and row["os"] == "linux"
        fields = {k: row[k] for k in ("arch", "os", "body_hash", "function_signature_hash", "provided_contract_hash")}
        assert pin == row["impl_hash"] == digest("llmlang-implementation/v2", fields)
    bindings = packet["root"]["bindings"]
    assert len(bindings) == 2 and {b["impl_hash"] for b in bindings.values()} == set(rows)
    call = rows[main]["canonical_body"]["body"]["scrutinee"]
    assert call["reference"] == dict(impl_hash=helper, required_contract_hash=PLAIN)
    assert call["arguments"] == [{"ByteSlice": list(b"input")}]
    assert rows[helper]["named_text"]["scalar_signature"] == SIGNATURE
    assert all(word in rows[helper]["named_text"]["text"] for word in ("storage", "input", "transferred"))
    assert packet["cleanup"][:2] == [APP, helper]
    assert packet["cleanup"][2]["qualified_interface"] == "stdlib.File.dispose"
    pending = packet["unchecked_obligations"]
    assert len(pending) == 3
    for key, row in pending.items():
        assert set(row) == {"kind", "caller_impl_hash", "callee_impl_hash", "caller_required_contract_hash",
                            "verification_context_hash", "obligation_hash"}
        assert row["kind"] == "call_compatibility" and row["obligation_hash"] == key
        record = dict(row)
        record["query_hash"] = record.pop("obligation_hash")
        check_digest("llmlang-verification-obligation/v1", record)
    calls = packet["resolved_calls"]
    assert calls[main] == [dict(callee_impl_hash=helper, required_contract_hash=PLAIN, binding=None)]
    assert len(calls[helper]) == 2
    for edge in calls[helper]:
        binding = edge["binding"]
        assert binding["interface"]["version_hash"] == group.VERSIONS["stdlib"]
        assert binding["interface"]["required_contract_hash"] == edge["required_contract_hash"]
        assert (binding["binding_arch"], binding["binding_os"]) == ("x86_64", "linux")
    assert {(r["caller_impl_hash"], r["callee_impl_hash"], r["caller_required_contract_hash"]) for r in pending.values()} == {
        (caller, c["callee_impl_hash"], c["required_contract_hash"]) for caller, edges in calls.items() for c in edges}
    links = packet["links"]
    assert len(links) == 13 and len(packet["participants"]) == 15
    assert {name for root, name, _ in links if root == helper} == {"stdlib.io.open", "stdlib.io.read"}
    assert len(packet["dependencies"]) == 4
    expected = json.loads((group.DRAFT / "reports/implementation-074-read-interval.json").read_bytes())
    interval = expected["lexical"]["interval"]
    assert packet["environment"] == interval["environment_hash"]
    assert packet["graph"] != expected["different_process"]["graph"]
    members = {tuple(m) for s in interval["slices"].values() for m in s["members"]}
    assert sorted(members | {(APP, main), (APP, helper)}) == list(map(tuple, packet["participants"]))
    assert packet["cleanup"][3] == interval["slices"]["cleanup"]["root"]
    lowering = packet["startup"]["lowering"]
    proof = lowering["compatibility"]
    assert proof["verification_runs"] == 0
    check_digest("adr060/private-reflexivity/v1", dict(**proof["edges"], query_hash=proof["digest"]))
    assert set(proof["edges"]) == {"local", "read", "open"}
    assert {v["obligation"] for v in proof["edges"].values()} == set(pending)
    # Reconstruct all three contexts from the real unchanged workspace
    # and emitted caller requirements. Check that nothing was persisted.
    raw = c.call("inspect_spg", dict(workspace_id=ws["workspace_id"], mode="raw"))
    for table in ("functions", "verification_runs", "verification_obligations"):
        assert not raw["tables"][table]
    manifest = raw["manifest"]
    for name, edge in proof["edges"].items():
        row = pending[edge["obligation"]]
        assert edge["provided"] == edge["required"] == row["caller_required_contract_hash"]
        assert edge["context"] == row["verification_context_hash"]
        assert edge["precondition"] == "empty" and edge["refinement"] == "identical_exact_contract"
        ctx = {k: manifest[k] for k in ("language_version", "language_component_registry_digest")}
        ctx.update(caller_provided_contract_hash=PLAIN, callee_provided_contract_hash=edge["provided"])
        callee = row["callee_impl_hash"]
        selected, = [b for b in calls[row["caller_impl_hash"]] if b["callee_impl_hash"] == callee]
        if selected["binding"]:
            ctx["binding"] = selected["binding"]
        else:
            ctx["dependencies"] = {}
        check_digest("llmlang-verification-context/v1", dict(**ctx, query_hash=edge["context"]))
        stale = deepcopy(ctx)
        if "binding" in stale:
            stale["binding"]["provider_inputs_hash"] = "0"*64
        else:
            stale["callee_provided_contract_hash"] = "0"*64
        try:
            check_digest("llmlang-verification-context/v1", dict(**stale, query_hash=edge["context"]))
        except AssertionError:
            pass
        else:
            raise AssertionError("stale context was reused")
        if name == "read":
            rule, = edge["rules"]
            assert rule["kind"] == "ensures" and rule["predicate"] == "read_writes_prefix(dst)"
        else:
            assert edge["rules"] == []
    emitted = lowering["source"]
    participants = emitted["participants"]
    conversion.check(lowering["path"], main, links, participants)
    assert set(participants) == {id for _, id in packet["participants"]}
    assert participants[main]["calls"] == [helper]
    emitted_links = {(a, b) for a, row in participants.items() for b in row["calls"]}
    assert len(emitted_links) == 17 and {(a, b) for a, _, b in links} <= emitted_links
    assert emitted["application"]["main"] == packet["startup"]["hosted_wrapper"]
    assert emitted["disposal"]["drop"] == packet["cleanup"][3]
    assert "release (acquired)" in emitted["disposal"]["release"]
    assert not emitted["runtime"]["verified"] and len(emitted["runtime"]["included_units"]) == 6
    assert lowering["abi"]["scope"] == ["x86_64", "linux"]
    check_digest("llmlang-read-exact-return-layout/v1", lowering["abi"])
    return packet


def spelling(c, ws, packet):
    ops = operations()
    ops[0]["canonical_body"] = ops[0]["canonical_body"].replace("storage", "scratch").replace("input", "handle")
    ops[3]["canonical_body"] = MAIN.replace("match ", "match   ")
    other = io.apply(c, ws, "renamed", ops, succeeds=False)["verification"]
    check_digest("adr060/staged-application/v4", other)
    assert other["direct_call"] == packet["direct_call"]
    assert other["startup"]["lowering"] == packet["startup"]["lowering"]
    assert other["unchecked_obligations"] == packet["unchecked_obligations"]
    main, helper = packet["direct_call"]
    original = packet["root"]["functions"]
    after = other["root"]["functions"]
    assert original[main] == after[main]
    text = after[helper]["named_text"]["text"]
    assert "scratch" in text and "handle" in text and "storage" not in text and "input" not in text
    assert after[helper]["canonical_body"] == original[helper]["canonical_body"]
    assert other["query_hash"] != packet["query_hash"]
    assert not other["stored"] and not other["environment_applied"]
    return other["query_hash"]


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
        assert "verification" not in result and result.get("code"), result
        failures[name] = result["message"]
    for name, old, new in [
        ("short_skip", "+= count", "+= 6"),
        ("uninitialized", "[0u8; 6]", "uninit()"),
        ("shadow", "storage", "input"),
        ("escape", "Ok(())", "Ok(input)"),
        ("wrong_prefix", "cause, transferred }", "cause, transferred: 0u64 }"),
        ("reset_retry", "continue", "{ transferred = 0; continue; }"),
    ]:
        ops = operations()
        text = ops[0]["canonical_body"]
        assert old in text
        ops[0]["canonical_body"] = text.replace(old, new)
        result = io.apply(c, ws, name, ops, succeeds=False)
        assert "verification" not in result and result.get("code"), result
        failures[name] = result["message"]
    partial = io.apply(c, ws, "no-entry", operations()[:3], succeeds=False)
    assert "verification" not in partial
    failures["partial"] = partial["message"]
    observed = c.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})
    assert observed["revision"] == ws["revision"] and observed["entry_point"] is None
    return failures


def owned_control(c, work):
    # A supported Result body with two owned buffers, two early exits and
    # a local scalar call. It never borrows the private File projection.
    name = "owned_control"
    leaf = apply(c, io.create(c, name), "leaf", form(name, "keep", LEAF, "{ return x; }", "x", "result"))
    body = FORWARD.replace("supply::keep", "owned_control::keep")
    ops = form(name, "forward", CHAIN, body, "fallback", "fallback")
    wrong = deepcopy(ops)
    wrong[1]["canonical_body"] = body.replace("b?;", "let again = first; b?;")
    assert apply(c, leaf, "reuse", wrong, succeeds=False)["code"] == "ValidationFailed"
    edit = apply(c, leaf, "owned", ops)
    check = verify(c, edit)["report"]["report"]
    assert check["status"] == "VERIFIED"
    call, = check["calls"]
    assert call["caller_impl_hash"] == edit["identities"]["forward"]
    assert call["callee_impl_hash"] == leaf["identities"]["keep"]
    pub = publish(c, edit)
    path = io.clean_git_package(work / "git-owned", pub)
    return path, dict(version=pub["version_hash"], caller=call["caller_impl_hash"], callee=call["callee_impl_hash"],
                      status=check["status"], source=check["boogie_source_sha256"])


def published_history(c):
    tables = c.call("inspect_spg", {"package_name": "stdlib", "include_record_graph": True})["tables"]
    return tables["verification_runs"], tables["verification_obligations"]


def check_constructor_replay(authored, restored, prior, runs, obligations):
    # Authoring generates the witness. The clean import must independently
    # recheck the very same certificate from this committed package.
    expected = deepcopy(authored)
    body, = (r for r in expected["checks"] if r["kind"] == "body_conformance")
    assert body["certificate_evidence"]["source"] == "generated"
    assert "verification_run_reuse" not in body and body["solver_check"] is False
    assert body["certificate_evidence"]["query_digest"] == body["history_query_digest"]
    # A source edit clears history. Derive the new witness independently
    # of the reuse receipt, even when older contexts share certificate bytes.
    run_id, = (key for key in runs.keys() - prior
               if runs[key].get("certificate") == body["checked_certificate"])
    run = runs[run_id]
    assert run["runId"] == run_id
    subject = obligations[run["obligationHash"]]
    assert subject["obligationHash"] == run["obligationHash"]
    assert subject["kind"] == body["kind"] and subject["callerImplHash"] == body["implementation_hash"]
    assert run["status"] == "VERIFIED" and run["certificate"] == body["checked_certificate"]
    body["certificate_evidence"]["source"] = "replayed"
    body["verification_run_reuse"] = dict(
        source="package", run_id=run["runId"], obligation_hash=run["obligationHash"],
        certificate_rechecked=True, solver_check_avoided=True,
    )
    assert restored == expected


def run(server, base, graph, store):
    work = base / store
    with group.session(server, work, store, request_timeout=600) as c:
        group.restore(c, graph)
        owned_path, owned = owned_control(c, work)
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
        renamed = spelling(c, ws, packet)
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
        prepared = packet["startup"]["lowering"]["path"]
        prior = set(published_history(c)[0])
        clean, checked = conversion.author(c, work, prepared)
        runs, obligations = published_history(c)
        print(store, packet["query_hash"], len(failures), flush=True)
    with group.session(server, work, store, request_timeout=600) as c:
        assert replay(c, ws) == packet
    with group.session(server, base / (store + "-control"), store, request_timeout=600) as c:
        restored_graph = dict(graph, stdlib=dict(graph["stdlib"], package_path=clean))
        group.restore(c, restored_graph)
        opened = c.call("open_workspace", {"package_name": "stdlib"})
        assert published_history(c) == (runs, obligations)
        restored_checks = conversion.verify_constructor(c, opened, prepared)
        check_constructor_replay(checked, restored_checks, prior, runs, obligations)
        checked["version"] = group.VERSIONS["stdlib"]
        checked["native"] = {str(level): conversion.observe(c, work / f"path-O{level}", level,
                                                           restored_graph, prepared) for level in (0, 3)}
        small = c.call("import_package", {"path": str(owned_path)})
        assert small["version_hash"] == owned["version"]
        local = c.call("open_workspace", {"package_name": "owned_control"})
        report = verify(c, local)["report"]["report"]
        assert report["status"] == "VERIFIED" and report["boogie_source_sha256"] == owned["source"]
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
    return dict(proposal=packet, constructor=checked, owned_control=owned, renamed=renamed, refusals=failures, separate_control=control)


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
    conversion.summarize(file["constructor"])
    (base / "entry.json").write_text(json.dumps(file, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("requires assertions")
    main(Path(sys.argv[1]).resolve(strict=True), Path(sys.argv[2]).resolve())
