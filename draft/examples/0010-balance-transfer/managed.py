"""Publish the managed balance transfer through the normal MCP tools."""

import json

PACKAGE = "0010-balance-transfer"
EDITION = "2.5.8.1.1"
SYSTEM_V = {"abi": "linux-x86_64-sysv", "version": 1}


def local(name):
    return {"local": name}


def field(role, name, state="current"):
    return {"op": "field", "role": role, "state": state, "path": [name]}


def integer(value):
    return {"op": "int", "value": value}


def binary(operator, left, right):
    return {"op": "binary", "operator": operator, "left": left, "right": right}


def declarations():
    records = [
        ("account", "Account", {"balance": "U64"}),
        ("journal", "Journal", {"entries": "I64", "debit": "U64", "credit": "U64"}),
        ("ledger", "Ledger", {
            "source": {"struct_impl_hash": local("account")},
            "destination": {"struct_impl_hash": local("account")},
            "journal": {"struct_impl_hash": local("journal")},
            "amount": "U64",
            "journal_credit": "U64",
        }),
        ("result", "TransferResult", {
            "status": "I32", "source": "U64", "destination": "U64",
            "entries": "I64", "debit": "U64", "credit": "U64",
        }),
        ("guarded_account", "GuardedAccount", {"balance": "I64"}),
        ("guarded_journal", "GuardedJournal", {"entries": "I64", "debit": "I64", "credit": "I64"}),
        ("guarded_ledger", "GuardedLedger", {
            "source": {"struct_impl_hash": local("guarded_account")},
            "destination": {"struct_impl_hash": local("guarded_account")},
            "journal": {"struct_impl_hash": local("guarded_journal")},
        }),
    ]
    for key, name, fields in records:
        name = f"{PACKAGE}.{name}"
        yield {"op": "put_structure", "id": key, "name": name, "parents": [], "copy_policy": "copyable",
               "fields": [{"name": field_name, "type": field_type} for field_name, field_type in fields.items()]}
        nested = [
            {"name": field_name, "options": [{"layout_hash": local(f'{field_type["struct_impl_hash"]["local"]}_layout')}]}
            for field_name, field_type in fields.items() if isinstance(field_type, dict)
        ]
        yield {"op": "put_structure_layout", "id": f"{key}_layout", "structure": local(key),
               "target_abi_profile": SYSTEM_V, "fields": nested}
        yield {"op": "put_structure_type", "id": f"{key}_type", "layout": local(f"{key}_layout")}
        yield dict(op="bind_structure", name=name, structure=local(key), expected_structure=None, **TARGET)


def transfer_contract(*, guarded=False):
    def rule(kind, predicate):
        return {"kind": kind, "check_boundary": "transaction_commit", "predicate": predicate}

    def journal(name, state="current"):
        return field("journal", name, state)

    def balance(role, state):
        return field(role, "balance", state)

    journal_is_empty = binary("and", binary("eq", journal("entries"), integer(0)),
                              binary("eq", journal("debit"), integer(0)))
    journal_is_single = binary("and", binary("eq", journal("entries"), integer(1)),
                               binary("gt", journal("debit"), integer(0)))
    debit = binary("sub", balance("source", "before"), balance("source", "after"))
    credit = binary("sub", balance("destination", "after"), balance("destination", "before"))
    before = binary("add", balance("source", "before"), balance("destination", "before"))
    after = binary("add", balance("source", "after"), balance("destination", "after"))
    prefix = "guarded_" if guarded else ""
    balance_rules = []
    if guarded:
        nonnegative = binary("and", binary("ge", balance("source", "current"), integer(0)),
                             binary("ge", balance("destination", "current"), integer(0)))
        balance_rules.append(rule("invariant", nonnegative))
    return {
        "op": "put_state_contract", "id": f"{prefix}domain", "kind": "domain",
        "state_signature": {"compatibility": "static" if guarded else "runtime", "roles": [
            {"name": role, "shape": {"struct_impl_hash": local(f"{prefix}{revision}")}}
            for role, revision in (("source", "account"), ("destination", "account"), ("journal", "journal"))
        ]},
        "rules": [
            *balance_rules,
            rule("invariant", binary("eq", journal("debit"), journal("credit"))),
            rule("invariant", binary("or", journal_is_empty, journal_is_single)),
            rule("transition", binary("eq", journal("entries", "before"), integer(0))),
            rule("transition", binary("eq", journal("entries", "after"), integer(1))),
            rule("transition", binary("eq", debit, journal("debit", "after"))),
            rule("transition", binary("eq", credit, journal("credit", "after"))),
            rule("transition", binary("eq", before, after)),
        ],
    }


