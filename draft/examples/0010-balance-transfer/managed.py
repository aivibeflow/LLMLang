"""Publish the managed balance transfer through the normal MCP tools."""

PACKAGE = "managed_balance_transfer"
EDITION = "2.5.8.1.1"
EXACT_EDITION = "2.5.9.1.1"
SYSTEM_V = {"abi": "linux-x86_64-sysv", "version": 1}


def local(name):
    return {"local": name}


def field(role, name, state="current"):
    return {"op": "field", "role": role, "state": state, "path": [name]}


def integer(value):
    return {"op": "int", "value": value}


def binary(operator, left, right):
    return {"op": "binary", "operator": operator, "left": left, "right": right}


def declarations(*, exact=False):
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
        if exact:
            nested = [
                {"name": field_name, "options": [{"layout_hash": local(f'{field_type["struct_impl_hash"]["local"]}_layout')}]}
                for field_name, field_type in fields.items() if isinstance(field_type, dict)
            ]
            yield {"op": "put_structure_layout", "id": f"{key}_layout", "structure": local(key),
                   "target_abi_profile": SYSTEM_V, "fields": nested}
            yield {"op": "put_structure_type", "id": f"{key}_type", "layout": local(f"{key}_layout")}
            yield {"op": "bind_structure_type", "name": name, "target_abi_profile": SYSTEM_V,
                   "chosen_type": local(f"{key}_type"), "expected_type": None}
        else:
            yield {"op": "bind_structure", "name": name, "structure": local(key), "expected_structure": None}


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


def author(call, *, exact=False, inject_guarded_failure=False, inject_symbolic_failure=False,
           inject_guarded_contract_failure=False):
    edition = EXACT_EDITION if exact else EDITION
    workspace = call("create_package", {"name": PACKAGE, "language_version": edition})
    workspace_id = workspace["workspace_id"]

    def apply(revision, key, operations):
        return call("apply_change_set", {"workspace_id": workspace_id, "expected_revision": revision,
                                         "idempotency_key": key, "operations": operations})

    version = "2.0.0" if exact else "1.1.0"
    expected = 99 if inject_guarded_contract_failure else 100
    behavior = [{"op": "put_contract", "id": "guarded_behavior", "rules": [
        {"kind": "ensures", "predicate": f"result == (amount >= 1 and amount <= {expected})"},
    ]}] if exact else []
    types = apply(workspace["revision"], "managed-transfer-declarations", [
        {"op": "set_version", "version": version, "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        *behavior, *declarations(exact=exact), transfer_contract(), transfer_contract(guarded=True),
    ])
    ids = types["identities"]
    ledger = ids["ledger_type" if exact else "ledger"]
    guarded_ledger = ids["guarded_ledger_type" if exact else "guarded_ledger"]
    guarded_credit = "0i64" if inject_guarded_failure else "request"
    symbolic_credit = "0i64" if inject_symbolic_failure else "request"
    target = {"arch": "x86_64", "os": "linux"} if exact else {}
    guarded_behavior = ids["guarded_behavior" if exact else "plain"]
    body = apply(types["revision"], "managed-transfer", [
        {"op": "put_function", "id": "transfer", "provided_contract": ids["plain"], **target,
         "signature": f"(source: U64, destination: U64, amount: U64, inject_failure: Bool) -> Structure<{PACKAGE}.TransferResult>",
         "canonical_body": transfer_body(ids["domain"], ledger)},
        {"op": "put_interface", "id": "api", "name": "transfer", "public_contract": ids["plain"]},
        {"op": "bind", "interface": local("api"), "implementation": local("transfer"),
         "expected_implementation": None, **target},
        {"op": "put_export", "interface": local("api"),
         "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_managed_transfer"}},
        {"op": "put_function", "id": "transfer_guarded", "provided_contract": guarded_behavior, **target,
         "signature": "(amount: I64) -> Bool",
         "canonical_body": guarded_transfer_body(ids["guarded_domain"], guarded_ledger, guarded_credit)},
        {"op": "put_interface", "id": "guarded_api", "name": "transfer_guarded", "public_contract": guarded_behavior},
        {"op": "bind", "interface": local("guarded_api"), "implementation": local("transfer_guarded"),
         "expected_implementation": None, **target},
        {"op": "put_export", "interface": local("guarded_api"),
         "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_managed_transfer_guarded"}},
        {"op": "put_function", "id": "transfer_symbolic", "provided_contract": ids["plain"], **target,
         "signature": "(source: I64, destination: I64, amount: I64) -> Bool",
         "canonical_body": guarded_transfer_body(ids["guarded_domain"], guarded_ledger, symbolic_credit,
                                                 symbolic_balances=True)},
        {"op": "put_interface", "id": "symbolic_api", "name": "transfer_symbolic", "public_contract": ids["plain"]},
        {"op": "bind", "interface": local("symbolic_api"), "implementation": local("transfer_symbolic"),
         "expected_implementation": None, **target},
        {"op": "put_export", "interface": local("symbolic_api"),
         "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_managed_transfer_symbolic"}},
    ])
    scope = {"workspace_id": workspace_id, "expected_revision": body["revision"]}
    return scope, {**ids, **body["identities"]}


def publish(call, *, exact=False):
    scope, ids = author(call, exact=exact)
    verification = call("verify_workspace", scope)
    report = verification["report"]
    if not report["ok"]:
        raise RuntimeError(f"Managed transfer verification failed: {report}")
    checks = report["report"]["state_compatibility_checks"]
    if not any(row["contract_hash"] == ids["domain"] and row["status"] == "DEFERRED" for row in checks):
        raise RuntimeError(f"Managed transfer domain was not deferred to runtime: {checks}")
    amount = {"parameter": "amount", "minimum": 1, "maximum": 100}
    ranges = [amount, {"parameter": "destination", "minimum": 0, "maximum": (1 << 63) - 101},
              {"parameter": "source", "minimum": 100, "maximum": (1 << 63) - 1}]
    for function, range_key, bounds in (("transfer_guarded", "input_range", amount),
                                         ("transfer_symbolic", "input_ranges", ranges)):
        checks = [row for row in report["report"]["managed_region_checks"]
                  if row["implementation_hash"] == ids[function]
                  and row["contract_hash"] == ids["guarded_domain"]
                  and row["struct_impl_hash"] == ids["guarded_ledger"]
                  and row[range_key] == bounds]
        if ({row["phase"] for row in checks} != {"admission", "arithmetic", "publication"}
                or any(row["status"] != "VERIFIED" for row in checks)):
            raise RuntimeError(f"{function} lacks the required static evidence: {checks}")
        if exact and any(row["type_hash"] != ids["guarded_ledger_type"]
                         or row["layout_hash"] != ids["guarded_ledger_layout"] for row in checks):
            raise RuntimeError(f"{function} lacks exact type and layout evidence: {checks}")
    if exact:
        evidence = report["report"]
        body = next((row for row in evidence["checks"]
                     if evidence["identities"][row["function"]]["implementation_hash"] == ids["transfer_guarded"]), {})
        if body.get("body") != "verified" or body.get("refinement") != "verified" or body.get("managed_publication") != {
            "contract_hash": ids["guarded_domain"], "type_hash": ids["guarded_ledger_type"],
            "layout_hash": ids["guarded_ledger_layout"], "verified": True,
        }:
            raise RuntimeError(f"Guarded transfer lacks the function and domain proofs: {body}")
    return call("commit_workspace", scope), ids["result_type" if exact else "result"]
