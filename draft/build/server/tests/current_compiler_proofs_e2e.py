"""Replay the maintained compiler proof subjects without rebuilding a compiler."""

import argparse
from collections import Counter, defaultdict
from contextlib import contextmanager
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
from current_compiler_emission import EMISSION, emission_checks, native_emission
from current_compiler_parser import PARSER, native_parser, parser_checks, parser_replay
from current_compiler_selfbuild import call_graph, digest
from mcp_e2e import TestSession, connect_http
from mcp_test_daemon import daemon
from unified_cycle_e2e import publish, verify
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


FRAME = ("capacity", "stride", "signed_read", "layout")


def frame_checks(report, rows, table):
    result = {}
    for role in FRAME:
        kind = "checked_frame_" + role
        (check,) = [c for c in report["sequence_checks"] if c["kind"] == kind]
        pin = rows[role]["implementation"]
        assert check["status"] == "VERIFIED" and check["implementation_hash"] == pin
        assert check["contract_hash"] == EMPTY and check["body_hash"] == rows[role]["body"]
        assert len(check["query_digest"]) == 64
        if role != "layout":
            assert check["function_signature_hash"] == table["functions"][pin]["functionSignatureHash"]
            assert check["source_facts"]["body_hash"] == check["body_hash"]
        result[role] = {k: v for k, v in check.items() if k not in ("solver", "solver_check")}
    # The isolated leaves and selected package have different obligations.
    # Compare the entire checked certificate, wire and query across both,
    # and check provenance in the original reply before comparing facts.
    proof = result["layout"]
    evidence = dict(proof["certificate_evidence"])
    hit = proof.pop("verification_run_reuse", None)
    (item,) = [c for c in report["sequence_checks"] if c["kind"] == "checked_frame_layout"]
    if item["solver_check"]:
        assert hit is None
        assert evidence.pop("source") == "generated"
    elif hit is None:
        # A changed workspace can replay the wire without a history hit.
        assert evidence.pop("source") == "replayed"
    else:
        assert evidence.pop("source") == "replayed"
        assert hit["source"] in ("local", "package")
        assert hit["certificate_rechecked"] and hit["solver_check_avoided"]
    proof["certificate_evidence"] = evidence
    assert len({c["query_digest"] for c in result.values()}) == 4
    capacity = result["capacity"]["source_facts"]
    assert capacity == dict(
        body_hash=rows["capacity"]["body"],
        lower_argument=0,
        upper_argument=1,
        accepted_result=1,
        rejected_result=0,
        arithmetic_can_fail=False,
        relation="lower_less_or_equal_upper",
    )
    assert (
        result["layout"]["result_rule"] == "returns 1 iff 1 <= count <= 256 and length == 4 + 5*count, else 0"
    )
    for role in ("stride", "signed_read"):
        assert result[role]["source_facts"] == result["layout"]["source_facts"][role]
    return result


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


