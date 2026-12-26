"""Closed private freestanding root and current selected syscall edges through MCP."""
from concurrent.futures import ThreadPoolExecutor
from copy import deepcopy
import json
from pathlib import Path
import sys

import check_application_abi as abi
from check_pipe_lowering import approved_lowering
from check_application_abi import ex, guard, io

DOMAIN = "llmlang-pipe-root/v1"


def replay(server, work, graph, store):
    prior = approved_lowering()
    record = {}
    pending = []
    with ex.session(server, work / store, store, request_timeout=600) as c:
        ex.group.restore(c, graph)
        tables = {name: ex.package_tables(c, name) for name in graph}

        def probe(client, ws, ops, body, old, result):
            assert "pipe_root" not in old
            assert result["pipe_lowering"] == prior
            proposal = deepcopy(ops)
            proposal[0]["canonical_body"] = body
            root = result["pipe_root"]
            assert "query" in root, root
            q = root["query"]
            assert abi.matches(root, q, DOMAIN)
            assert q["status"] == "PRIVATE_ROOT_COMPARISON"
            assert q["entry"]["operations_hash"] == abi.digest(["llmlang-pipe-request/v1", proposal])
            assert q["entry"]["role"] == "0006-syscall-pipe-poll.main"
            assert q["entry"]["target"] == ["x86_64", "linux"]
            assert q["lowering"] == prior["query_hash"]
            assert q["unit"] == prior["query"]["native_source"]["comparison_hash"]
            start = Path(__file__).resolve().parents[2] / "draft/src/server/native_start.rs"
            assert q["startup"] == abi.digest(["llmlang-pipe-start/v1", start.read_text()])
            assert q["private_entry"] == "_start" and q["explicit_syscalls"] == [0, 1, 3, 7, 13, 231, 293]
            assert q["explicit_restart_excluded_in_private_source"] and not q["selected_issuers"]
            assert q["missing_typed_providers"] == ["pipe2", "poll"]
            assert not any(q[k] for k in ("deployed_process_checked", "process_environment_checked",
                                          "application_admitted", "native_binary_verified", "kernel_issuance_checked"))
            assert set(q["selected"]) == set(prior["query"]["selected"])
            for number, role in ((0, "syscalls.read"), (1, "syscalls.write"), (3, "syscalls.close")):
                edge = q["selected"][role]
                row = tables["syscalls"]["verification_obligations"][edge["obligation"]]
                assert row["kind"] == "call_compatibility" and edge["number"] == number
                assert row["calleeImplHash"] == edge["primitive"] == abi.PIN
                assert row["callerImplHash"] == edge["implementation"] == prior["query"]["selected"][role]["implementation"]
                assert len(edge["conditional_query"]) == 64
            for field in ("entry", "lowering", "selected", "unit", "startup", "explicit_syscalls", "missing_typed_providers"):
                damaged = deepcopy(root)
                damaged["query"][field] = None
                damaged["query_hash"] = abi.digest([DOMAIN, damaged["query"]])
                assert not abi.matches(damaged, q, DOMAIN)

            def denied(label, candidate, current=ws):
                failure = ex.refusal(client, current, label, candidate)
                diag = failure.get("verification", {})
                assert diag.get("pipe_root", {}).get("status") == "REJECTED", diag.get("pipe_root")
                assert diag["pipe_lowering"] == prior

            denied("no-root", proposal[:-1])
            denied("no-binding", proposal[:2] + proposal[3:])
            for i, (index, change) in enumerate((
                (1, dict(name="other.main")), (1, dict(signature="() -> I64")),
                (1, dict(public_contract="0" * 64)), (2, dict(arch="aarch64")),
                (2, dict(implementation=io.local("entry"))), (3, dict(implementation=None)),
                (3, dict(expected_implementation="0" * 64)), (3, dict(implementation=io.local("entry"))),
            )):
                wrong = deepcopy(proposal)
                wrong[index].update(change)
                denied("misbound-" + str(i), wrong)
            helper = dict(proposal[0], id="after", signature="() -> I64",
                          canonical_body="{ builtin::syscall(219) }")
            direct = ex.refusal(client, ws, "extra-restart", [*proposal, helper])
            assert "missing qualified package interface" in direct["message"]
            assert "pipe_root" not in direct.get("verification", {})
            denied("extra-helper", [*proposal, dict(helper, canonical_body="{ return 1i64; }")])

            def stale_workspace():
                changed = io.apply(client, ws, "extra-body", [dict(helper, canonical_body="{ return 1i64; }")])
                stale = io.apply(client, ws, "stale-root", proposal, succeeds=False)
                assert stale["code"] == "StaleRevision" and "verification" not in stale
                denied("existing-body", proposal, changed)
            pending.append(stale_workspace)
            record["root"] = root

        frame = abi.memory(c, tables, probe)
        pending.pop()()
        assert json.loads(json.dumps(frame)) == guard.packet("074-application-abi")["pipe"]
        assert "root" in record
    return record


def main(server, work):
    work.mkdir(parents=True)
    graph = abi.graph_at(work)
    with ThreadPoolExecutor(max_workers=2) as pool:
        jobs = [pool.submit(replay, server, work, graph, store) for store in ("file", "sqlite")]
        a, b = [job.result() for job in jobs]
    assert a == b
    (work / "root.json").write_text(json.dumps(a, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("requires assertions")
    main(Path(sys.argv[1]).resolve(strict=True), Path(sys.argv[2]).resolve())
