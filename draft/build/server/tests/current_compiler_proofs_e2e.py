"""Replay the maintained compiler proof subjects without rebuilding a compiler."""

import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path

from bootstrap_current_unified_boundary_e2e import (
    archived_function_rows,
    check_link_selection,
    check_source_identities,
)
from bootstrap_package_entry_e2e import check_members
from bootstrap_stock_launcher_process_e2e import COMPILER, session
from current_compiler_catalog_e2e import CURRENT, DEPENDENCIES, FIXTURE, PROVIDERS, VERSIONS
from current_compiler_selfbuild import call_graph, digest
from unified_cycle_e2e import verify
from unified_duplicates_e2e import create
from unified_first_block_e2e import open_workspace, package_tables
from unified_size_spelling_e2e import apply, public_function

EMPTY = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
LINKED = {
    "main": "ordinary_compiler_launcher",
    "run_frame": "ordinary_run_frame",
    "project_helper": "ordinary_project_helper",
    "render_reserved": "ordinary_reserved_renderer",
    "validator": "ordinary_frame_validator",
}


def layout(report, rows):
    (check,) = [v for v in report["sequence_checks"] if v["kind"] == "checked_frame_layout"]
    assert check["status"] == "VERIFIED" and check["contract_hash"] == EMPTY
    assert check["implementation_hash"] == rows["layout"]["implementation"]
    facts = check["source_facts"]
    for role in ("layout", "stride", "signed_read"):
        assert facts[role]["body_hash"] == rows[role]["body"]
    assert check["providers"] == [
        dict(binding=None, callee_impl_hash=rows[n]["implementation"], required_contract_hash=EMPTY)
        for n in ("stride", "signed_read")
    ]
    assert facts["layout"]["success_implies_exact_length"]
    stride = facts["stride"]
    assert not stride["arithmetic_can_fail"]
    assert [stride[k] for k in ("index_min", "index_max", "base", "stride", "result_max")] == [
        0,
        255,
        4,
        5,
        1279,
    ]
    reader = facts["signed_read"]
    assert [
        reader[k] for k in ("invalid_result", "invalid_input_reads", "valid_input_reads", "input_writes")
    ] == [-1, 0, 1, 0]
    return facts


def isolated(server, work, table, rows):
    # No validator, launcher, imports or linked output can supply these facts.
    name = "leafcheck"
    plain = dict(op="put_contract", id="plain", rules=[])
    with session(server, work / "leaves") as client:
        ws = create(client, name)
        for role in ("stride", "signed_read", "layout"):
            pin = rows[role]["implementation"]
            row = table["functions"][pin]
            sig = table["function_signatures"][row["functionSignatureHash"]]["functionSignatureContent"]
            src = row["canonicalBody"]
            if role == "layout":
                for old, diagnostic in (
                    (rows["stride"]["implementation"], "checked stride"),
                    (EMPTY, "checked stride"),
                    (rows["signed_read"]["implementation"], "signed byte call"),
                ):
                    bad = src.replace(old, "0" * 64)
                    error = apply(
                        client,
                        ws,
                        "negative" + old[:4],
                        [plain, *public_function(name, role, sig, bad)],
                        succeeds=False,
                    )
                    assert error["code"] == "ValidationFailed" and diagnostic in error["message"]
            ws = apply(client, ws, role, [plain, *public_function(name, role, sig, src)])
            assert ws["identities"][role] == pin
        cold = verify(client, ws)
        warm = verify(client, ws)
        assert cold["cache_stats"]["direct_z3_checks_started"] == 1
        assert warm["cache_stats"]["direct_z3_checks_started"] == 0
        assert warm["cache_stats"]["verdicts"]["hits"] == 1
        facts = layout(cold["report"]["report"], rows)
        assert layout(warm["report"]["report"], rows) == facts
        return facts


def identity(*fields):
    return digest(json.dumps(fields, sort_keys=True, separators=(",", ":")).encode())


def call_id(inputs, caller, call, tables, stored):
    callee = call["callee_impl_hash"]
    provided = tables[call["owner"]]["functions"][callee]["providedContractHash"]
    context = dict(
        language_version=inputs["language_version"],
        language_component_registry_digest=inputs["language_component_registry_digest"],
        caller_provided_contract_hash=EMPTY,
        callee_provided_contract_hash=provided,
    )
    if call["binding"] is not None:
        context["binding"] = call["binding"]
    else:
        # This edition stores native package imports separately. Direct
        # compatibility rows here are local, with no legacy dependencies.
        assert call["owner"] == COMPILER
        context["dependencies"] = {}
    context_hash = identity("llmlang-verification-context/v1", context)
    assert context_hash == stored["verificationContextHash"]
    return identity(
        "llmlang-verification-obligation/v1",
        dict(
            kind="call_compatibility",
            caller_impl_hash=caller,
            callee_impl_hash=callee,
            caller_required_contract_hash=call["required_contract_hash"],
            verification_context_hash=context_hash,
        ),
    )


