"""Validate fixed LMQL attempt populations and Toolchain request/response pairs."""
from hashlib import sha256
from itertools import product
import json

ARMS = ("broad", "exact", "cut")
# Independently specified by the three public tasks, in catalog order.
CATALOG = {"body-only": ["replace_body"], "binding-only": ["pin_provider"],
           "mixed": ["replace_body", "pin_provider"]}
CURRENT = {"apply": "accepted", "publication": "published", "revision_advanced": True}
STALE = {"apply": "StaleRevision", "revision_preserved": True}


def load(path):
    def unique(fields):
        assert len(fields) == len(dict(fields)), "duplicate receipt field"
        return dict(fields)
    return json.loads(path.read_bytes(), object_pairs_hook=unique)


def fingerprint(record):
    return sha256(json.dumps(record, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def key(row):
    return f"{row['context']}-{row['arm']}"


def matrix(rows):
    indexed = {key(row): row for row in rows}
    assert len(indexed) == len(rows)
    assert {(row["context"], row["arm"]) for row in rows} == set(product(CATALOG, ARMS))
    return indexed


def issue(row, fixture, allowed):
    message = (f"Select one edit for {row['context']}. The current revision is {fixture['current']}. "
               f"The user wants the result {fixture['goal']} rather than {fixture['initial']}. Operation: [OP]")
    return (f'argmax(max_len=128, chunksize=1)\n{json.dumps(message)} where OP in {json.dumps(allowed)}\n'
            '" Revision: [REV]" where REV in ["r0", "r1"]\nreturn [OP, REV]')


def check_backend(calls, failed, choices):
    # The fixed single-token chunk bridge asks for a revision digit and,
    # only where necessary, the first distinguishing operation token.
    widths = ([len(choices)] if len(choices) > 1 else []) + [2]
    if failed:
        # A stopped decoder may have no backend calls or a longer partial trace.
        for call in calls:
            assert call["kind"] in ("generate", "score") and call["forward_steps"] >= 0
            if call["kind"] == "generate":
                assert call["prefix_ids"] and call["generated"]
        return
    assert len(calls) == len(widths)
    previous = []
    for call, width in zip(calls, widths):
        assert call["kind"] == "generate" and len(call["generated"]) == 1
        prefix = call["prefix_ids"]
        assert prefix and prefix[0] == 1 and len(prefix) < 128
        assert all(type(token) is int and 0 <= token < 32000 for token in prefix)
        assert prefix[:len(previous)] == previous and call["forward_steps"] == len(prefix) - len(previous) > 0
        token = call["generated"][0]
        assert token["biased_ids"] == width and token["selected_bias"] > 0
        assert all(type(token[k]) is int and 0 <= token[k] < 32000 for k in ("token", "plain_argmax"))
        previous = prefix


def check_model(policy, model, historical=False):
    assert set(model) == {"model_sha256", "lmql", "observations", "vocabulary"}
    assert set(policy["fixtures"]) == set(CATALOG)
    assert policy["broad"] == ["replace_body", "pin_provider", "update_contract", "delete_row"]
    assert model["lmql"] == "0.7.3" and model["vocabulary"] == 32000
    assert model["model_sha256"] == policy["assets"]["stories15M.bin"]
    attempts = matrix(model["observations"])
    for row in attempts.values():
        context, arm = row["context"], row["arm"]
        fixture = policy["fixtures"][context]
        roster = CATALOG[context]
        assert (fixture["current"], fixture["stale"], fixture["valid"]) == ("r1", "r0", roster)
        allowed = {"broad": policy["broad"], "exact": roster, "cut": roster[:1]}[arm]
        assert row["query"] == issue(row, fixture, allowed)
        assert row["excluded"] == [op for op in roster if op not in allowed]
        check_backend(row["backend"], row["reply"] is None, allowed)
        if row["reply"] is None:
            assert "exceeds the provided max_len" in row["failure"]
            assert not {"operation", "revision", "independent_context_valid", "independent_revision_current"} & row.keys()
            continue
        assert "failure" not in row
        proposed = json.loads(row["reply"])
        assert proposed == [row["operation"], row["revision"]]
        op, rev = proposed
        assert op in allowed and rev in ("r0", "r1")
        if not historical:
            task = json.loads(row["query"].splitlines()[1].split(" where OP in ")[0]).removesuffix("[OP]")
            if len(allowed) > 1:
                choice = row["backend"][0]
                assert choice["prefix_text"] == task and choice["chosen_text"] == op[0]
            digit = row["backend"][-1]
            assert digit["prefix_text"] == task + op + " Revision: r" and digit["chosen_text"] == rev[1]
        assert row["independent_context_valid"] is (op in roster)
        assert row["independent_revision_current"] is (rev == "r1")
    return attempts


def identity(row):
    return {"attempt_sha256": fingerprint(row), "operation": row.get("operation"), "revision": row.get("revision")}


def skipped(row):
    if row["reply"] is None:
        return "generation-failed"
    if row["operation"] not in CATALOG[row["context"]]:
        return "unavailable-operation"
    return None


def check_exchange(exchange, label, fixture, operation, revision):
    # Check the concrete apply request against the selected catalog item.
    request = exchange["request"]
    ids = exchange["prepared_ids"]
    assert request["idempotency_key"] == label + "-attempt"
    assert request["workspace_id"] and request["workspace_id"] == exchange["workspace_id"]
    assert request.keys() == {"workspace_id", "expected_revision", "idempotency_key", "operations"}
    assert exchange["r0"] != exchange["r1"] and request["expected_revision"] == exchange[revision]
    ops = []
    target = ids["retained"]
    if operation == "replace_body":
        target = {"local": "updated"}
        ops.append({"op": "put_function", "id": "updated", "signature": "() -> I64",
                    "canonical_body": "{ return %d; }" % fixture["goal"], "provided_contract": ids["contract"]})
    ops.append({"op": "bind", "interface": ids["export"], "implementation": target,
                "expected_implementation": ids["original"]})
    assert request["operations"] == ops
    if revision == "r0":
        assert exchange["error_code"] == "StaleRevision" and exchange["observed_revision"] == exchange["r1"]
        assert "snapshot_id" not in exchange
    else:
        assert exchange["result_revision"] != exchange["r1"] and exchange["snapshot_id"]
        assert "error_code" not in exchange


def check_server(policy, attempts, server, historical=False):
    assert set(server) == {"fixed_positive_and_stale", "actual_local_model"}
    controls = server["fixed_positive_and_stale"]
    expected = {f"{context}-{op.replace('_', '-')}-{rev}": (context, op, rev)
                for context, choices in CATALOG.items() for op, rev in product(choices, ("r0", "r1"))}
    assert controls.keys() == expected.keys()
    for name, (context, op, rev) in expected.items():
        entry = dict(controls[name])
        if not historical:
            check_exchange(entry.pop("exchange"), "rtlmql-" + name, policy["fixtures"][context], op, rev)
        assert fingerprint(entry) == fingerprint(CURRENT if rev == "r1" else STALE)
    actual = server["actual_local_model"]
    assert actual.keys() == attempts.keys()
    for name, row in attempts.items():
        entry = dict(actual[name])
        if not historical:
            assert entry.pop("attempt") == identity(row)
        refusal = skipped(row)
        assert entry["toolchain_submitted"] is (refusal is None)
        if refusal:
            assert entry == {"catalog": refusal, "toolchain_submitted": False}
            continue
        if not historical:
            check_exchange(entry.pop("exchange"), "rtlmql-live-" + name, policy["fixtures"][row["context"]],
                           row["operation"], row["revision"])
        expected_result = CURRENT if row["revision"] == "r1" else STALE
        assert fingerprint(entry) == fingerprint({"catalog": "listed-operation", "toolchain_submitted": True,
                                                   **expected_result})
    return actual


def paired(actual):
    result = {}
    for left, right in (("broad", "exact"), ("broad", "cut"), ("exact", "cut")):
        differences = {}
        for context in CATALOG:
            before, after = (actual[f"{context}-{arm}"] for arm in (left, right))
            differences[context] = (after.get("publication") == "published") - (before.get("publication") == "published")
        samples = [sum(draw) / len(draw) for draw in product(differences.values(), repeat=len(differences))]
        result[f"{right}_minus_{left}"] = {"publication_differences": differences,
                                          "context_resamples": sorted(samples)}
    return result