def isolated(server, work, table, rows, backend="file"):
    # No validator, launcher, imports or linked output can supply these facts.
    name = "leafcheck"
    plain = dict(op="put_contract", id="plain", rules=[])
    directory = work / ("leaves-" + backend)
    with session(server, directory, backend) as client:
        ws = create(client, name)
        for role in FRAME:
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
        assert cold["cache_stats"]["direct_z3_checks_started"] == 4
        assert warm["cache_stats"]["direct_z3_checks_started"] == 0
        assert warm["cache_stats"]["verdicts"] == dict(hits=3, misses=0)
        history = warm["cache_stats"]["verification_runs"]
        assert history["local_rows"] == history["certificates_rechecked"] == 1
        assert history["package_rows"] == 0 and history["solver_checks_avoided"] == 1
        facts = layout(cold["report"]["report"], rows)
        assert layout(warm["report"]["report"], rows) == facts
        checks = frame_checks(cold["report"]["report"], rows, table)
        assert checks == frame_checks(warm["report"]["report"], rows, table)
        assert cold["report"]["report"]["no_behavioral_obligations"] == []
        pub = publish(client, ws)
    with session(server, directory, backend) as client:
        ws = open_workspace(client, name)
        assert frame_checks(verify(client, ws)["report"]["report"], rows, table) == checks
        assert {b["versionHash"] for b in package_tables(client, name)["bindings"].values()} == {
            pub["version_hash"]
        }
        for role, before, after, diagnostic in (
            ("signed_read", "index >=", "index >", "strict length bound"),
            ("layout", "1279_i32", "1280_i32", "exact checked frame offset"),
        ):
            row = table["functions"][rows[role]["implementation"]]
            sig = table["function_signatures"][row["functionSignatureHash"]]["functionSignatureContent"]
            body = row["canonicalBody"].replace(before, after)
            assert body != row["canonicalBody"]
            error = apply(
                client,
                ws,
                "negative" + role,
                [plain, *public_function(name, "changed_" + role, sig, body)],
                succeeds=False,
            )
            assert error["code"] == "ValidationFailed" and diagnostic in error["message"]
        # Valid scalar mutants stay unproved even with the four genuine
        # verdicts warm. No name, signature or empty contract authorizes them.
        mutated = set()
        for role, before, after in [
            ("capacity", "capacity < length", "length < capacity"),
            ("stride", "255_i32", "254_i32"),
        ]:
            row = table["functions"][rows[role]["implementation"]]
            sig = table["function_signatures"][row["functionSignatureHash"]]["functionSignatureContent"]
            body = row["canonicalBody"].replace(before, after)
            assert body != row["canonicalBody"]
            key = "changed_" + role
            ws = apply(client, ws, key, [plain, *public_function(name, key, sig, body)])
            mutated.add(ws["identities"][key])
        report = verify(client, ws)["report"]["report"]
        assert set(report["no_behavioral_obligations"]) == mutated and len(mutated) == 2
        assert frame_checks(report, rows, table) == checks
    return dict(layout=facts, checks=checks)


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
        row["implementation"]
        for role, row in rows.items()
        if role not in LINKED and role not in FRAME and role not in PARSER and role not in EMISSION
    }
    emission = emission_checks(report, rows, table)
    assert layout(report, rows) == facts["layout"]
    assert frame_checks(report, rows, table) == facts["checks"]
    assert parser_checks(report, rows, table) == facts["parser"]
    assert len(reply["run_ids"]) == 4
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
    # The layout theorem is a local body proof. It does not supply an
    # extra call edge, nor can a matching remote provider replace it.
    (layout_proof,) = [c for c in report["sequence_checks"] if c["kind"] == "checked_frame_layout"]
    hit = layout_proof["verification_run_reuse"]
    assert hit["source"] == "package" and hit["certificate_rechecked"] and hit["solver_check_avoided"]
    layout_key = hit["obligation_hash"]
    (run,) = runs.pop(layout_key)
    assert run["runId"] == hit["run_id"] and run["status"] == "VERIFIED"
    assert run["certificate"] == layout_proof["checked_certificate"]
    assert run["certificate"]["format"] == "llmlang-frame-offsets/v1"
    receipt = layout_proof["certificate_evidence"]
    assert receipt["source"] == "replayed"
    assert receipt["wire_digest"] == "f09036c3f46a280bbf317dca948e2f8f7bb5092946c100a02709d515fa9a6e31"
    assert receipt["query_digest"] == layout_proof["history_query_digest"]
    subjects = {}
    for key, o in table["verification_obligations"].items():
        if key == layout_key:
            assert o["obligationHash"] == key and o["kind"] == "body_conformance"
            assert o["callerImplHash"] == rows["layout"]["implementation"]
            continue
        assert key == o["obligationHash"] and o["kind"] == "call_compatibility"
        subjects[o["callerImplHash"], o["calleeImplHash"], o["callerRequiredContractHash"]] = key
    assert len(subjects) == 62 and len(table["verification_obligations"]) == 63
    assert len(runs) == 3 and all(len(v) == 3 for v in runs.values())
    assert set(runs) <= set(subjects.values())
    assert len(table["verification_runs"]) == 10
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
        if role in FRAME:
            record["proof"] = facts["checks"][role]["kind"]
            record["query_digest"] = facts["checks"][role]["query_digest"]
        if role in PARSER or role in EMISSION:
            local = emission[role] if role in EMISSION else facts["parser"][role]
            record.update(
                proof=local["kind"],
                scope=local["scope"],
                relation=local["relation"],
                query_digest=local["query_digest"],
            )
            if role in PARSER:
                assert {
                    (x["callee_impl_hash"], x["required_contract_hash"]) for x in graph[COMPILER + "." + role]
                } == {(x["callee_impl_hash"], x["required_contract_hash"]) for x in local["providers"]}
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
    for target, expected_callers in {
        **{k: {v} if v else set() for k, v in EMISSION.items()},
        "field_end": {"command_dispatch", "command_full", "guard_dispatch", "project_call", "row_projector"},
        "scan": {
            "binary",
            "call_operands",
            "emit_join",
            "emit_offset",
            "emit_read",
            "emit_validator",
            "operand_guard",
            "operator",
            "quoted_pin",
            "read_decimal",
        },
        "quoted_pin": {"call_operands", "emit_join", "emit_validator"},
        "operator": {"binary", "call_operands"},
        "read_decimal": {"emit_offset", "emit_read"},
        "binary": {"project_call"},
        "call_operands": {"project_call"},
        "operand_guard": {"row_projector"},
        "layout": {"validator"},
        "capacity": {"validator"},
        "stride": {"layout", "validator"},
        "signed_read": {"layout", "validator"},
    }.items():
        consumers = set()
        for role, member in members.items():
            for edge in member["calls"]:
                if edge["callee_impl_hash"] == rows[target]["implementation"]:
                    assert edge["required_contract_hash"] == EMPTY and edge["obligation"]
                    consumers.add(role)
        assert consumers == expected_callers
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
    # A provider certificate is valid only for the chosen append body and
    # its current query. It displaces local receipts, even after corruption.
    (append,) = [c for c in report["sequence_checks"] if c["kind"] == "body_conformance"]
    reuse = append["verification_run_reuse"]
    assert reuse["provider"] == "stdlib" and reuse["source"] == "package"
    assert reuse["certificate_rechecked"] and reuse["solver_check_avoided"] and not append["solver_check"]
    run = tables["stdlib"]["verification_runs"][reuse["run_id"]]
    assert run["obligationHash"] == reuse["obligation_hash"]
    obligation = tables["stdlib"]["verification_obligations"][run["obligationHash"]]
    assert obligation["kind"] == append["kind"] and obligation["callerImplHash"] == append["implementation_hash"]
    assert run["certificate"] == append["checked_certificate"]
    assert append["certificate_evidence"]["source"] == "replayed"
    assert append["certificate_evidence"]["query_digest"] == append["history_query_digest"] == (
        "0564c2d5ea55615a4c6d8867550386d088423abc5ad67861c116af88efaba627"
    )
    return dict(
        version=expected["version"],
        imports=expected["imports"],
        status=report["status"],
        native=build["verification_status"],
        members=members,
        source_facts=dict(**facts["layout"], capacity=facts["checks"]["capacity"]["source_facts"]),
        layout_certificate=dict(obligation=layout_key, run=hit["run_id"], receipt=receipt),
        layout_result=facts["checks"]["layout"]["result_rule"],
        assumed=primitive["primitive_contract_hash"],
    )


