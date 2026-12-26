"""Check the closed private pipe comparison. No proposed syscall is published."""
from concurrent.futures import ThreadPoolExecutor
from copy import deepcopy
import json
from pathlib import Path
import sys

import check_application_abi as abi
from check_application_abi import ex, guard, io

DOMAIN = "llmlang-pipe-lowering/v1"


def approved_lowering():
    # Keep the historical pre-decision receipt immutable. Only the reviewed
    # assumptions and explicit independent gates change in the current query.
    q = deepcopy(guard.packet("074-pipe-lowering")["lowering"]["query"])
    assert q["dispatch_result_effects_approved"] is False
    q.update(dispatch_result_effects_approved=True, selected_dispatch_providers=[],
             dispatch_preconditions_established=False, conditional_dispatch=dict(
                 status="ASSUMED", scope="ADR-059/0006", kernel="adc218676eef25575469234709c2d87185ca223a",
                 abi="native-x86_64-linux-LP64", noninterposed_final_return_only=True,
                 errno=[-4095, -1], error_output="discard", requires_exclusive_table_and_loans=True,
                 requires_process_restart_exclusion=True,
                 pipe2=dict(number=293, flags=524288, pair="initialized-I32x2",
                            zero=["fresh_blocking_cloexec_reader", "fresh_blocking_cloexec_writer"],
                            errno_installs=[], effects=["allocate_descriptor", "create_pipe", "modify_user_buffer"]),
                 poll=dict(number=7, nfds=1, fd="live_reader", events=1, revents_in=0, timeouts_ms=[10, 1000],
                           zero="zero_revents", one="nonzero_revents", ownership_change=False,
                           effects=["modify_user_buffer", "suspend_calling_thread"])))
    return dict(query=q, query_hash=abi.digest([DOMAIN, q]))


def outcomes(c):
    # Observations only, never an issuer. One means both attempts were due
    # and the application failed, two means success, zero means no cleanup.
    return guard.prove(
        c, "pipe_outcomes",
        "(status: I64, initial: I64, written: I64, ready: I64, input: Bool, received: I64, "
        "value: I32, output_close: I64, input_close: I64) -> I32",
        "{ if status != 0i64 { return 0i32; } if initial != 0i64 || written != 1i64 || ready != 1i64 "
        "|| input == false || received != 1i64 || value != 120i32 { return 1i32; } "
        "if output_close != 0i64 || input_close != 0i64 { return 1i32; } return 2i32; }",
        "(result == 0 or result == 1 or result == 2) and ((result == 0) == (status != 0)) and "
        "((result == 2) == (status == 0 and initial == 0 and written == 1 and ready == 1 and input "
        "and received == 1 and value == 120 and output_close == 0 and input_close == 0))",
        [(name + " !=", name + " ==") for name in ("status", "initial", "written", "ready", "received",
                                                  "value", "output_close", "input_close")]
        + [("input == false", "input == true")])


def replay(server, work, graph, store):
    record = {}
    prior = guard.packet("074-application-abi")
    with ex.session(server, work / store, store, request_timeout=600) as c:
        ex.group.restore(c, graph)
        tables = {name: ex.package_tables(c, name) for name in graph}
        assert abi.primitive(tables["builtin"]) == prior["primitive"]
        current = guard.inventory(tables["syscalls"])["current"]

        def probe(client, ws, ops, body, old, result):
            assert "pipe_lowering" not in old
            item = result["pipe_lowering"]
            assert "query" in item, item
            q = item["query"]
            assert abi.matches(item, q, DOMAIN)
            assert q["status"] == "PRIVATE_COMPARISON" and q["target"] == ["x86_64", "linux"]
            assert q["caller_source_hash"] != old["linux_frame"]["source_hash"] and body != ops[0]["canonical_body"]
            assert q["caller_source_hash"] == prior["pipe"]["memory"]["query"]["source_hash"]
            assert q["memory_query"] == prior["pipe"]["memory"]["query_hash"]
            assert q["ownership"] == result["descriptor_ownership"] and q["ownership"]["conditional_paths"] == 21
            assert q["requirements"]["version"] == prior["current"]
            assert q["primitive"] == prior["primitive"]["edge"]
            assert q["explicit_syscalls_in_comparison"] == [0, 1, 3, 7, 293]
            assert q["kernel_memory"] == "ASSUMED"
            assert item == approved_lowering()
            assert not any(q[k] for k in ("process_restart_exclusion_checked", "dispatch_preconditions_established",
                                          "native_binary_verified", "application_admitted"))
            native = q["native_source"]
            # The comparison tail occupies a single line. Only remove
            # the two line breaks and indentation around the same exact call.
            expected_plans = []
            for name in ("pipe2", "poll"):
                previous = prior["candidates"][name]["plan"]
                start, call, end = previous["source"].splitlines()
                assert start == "{" and end == "}" and call.startswith("    ")
                expected_plans.append(dict(previous, source="{ " + call[4:] + " }"))
            assert native["wrappers"] == expected_plans
            assert len(set(native["selected_body_checks"])) == 3
            for name in ("read", "write", "close"):
                role = "syscalls." + name
                expected = current[name]
                req = q["requirements"][role]
                assert req["required_interface_hash"] == expected["interface"]
                assert req["required_contract_hash"] == expected["public"]
                assert req["function_signature_hash"] == expected["signature"]
                assert q["selected"][role]["implementation"] == expected["implementation"]
            for field in ("conditional_dispatch", "primitive", "memory_query", "ownership", "selected", "native_source", "requirements"):
                changed = deepcopy(item)
                changed["query"][field] = None
                changed["query_hash"] = abi.digest([DOMAIN, changed["query"]])
                assert not abi.matches(changed, q, DOMAIN)
            proposal = deepcopy(ops)
            proposal[0]["canonical_body"] = body
            for i, name in enumerate(("read", "write", "close")):
                missing = io.create(c, "pipe_missing_" + name)
                declarations = [io.PLAIN, dict(op="put_import", library="syscalls", type="native_package",
                                                version=prior["current"])]
                for other in ("read", "write", "close"):
                    if other == name:
                        continue
                    signature = tables["syscalls"]["function_signatures"][current[other]["signature"]]
                    declarations.append(dict(op="put_interface", id=other, name="syscalls." + other,
                                             public_contract=io.local("plain"),
                                             signature=signature["functionSignatureContent"]))
                missing = io.apply(c, missing, "pins", declarations)
                failure = ex.refusal(c, missing, "missing" + str(i), proposal)
                assert failure["verification"]["pipe_lowering"]["status"] == "REJECTED"
            changed = io.apply(c, ws, "stale", [dict(op="put_import", library="syscalls",
                                                     type="native_package", version="0"*64)], succeeds=False)
            assert changed["code"] == "MissingDependency"
            assert ex.refusal(c, ws, "again", proposal)["verification"]["pipe_lowering"] == item
            record["lowering"] = item

        frame = abi.memory(c, tables, probe)
        assert json.loads(json.dumps(frame)) == prior["pipe"]
        record["outcomes"] = outcomes(c)
        assert "lowering" in record
    return record


def main(server, work):
    work.mkdir(parents=True)
    graph = abi.graph_at(work)
    with ThreadPoolExecutor(max_workers=2) as pool:
        results = [pool.submit(replay, server, work, graph, store) for store in ("file", "sqlite")]
        a, b = [job.result() for job in results]
    assert a == b
    (work / "lowering.json").write_text(json.dumps(a, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("requires assertions")
    main(Path(sys.argv[1]).resolve(strict=True), Path(sys.argv[2]).resolve())