def ledger(build, tables, reply, expected, facts):
    table = tables[COMPILER]
    rows = expected["rows"]
    entry = build["bootstrap_package_entry"]
    inputs = build["build_inputs"]
    assert build["verification_status"] == "unchecked" and build["target"] == "linux-x86_64"
    assert build["version_hash"] == expected["version"] == reply["publication_projection"]["version_hash"]
    assert build["imports"] == expected["imports"]
    assert inputs["generated_source_sha256"] == expected["seed"] and not inputs["optimize"]
    linux = reply["publication_projection"]["build_closures"]["targets"]["x86_64-linux"]
    assert linux["available"] and not linux["package_pin_errors"]
    assert linux["package_pins"] == {
        COMPILER + "[candidate]": {"stdlib": VERSIONS["stdlib"]},
        "stdlib[unified:stdlib]": {k: VERSIONS[k] for k in ("builtin", "syscalls")},
        "syscalls[unified:syscalls]": {"builtin": VERSIONS["builtin"]},
    }
    check_link_selection(inputs, entry["bundle"], tables)
    wire = archived_function_rows(CURRENT)
    check_source_identities(table, inputs, wire)
    check_members(table, wire, entry["members"])
    graph = call_graph(entry["members"], inputs["bindings"])
    assert set(table["functions"]) == set(reply["publication_projection"]["projection"]["implementations"])
    assert not any(x["contractHash"] == EMPTY for x in table["contract_rules"].values())
    assert len(table["bindings"]) == len(rows) == 35
    for binding in table["bindings"].values():
        interface = table["interfaces"][binding["interfaceHash"]]
        role = interface["name"].removeprefix(COMPILER + ".")
        selected = rows[role]
        assert (
            binding["versionHash"] == expected["version"]
            and binding["implHash"] == selected["implementation"]
        )
        assert selected["contract"] == interface["publicContractHash"] == EMPTY
        assert selected["body"] == table["functions"][binding["implHash"]]["bodyHash"]
        assert selected["named"] == digest(wire[binding["implHash"]][-1].encode())

    report = reply["report"]["report"]
    assert reply["report"]["ok"] and report["status"] == "PARTIALLY_VERIFIED" and not report["checks"]
    assert set(report["no_behavioral_obligations"]) == {
        row["implementation"] for role, row in rows.items() if role not in LINKED and role != "layout"
    }
    assert layout(report, rows) == facts
    assert len(reply["run_ids"]) == 3
    runs = defaultdict(list)
    for run_id, run in table["verification_runs"].items():
        assert (
            run_id
            == run["runId"]
            == identity(
                "llmlang-verification-run/v2",
                run["obligationHash"],
                run["status"],
                run["toolchainDigest"],
                run["checkedAt"],
            )
        )
        runs[run["obligationHash"]].append(run)
    subjects = {}
    for key, o in table["verification_obligations"].items():
        assert key == o["obligationHash"] and o["kind"] == "call_compatibility"
        subjects[o["callerImplHash"], o["calleeImplHash"], o["callerRequiredContractHash"]] = key
    assert len(subjects) == len(table["verification_obligations"]) == 62
    assert len(runs) == 3 and all(len(v) == 2 for v in runs.values())
    assert set(runs) <= set(subjects.values())
    assert len(table["verification_runs"]) == 6
    external = {
        b["implHash"]: tables["stdlib"]["interfaces"][b["interfaceHash"]]["name"]
        for b in tables["stdlib"]["bindings"].values()
    }
    missing = Counter()
    outcomes = {}
    members = {}
    for role, row in rows.items():
        pin = row["implementation"]
        record = dict(implementation=pin, proof="no_behavioral_obligations", calls=[])
        if role in LINKED:
            section = LINKED[role]
            proof = report[section][pin]
            assert proof["status"] == "CHECKED_LINKED_RUST"
            assert proof["digest"] == build[section][pin]["digest"]
            assert proof["subject"]["body_hash"] == row["body"]
            record.update(proof=proof["status"], linked_digest=proof["digest"])
            subject = proof["subject"]
            if role == "main":
                assert digest(json.dumps(build[section][pin], sort_keys=True).encode()) == expected["launcher"]
                assert subject["receive"]["status"] == "CHECKED_CONDITIONAL"
                limits = subject["receive"]["limit_certificates"]
                assert limits and all(x["induction"]["termination"] == "unproved" for x in limits)
            if role == "run_frame":
                assert subject["ownership"]["premises"]["outer_error_unwind_termination"] == "unproved"
                assert subject["providers"]["transfer_outcomes"]["write_all"]["termination"] == "unproved"
            if role == "render_reserved":
                capacity = subject["source_capacity"]
                assert capacity["status"] == "CHECKED_SOURCE_CAPACITY"
                checks = capacity["append"]["proof"]["implementation_proof"]["checks"]
                assert [x["status"] for x in checks] == ["VERIFIED", "VERIFIED"]
            if role in ("run_frame", "project_helper"):
                (check,) = proof["output_spans"]["checks"]
                assert check["status"] == "VERIFIED"
                record["span_query"] = check["query_hash"]
        if role == "layout":
            record["proof"] = "checked_frame_layout"
        for call in graph[COMPILER + "." + role]:
            callee = call["callee_impl_hash"]
            contract = call["required_contract_hash"]
            key = subjects.pop((pin, callee, contract), None)
            if key is not None:
                assert key == call_id(inputs, pin, call, tables, table["verification_obligations"][key])
            edge = dict(call, obligation=key)
            if key is None:
                assert call["owner"] == "stdlib"
                missing[external[callee]] += 1
                if external[callee] == "stdlib.append_bytes":
                    assert role == "render_reserved"
            elif key in runs:
                statuses = {v["status"] for v in runs[key]}
                (status,) = statuses
                outcomes[role] = (external[callee], status)
                edge["history"] = sorted(runs[key], key=lambda x: x["runId"])
            else:
                assert contract == EMPTY
            record["calls"].append(edge)
        members[role] = record
    assert not subjects
    assert missing == {"stdlib.to_vec": 16, "stdlib.extend_from_slice": 13, "stdlib.append_bytes": 1}
    assert outcomes == {
        "project_helper": ("stdlib.append_bytes", "VERIFIED"),
        "main": ("stdlib.io.read", "PROVED_UNDER_ASSUMPTION"),
        "run_frame": ("stdlib.io.read", "PROVED_UNDER_ASSUMPTION"),
    }
    (primitive,) = report["primitive_boundaries"]
    assert primitive["primitive"] == "builtin__syscall" and primitive["status"] == "ASSUMED"
    for section, provider, status in (
        ("sequence_checks", "stdlib.append_bytes", "VERIFIED"),
        ("syscall_checks", "stdlib.io.read", "PROVED_UNDER_ASSUMPTION"),
    ):
        checks = [c for c in report[section] if c["kind"] in ("call_refinement", "body_conformance")]
        assert all(external[c["implementation_hash"]] == provider and c["status"] == status for c in checks)
        assert {c.get("caller_impl_hash") for c in checks} == {None} | {
            rows[n]["implementation"] for n, (target, _) in outcomes.items() if target == provider
        }
    return dict(
        version=expected["version"],
        imports=expected["imports"],
        status=report["status"],
        native=build["verification_status"],
        members=members,
        source_facts=facts,
        assumed=primitive["primitive_contract_hash"],
    )