@contextmanager
def compiler_session(server, state, backend):
    # Restoring the full typed compiler graph can exceed the small-fixture startup timeout.
    with daemon(
        server, "--state-dir", state, "--state-store", backend, startup_timeout=240, shutdown_timeout=60
    ) as (url, token):
        with connect_http(url, token=token, timeout=2400) as connection:
            yield TestSession(connection, state)


def current_replay(server, state, backend, expected):
    tables = {}
    replies = []
    prior = set(state.glob("proof-cache/*"))
    for index in range(2):
        with compiler_session(server, state, backend) as client:
            if not index:
                for name in (*DEPENDENCIES, COMPILER):
                    path = CURRENT if name == COMPILER else PROVIDERS / name
                    pub = client.call("import_package", dict(path=str(path)))
                    assert pub["version_hash"] == (
                        expected["version"] if name == COMPILER else VERSIONS[name]
                    )
                    tables[name] = package_tables(client, name)
            ws = open_workspace(client, COMPILER)
            replies.append(verify(client, ws))
    return tables, replies, prior


def misplaced(server, state, backend, prior):
    # Include both the four import receipts and the 25 workspace receipts.
    files = sorted(set((state / "proof-cache").iterdir()) - prior)
    assert len(files) == 4 + 1 + len(PARSER) + len(EMISSION)
    values = [f.read_bytes() for f in files]
    assert len(set(values)) == len(files)
    for path, wrong in zip(files, values[1:] + values[:1], strict=True):
        path.write_bytes(wrong)
    with compiler_session(server, state, backend) as client:
        return verify(client, open_workspace(client, COMPILER))