def transfer_body(domain, ledger):
    return f'''{{
        let initial_status = if amount == 0u64 {{ 2i32 }}
            else if amount > source {{ 1i32 }}
            else if destination > 18446744073709551615u64 - amount {{ 3i32 }}
            else {{ 0i32 }};
        if initial_status != 0i32 {{
            return record::{PACKAGE}::TransferResult {{
                status: initial_status, source: source, destination: destination,
                entries: 0i64, debit: 0u64, credit: 0u64,
            }};
        }}
        match region_admit("{domain}", "{ledger}", record::{PACKAGE}::Ledger {{
            source: record::{PACKAGE}::Account {{ balance: source }},
            destination: record::{PACKAGE}::Account {{ balance: destination }},
            journal: record::{PACKAGE}::Journal {{ entries: 0i64, debit: 0u64, credit: 0u64 }},
            amount: amount,
            journal_credit: if inject_failure {{ 0u64 }} else {{ amount }},
        }}, [("source", "source"), ("destination", "destination"), ("journal", "journal")]) {{
            Some(mut region) => {{
                let committed = region_update(&mut region, 1i64, |draft, appended_entries| {{
                    draft.source.balance = draft.source.balance - draft.amount;
                    draft.destination.balance = draft.destination.balance + draft.amount;
                    draft.journal.entries = appended_entries;
                    draft.journal.debit = draft.amount;
                    draft.journal.credit = draft.journal_credit;
                    true
                }});
                record::{PACKAGE}::TransferResult {{
                    status: if committed {{ 0i32 }} else {{ 4i32 }},
                    source: region_read(&region, |view| view.source.balance),
                    destination: region_read(&region, |view| view.destination.balance),
                    entries: region_read(&region, |view| view.journal.entries),
                    debit: region_read(&region, |view| view.journal.debit),
                    credit: region_read(&region, |view| view.journal.credit),
                }}
            }},
            None => record::{PACKAGE}::TransferResult {{
                status: 4i32, source: source, destination: destination, entries: 0i64, debit: 0u64, credit: 0u64,
            }},
        }}
    }}'''


def guarded_transfer_body(domain, ledger, journal_credit, *, symbolic_balances=False):
    guards = ""
    source, destination = "100i64", "50i64"
    if symbolic_balances:
        source, destination = "source", "destination"
        guards = """
        if source < 100i64 || source > 9223372036854775807i64 { return false; }
        if destination < 0i64 || destination > 9223372036854775707i64 { return false; }"""
    return f'''{{
        {guards}
        if amount < 1i64 || amount > 100i64 {{ return false; }}
        match region_admit("{domain}", "{ledger}", record::{PACKAGE}::GuardedLedger {{
            source: record::{PACKAGE}::GuardedAccount {{ balance: {source} }},
            destination: record::{PACKAGE}::GuardedAccount {{ balance: {destination} }},
            journal: record::{PACKAGE}::GuardedJournal {{ entries: 0i64, debit: 0i64, credit: 0i64 }},
        }}, [("source", "source"), ("destination", "destination"), ("journal", "journal")]) {{
            Some(mut region) => region_update(&mut region, amount, |draft, request| {{
                draft.source.balance = draft.source.balance - request;
                draft.destination.balance = draft.destination.balance + request;
                draft.journal.entries = 1i64;
                draft.journal.debit = request;
                draft.journal.credit = {journal_credit};
                true
            }}),
            None => false,
        }}
    }}'''


TARGET = {"arch": "x86_64", "os": "linux"}