def check(server, build, work):
    expected = json.loads(FIXTURE.read_bytes())
    tables = {}
    with session(server, work / "state", request_timeout=2400) as client:
        for name in (*DEPENDENCIES, COMPILER):
            path = CURRENT if name == COMPILER else PROVIDERS / name
            pub = client.call("import_package", dict(path=str(path)))
            assert pub["version_hash"] == (expected["version"] if name == COMPILER else VERSIONS[name])
            tables[name] = package_tables(client, name)
        ws = open_workspace(client, COMPILER)
        replies = [verify(client, ws) for _ in range(2)]
    facts = isolated(server, work, tables[COMPILER], expected["rows"])
    save(work, build, tables, replies, expected, facts)


def save(work, build, tables, replies, expected, facts):
    records = [ledger(build, tables, r, expected, facts) for r in replies]
    assert records[0] == records[1]
    assert (
        digest(json.dumps(records[0], sort_keys=True).encode())
        == "0c09727910b4b7c6cac5a5d62786b3e3e704abc262803be5720668000f390e30"
    )
    for r in replies:
        stats = r["cache_stats"]
        assert stats["direct_z3_checks_started"] == 0 and stats["verdicts"]["hits"] > 0
        assert stats["verification_runs"]["package_rows"] == 0
    (work / "proofs.json").write_text(
        json.dumps(dict(**records[0], cache=[r["cache_stats"] for r in replies]), sort_keys=True, indent=2)
        + "\n"
    )
    print("35 selected members, 92 linked calls, 62 stored obligations, 6 historical runs")


def main():
    if not __debug__:
        raise RuntimeError("enable assertions")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("build", type=Path, help="build.json from the maintained File O0 catalog check")
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    work = args.output.resolve()
    work.mkdir(parents=True)
    check(args.server.resolve(strict=True), json.loads(args.build.read_bytes()), work)


if __name__ == "__main__":
    main()