def check(server, build, work):
    expected = json.loads(FIXTURE.read_bytes())
    tables, replies, prior = current_replay(server, work / "state", "file", expected)
    facts = isolated(server, work, tables[COMPILER], expected["rows"])
    assert isolated(server, work, tables[COMPILER], expected["rows"], "sqlite") == facts
    facts["parser"] = parser_replay(server, work, "file", expected["rows"], tables[COMPILER])
    assert parser_replay(server, work, "sqlite", expected["rows"], tables[COMPILER]) == facts["parser"]
    record = save(work, build, tables, replies, expected, facts)
    other = work / "sqlite"
    other.mkdir()
    sql, warm, old = current_replay(server, other / "state", "sqlite", expected)
    assert save(other, build, sql, warm, expected, facts) == record
    for name, root, selection, keys in [("file", work, tables, prior), ("sqlite", other, sql, old)]:
        recovered = misplaced(server, root / "state", name, keys)
        assert ledger(build, selection, recovered, expected, facts) == record
        check_recovery(recovered)


def check_recovery(reply):
    stats = reply["cache_stats"]
    solved = {
        c.get("role", c["kind"]) for c in reply["report"]["report"]["sequence_checks"] if c["solver_check"]
    }
    assert solved == {*PARSER, *EMISSION, *("checked_frame_" + role for role in FRAME if role != "layout")}
    assert stats["direct_z3_checks_started"] == 29
    assert stats["verdicts"] == dict(hits=2, misses=29)
    assert stats["verification_runs"]["package_rows"] == stats["verification_runs"]["certificates_rechecked"] == 2
    assert stats["verification_runs"]["lookups"] == dict(hits=23, misses=0)


def save(work, build, tables, replies, expected, facts):
    records = [ledger(build, tables, r, expected, facts) for r in replies]
    assert records[0] == records[1]
    assert (
        digest(json.dumps(records[0], sort_keys=True).encode())
        == "d7e87fe7b0d5941236cca229df812414e5b3042c1b2d28ab2b4f5e27a8f84cd7"
    )
    for i, reply in enumerate(replies):
        check_solver_work(reply, i == 0)
    (work / "proofs.json").write_text(
        json.dumps(dict(**records[0], cache=[r["cache_stats"] for r in replies]), sort_keys=True, indent=2)
        + "\n"
    )
    print("35 selected members, 92 linked calls, 63 stored obligations, 10 historical runs")

    return records[0]