def definitions():
    yield dict(op="put_contract", id="plain", rules=[])
    yield dict(op="put_contract", id="guarded_behavior", rules=[
        dict(kind="ensures", predicate="result == (amount >= 1 and amount <= 100)")])
    yield from declarations()
    yield transfer_contract()
    yield transfer_contract(guarded=True)


def operations(ids, key):
    if key == "transfer":
        body = transfer_body(ids["domain"], ids["ledger"])
        signature = ('(source: U64, destination: U64, amount: U64, inject_failure: Bool) -> '
                     '{"struct_impl_hash":"' + ids["result"] + '"}')
    else:
        symbolic = key == "transfer_symbolic"
        body = guarded_transfer_body(ids["guarded_domain"], ids["guarded_ledger"], "request",
                                     symbolic_balances=symbolic)
        signature = "(source: I64, destination: I64, amount: I64) -> Bool" if symbolic else "(amount: I64) -> Bool"
    for op in declarations():
        if op["op"] == "put_structure":
            body = body.replace("record::" + op["name"].replace(".", "::"), "Record_" + ids[op["id"]])
    contract = ids["guarded_behavior" if key == "transfer_guarded" else "plain"]
    return [
        dict(op="put_function", id=key, signature=signature, canonical_body=body, provided_contract=contract, **TARGET),
        dict(op="put_interface", id=key+"_api", signature=signature, name=PACKAGE+"."+key, public_contract=contract),
        dict(op="bind", interface=local(key+"_api"), implementation=local(key), expected_implementation=None, **TARGET),
        dict(op="put_export", interface=local(key+"_api"), declaration=dict(abi=SYSTEM_V["abi"], symbol="llmlang_c_managed_"+key)),
    ]


def author(call):
    ws = call("create_package", dict(name=PACKAGE, unified=True, language_version=EDITION))
    ids = {}
    for key in ("definitions", "transfer", "transfer_guarded", "transfer_symbolic"):
        ws = call("apply_change_set", dict(workspace_id=ws["workspace_id"], expected_revision=ws["revision"],
                    idempotency_key=key, operations=list(definitions()) if not ids else operations(ids, key)))
        ids.update(ws["identities"])
    return dict(workspace_id=ws["workspace_id"], expected_revision=ws["revision"]), ids


def writer_rows(checks):
    # A build may solve afresh or reuse local runs. Compare every semantic
    # field, in order, without making store-local provenance portable.
    return [{k: v for k, v in row.items() if k != "verification_run_reuse"} for row in checks]


def check_build(built, version, verified):
    """Bind the driver to the workspace selection and emitted writer evidence."""
    impl = verified["implementations"]["transfer"]
    inputs = built["build_inputs"]
    if inputs["version_hash"] != version:
        raise ValueError("built version differs from imported selection")
    bindings = sorted(inputs["bindings"], key=lambda row: row["interface_hash"])
    if inputs["imports"] != {} or bindings != verified["bindings"]:
        raise ValueError("built bindings differ from the verified selection")
    # JSON numbers and booleans must stay distinct, including ABI offsets.
    def same(left, right):
        return json.dumps(left, sort_keys=True) == json.dumps(right, sort_keys=True)

    if not same(inputs["managed_protocols"].get(impl), verified["writer"]):
        raise ValueError("built transaction differs from verified protocol")
    rows = built.get("managed_protocol_checks", {}).get(impl, [])
    if not same(writer_rows(rows), verified["writer_checks"]):
        raise ValueError("built writer checks differ from workspace verification")


def check_guarded(report, implementations, digest):
    """Require both signed variants to prove each rule and both balance updates."""
    (guard,) = (c for c in report["checks"]
                if report["identities"][c["function"]]["implementation_hash"] == implementations["transfer_guarded"])
    publication = guard["managed_publication"]
    if not (guard["body"] == guard["refinement"] == "verified" and publication["verified"] is True):
        raise ValueError("missing guarded contract")
    pins = {name: publication[name] for name in ("contract_hash", "type_hash", "layout_hash")}
    required = set()
    for rule in transfer_contract(guarded=True)["rules"]:
        pin = digest("llmlang-state-rule/v1\0" + EDITION, rule)
        required.add(("publication", pin))
        if rule["kind"] == "invariant":
            required.add(("admission", pin))
    for key in ("transfer_guarded", "transfer_symbolic"):
        rows = [c for c in report["managed_region_checks"] if c["implementation_hash"] == implementations[key]]
        covered = {(c["phase"], c.get("rule_hash")) for c in rows if c["phase"] != "arithmetic"}
        updates = [(c["step"], c["writes"]) for c in rows if c["phase"] == "arithmetic"]
        if (len(rows) != len(required) + 2 or covered != required or not all(pins.values())
                or sorted(updates) != [(1, [["source", "balance"]]), (2, [["destination", "balance"]])]
                or not all(c["status"] == "VERIFIED" and pins.items() <= c.items() for c in rows)):
            raise ValueError("missing guarded transaction proof")


def verify(call, scope, read):
    """Check staged bodies and application obligations before publishing or building."""
    import runpy
    from pathlib import Path
    proof = runpy.run_path(str(Path(__file__).with_name("prove_transfer.py")))
    require = proof["require"]
    view = call("inspect_workspace", dict(workspace_id=scope["workspace_id"]))
    exports = [r for r in view["exports"] if (r["arch"], r["os"]) == ("x86_64", "linux")]
    names = {PACKAGE + "." + key for key in ("transfer", "transfer_guarded", "transfer_symbolic")}
    require(view["package"] == PACKAGE and view["revision"] == scope["expected_revision"]
            and len(exports) == len(names) and {r["name"] for r in exports} == names, "wrong current selection")
    impl = {r["name"].removeprefix(PACKAGE + "."): r["impl_hash"] for r in exports}
    bindings = [dict(package_name=PACKAGE, interface_hash=r["interface_hash"], impl_hash=r["impl_hash"])
                for r in sorted(exports, key=lambda row: row["interface_hash"])]
    response = call("verify_workspace", scope)["report"]
    require(response["ok"], "workspace proof failed")
    r = response["report"]
    (context,) = [x for x in r["managed_observations"] if x["implementation_hash"] == impl["transfer"]]
    require(any(c["status"] == "DEFERRED" and c["contract_hash"] == context["domain"]
                for c in r["state_compatibility_checks"]), "expected the runtime domain")
    checks = [c for c in r["managed_region_checks"] if c["implementation_hash"] == impl["transfer"]]
    properties = "reservation busy_refusal validation_order arithmetic_failure edit_refusal invalid_candidate publication normal_return unwind_discard release".split()
    require([c["property"] for c in checks] == properties and all(
        c["phase"] == "runtime_protocol" and c["status"] == "VERIFIED"
        and c["protocol_context"] == context["context_hash"] and c["contract_hash"] == context["domain"]
        and c["role_mapping"] == context["mapping"] and c["premises"] == context["protocol"]["premises"]
        and c["protocol_query"] == checks[0]["protocol_query"] for c in checks), "missing runtime protocol evidence")
    query = checks[0]["protocol_query"]
    writer = {k: context[k] for k in ("context_hash", "protocol", "function_abi", "layouts")}
    writer["query_digest"] = query
    writer_checks = writer_rows(checks)
    check_guarded(r, impl, proof["IDENTITY"]["digest"])

    def get(table, key):
        return read(f'llmlang://workspace/{scope["workspace_id"]}/object/{table}/{key}')
    row = get("functions", impl["transfer"])
    signature = get("function_signatures", row["function_signature_hash"])["function_signature_content"]
    result = row["canonical_body"]["body"]["receipt"]["struct_impl_hash"]
    expected = ('(source: U64, destination: U64, amount: U64, inject_failure: Bool) -> '
                '{"struct_impl_hash":"' + result + '"}')
    require(signature == expected, "wrong transfer signature")
    evidence = proof["prove"](row, context, transfer_contract()["rules"])
    return dict(result=result, implementations=impl, bindings=bindings, proof=evidence, protocol_query=query,
                writer=writer, writer_checks=writer_checks)


def publish(call, read):
    scope, _ = author(call)
    checked = verify(call, scope, read)
    return call("commit_workspace", scope), checked