def check_solver_work(r, fresh):
    stats = r["cache_stats"]
    solved = {c.get("role", c["kind"]) for c in r["report"]["report"]["sequence_checks"] if c["solver_check"]}
    assert solved == ({"checked_frame_capacity", *PARSER, *EMISSION} if fresh else set())
    assert stats["direct_z3_checks_started"] == len(solved)
    assert stats["verdicts"] == dict(hits=31 - len(solved), misses=len(solved))
    assert stats["verification_runs"]["package_rows"] == stats["verification_runs"]["certificates_rechecked"] == 2
    assert stats["verification_runs"]["lookups"] == dict(hits=23, misses=0)


def native_frame(work, owned):
    """Compare the already checked emission with a record-count oracle."""
    from bootstrap_callable_body_e2e import ERROR_ABI, build
    from current_compiler_selfbuild import FIXTURE as SELFBUILD, run

    receipt = json.loads(SELFBUILD.read_bytes())
    selection = json.loads(FIXTURE.read_bytes())
    rust = owned.read_bytes()
    assert digest(rust) == receipt["owned"] == selection["emitted"]
    parts = []
    symbols = {}
    for role in FRAME:
        symbol = "llmlang_source_" + selection["rows"][role]["implementation"]
        start = rust.index(("pub fn " + symbol).encode())
        end = rust.index(b"pub fn llmlang_source_", start + 1)
        part = rust[start:end]
        assert digest(part) == receipt["members"][COMPILER + "." + role]
        parts.append(part)
        symbols[role] = symbol
    driver = """
fn main() {{
    let values=[i32::MIN,-1,0,1,255,256,i32::MAX];
    for x in values {{
        for y in values {{
            assert_eq!({capacity}(x,y),Ok(i32::from(x<=y)));
        }}
    }}
    let mut expected=4;
    for i in 0..256 {{
        assert_eq!({stride}(i),Ok(expected));
        expected+=5;
    }}
    for i in [i32::MIN,-1,256,i32::MAX] {{
        assert_eq!({stride}(i),Ok(-1));
    }}
    let buffer:Vec<_>=(0u8..=255).cycle().take(1285).collect();
    for length in 0..=buffer.len() {{
        let input=&buffer[..length];
        for index in [i32::MIN,-1,0,length as i32-1,length as i32,i32::MAX] {{
            let payload=usize::try_from(index).ok().and_then(|i|input.get(i));
            assert_eq!({signed_read}(input,index),Ok(payload.map_or(-1,|v|i32::from(*v))));
        }}
        // Count complete records by partitioning the payload, without
        // using the implementation's stride or signed byte lookahead.
        let records=input.get(4..).and_then(|tail|{{
            let chunks=tail.chunks_exact(5);
            (chunks.remainder().is_empty() && (1..=256).contains(&chunks.len()))
                .then_some(chunks.len() as i32)
        }});
        for count in (0..=257).chain([i32::MIN,i32::MAX]) {{
            assert_eq!({layout}(input,count),Ok(i32::from(records==Some(count))));
        }}
    }}
}}
""".format(**symbols)
    binary = build(work, "frame-oracle", ERROR_ABI + b"".join(parts) + driver.encode(), 0)
    assert run([binary], work) == b""
    print("Frame oracle passed", 49 + 260 + 1286 * 266, "native comparisons")


def main():
    if not __debug__:
        raise RuntimeError("enable assertions")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("build", type=Path, help="build.json from the maintained File O0 catalog check")
    parser.add_argument("output", type=Path)
    parser.add_argument("--owned", type=Path, help="checked selfbuild/owned.rs for focused Linux replay")
    args = parser.parse_args()
    work = args.output.resolve()
    work.mkdir(parents=True)
    if args.owned:
        native_frame(work, args.owned)
        native_emission(work, args.owned, json.loads(FIXTURE.read_bytes()))
        native_parser(work, args.owned, json.loads(FIXTURE.read_bytes()))
    check(args.server.resolve(strict=True), json.loads(args.build.read_bytes()), work)


if __name__ == "__main__":
    main()
