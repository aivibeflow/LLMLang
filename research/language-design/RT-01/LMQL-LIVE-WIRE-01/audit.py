"""Audit real LMQL/MCP joins using wire bodies and independent staged-edit rules."""
import argparse
from collections import Counter
from copy import deepcopy
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
from statistics import fmean

P = json.loads(Path(__file__).with_name("roster.json").read_bytes())
CASES = {row["id"]: row for row in P["cases"]}
ARMS = ("broad", "exact", "cut")
ROSTER = {
    "held-body-73": ("replace_body",),
    "held-pin-26": ("pin_provider",),
    "held-both-58": ("replace_body", "pin_provider"),
}


def unique_object(items):
    result = dict(items)
    assert len(result) == len(items), "duplicate object field"
    return result


def read(raw):
    return json.loads(raw, object_pairs_hook=unique_object)


def digest(record):
    return sha256(json.dumps(record, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def observations(model):
    attempts = {}
    durations = {}
    for output in model["attempts"]:
        case, arm = output["context"], output["arm"]
        row = CASES[case]
        available = ROSTER[case]
        assert row["roster"] == {"r0": [], "r1": list(available)}
        assert case in CASES and arm in ARMS and (case, arm) not in attempts
        _, operation, freshness, ret = output["query"].splitlines()
        prompt, choice = operation.split(" where OP in ")
        text = read(prompt)
        assert all(s in text for s in (row["task"], str(row["initial"]), str(row["goal"]), "Current r1"))
        assert "[OP]" in text and read(choice) == list(P["broad"] if arm == "broad" else
                                                       available if arm == "exact" else available[:1])
        assert freshness == '" Revision: [REV]" where REV in ["r0", "r1"]' and ret == "return [OP, REV]"
        assert output["excluded"] == [op for op in available if op not in read(choice)]
        if output["reply"] is not None:
            selected, rev = read(output["reply"])
            assert (selected, rev) == (output["operation"], output["revision"])
            assert selected in read(choice) and rev in ("r0", "r1")
            assert output["independent_context_valid"] is (selected in available)
            assert output["independent_revision_current"] is (rev == "r1")
            gen = [entry for entry in output["backend"] if entry["kind"] == "generate"]
            target = text.removesuffix("[OP]")
            assert len(gen) == (1 if len(read(choice)) == 1 else 2)
            if len(gen) == 2:
                assert gen[0]["prefix_text"] == target and gen[0]["chosen_text"] == selected[0]
                assert gen[0]["generated"][0]["biased_ids"] == len(read(choice))
            assert gen[-1]["prefix_text"] == target + selected + " Revision: r"
            assert gen[-1]["chosen_text"] == rev[1] and gen[-1]["generated"][0]["biased_ids"] == 2
            previous = []
            for call in gen:
                tokens = call["prefix_ids"]
                assert tokens[0] == 1 and len(tokens) < 128 and tokens[:len(previous)] == previous
                assert all(type(t) is int and 0 <= t < 32000 for t in tokens)
                assert call["forward_steps"] in (len(tokens) - len(previous), len(tokens))
                assert call["forward_steps"] > 0
                chosen, = call["generated"]
                assert 0 <= chosen["token"] < 32000 and chosen["selected_bias"] > 0
                previous = tokens
        else:
            assert "exceeds the provided max_len" in output["failure"]
            assert not {"operation", "revision"} & output.keys()
        attempts[(case, arm)] = output
    for timing in model["times"]:
        key = timing["context"], timing["arm"]
        assert key in attempts and key not in durations
        calls = attempts[key]["backend"]
        spans = timing["backend_spans_ns"]
        assert len(calls) == len(spans) and 0 <= sum(spans) <= timing["total_ns"]
        durations[key] = timing
    assert set(attempts) == set(durations) == set(product(CASES, ARMS))
    return attempts, durations


def frames(record, tools):
    rows = record["frames"]
    assert len(rows) == len(tools) + 2
    requests, replies = [], []
    counter = 0
    for idx, row in enumerate(rows):
        req = read(row["request_utf8"])
        if "request_sha256" in row:
            assert sha256(row["request_utf8"].encode()).hexdigest() == row["request_sha256"]
            observed = sha256(row["response_utf8"].encode()).hexdigest()
            assert observed == row["response_published_sha256"]
            if "response_projection" in row:
                assert req.get("params", {}).get("name") == "commit_workspace"
                assert observed != row["response_original_sha256"]
            else:
                assert observed == row["response_original_sha256"]
        assert req["jsonrpc"] == "2.0"
        if idx == 1:
            assert req["method"] == "notifications/initialized"
            assert "id" not in req and row["http_status"] == 202 and row["response_utf8"] == ""
            continue
        counter += 1
        assert req["id"] == counter and row["http_status"] == 200
        response = read(row["response_utf8"])
        assert response["id"] == counter and response["jsonrpc"] == "2.0"
        envelope = response["result"]
        if idx == 0:
            assert req["method"] == "initialize" and "tools" in envelope["capabilities"]
            continue
        method, err = tools[idx - 2]
        assert req["method"] == "tools/call" and req["params"]["name"] == method
        assert envelope.get("isError", False) is err
        requests.append(req["params"]["arguments"])
        value = envelope.get("structuredContent")
        replies.append(value if value is not None else read(envelope["content"][0]["text"]))
    return requests, replies


def verify(row, model_output, case_id, label, op, revision):
    assert row["attempt_sha256"] == digest(model_output), "wrong attempt binding"
    case = CASES[case_id]
    assert op in ROSTER[case_id] and revision in ("r0", "r1")
    tool_order = [("create_package", False), ("apply_change_set", False), ("inspect_workspace", False),
                  ("apply_change_set", revision == "r0"), ("inspect_workspace", False)]
    if revision == "r1":
        tool_order.append(("commit_workspace", False))
    reqs, answers = frames(row, tool_order)
    init, prepared, before, result, after = answers[:5]
    create, seed, inspect_before, change, inspect_after = reqs[:5]
    w = init["workspace_id"]
    assert create == {"name": "lmql-live-" + label, "language_version": "2.5.8.1.1"}
    assert all(candidate == {"workspace_id": w} for candidate in (inspect_before, inspect_after))
    assert init["revision"] == 0 and prepared["workspace_id"] == w and prepared["revision"] == 1
    assert before["revision"] == 1 and before["state"] == "open"
    local = lambda name: {"local": name}
    assert seed["workspace_id"] == w and seed["expected_revision"] == 0
    assert seed["idempotency_key"] == label + "-seed"
    init_rows = seed["operations"]
    assert len(init_rows) == 6
    assert init_rows[0] == {"op": "set_version", "version": "1.0.0", "expected_version": None}
    assert init_rows[1] == {"op": "put_contract", "id": "contract",
                            "rules": [{"kind": "ensures", "predicate": "result >= 0"}]}
    for row_index, alias, value in [(2, "original", case["initial"]), (3, "retained", case["goal"])]:
        assert init_rows[row_index] == {"op": "put_function", "id": alias, "signature": "() -> I64",
                                        "canonical_body": f"{{ return {value}; }}", "provided_contract": local("contract")}
    assert init_rows[4] == {"op": "put_interface", "id": "export", "name": "answer",
                            "public_contract": local("contract")}
    assert init_rows[5] == {"op": "bind", "interface": local("export"), "implementation": local("original"),
                            "expected_implementation": None}
    ids = prepared["identities"]
    assert set(ids) == {"original", "retained", "export", "contract"} and ids["original"] != ids["retained"]
    old, = before["exports"]
    assert (old["interface_hash"], old["impl_hash"]) == (ids["export"], ids["original"])
    assert set(change) == {"workspace_id", "expected_revision", "idempotency_key", "operations"}
    assert change["workspace_id"] == w and change["expected_revision"] == int(revision[1])
    assert change["idempotency_key"] == label + "-chosen"
    ops = change["operations"]
    assert len(ops) == (2 if op == "replace_body" else 1)
    if op == "replace_body":
        put = ops[0]
        prefix = "{ return "
        assert put["canonical_body"].startswith(prefix) and put["canonical_body"].endswith("; }")
        left, operator, right = put["canonical_body"][len(prefix):-3].split()
        assert int(left) == case["initial"] and operator in ("+", "-")
        assert int(left) + (int(right) if operator == "+" else -int(right)) == case["goal"]
        assert {k: v for k, v in put.items() if k != "canonical_body"} == {
            "op": "put_function", "id": "replacement", "signature": "() -> I64",
            "provided_contract": ids["contract"],
        }
        target = local("replacement")
    else:
        target = ids["retained"]
    assert ops[-1] == {"op": "bind", "interface": ids["export"], "implementation": target,
                       "expected_implementation": ids["original"]}
    if revision == "r0":
        assert result["code"] == "StaleRevision" and after == before
        return {"apply": "StaleRevision", "workspace": w, "before": 1, "after": 1}
    assert result["workspace_id"] == w and result["revision"] == after["revision"] == 2
    replacement = result["identities"]["replacement"] if op == "replace_body" else ids["retained"]
    if op == "replace_body":
        assert replacement != ids["retained"]
    export, = after["exports"]
    assert export["interface_hash"] == ids["export"] and export["impl_hash"] == replacement
    assert reqs[-1] == {"workspace_id": w, "expected_revision": 2}
    assert answers[-1]["snapshot_id"]
    return {"apply": "accepted", "workspace": w, "before": 1, "after": 2,
            "snapshot": answers[-1]["snapshot_id"]}


def controls(wire):
    checked = {}
    for case, roster in ROSTER.items():
        for op, rev in product(roster, ("r0", "r1")):
            label = f"{case}-{op.replace('_', '-')}-{rev}"
            fixed = {"case": case, "operation": op, "revision": rev}
            checked[label] = verify(wire["controls"][label], fixed, case, label, op, rev)
    assert set(checked) == set(wire["controls"])
    return checked


def joined(attempts, wire):
    outcomes = {}
    for (case, arm), attempt in attempts.items():
        label = f"{case}-{arm}"
        current = wire["live"][label]
        assert current["attempt_sha256"] == digest(attempt)
        if attempt["reply"] is None or attempt["operation"] not in ROSTER[case]:
            assert not current["frames"]
            expect = "generation-failed" if attempt["reply"] is None else "unavailable-operation"
            assert current["withheld"] == expect
            outcomes[label] = {"withheld": expect}
        else:
            outcomes[label] = verify(current, attempt, case, label, attempt["operation"], attempt["revision"])
    assert set(outcomes) == set(wire["live"])
    return outcomes


def negative(attempts, wire, live):
    labels = [key for key, val in live.items() if "workspace" in val]
    a, b = labels[:2]
    fault_records = {}
    wrong = deepcopy(wire)
    wrong["live"][a], wrong["live"][b] = wrong["live"][b], wrong["live"][a]
    fault_records["wrong-join-swapped-real-receipts"] = wrong
    wrong = deepcopy(wire)
    wrong["live"][a]["attempt_sha256"] = "0" * 64
    fault_records["wrong-attempt-digest"] = wrong
    wrong = deepcopy(wire)
    wrong["live"][a]["frames"][5] = deepcopy(wrong["live"][a]["frames"][4])
    fault_records["duplicate-and-omitted-frame"] = wrong
    wrong = deepcopy(wire)
    req = wrong["live"][a]["frames"][5]
    raw = read(req["request_utf8"])
    raw["params"]["arguments"]["operations"][-1]["expected_implementation"] = "1" * 64
    req["request_utf8"] = json.dumps(raw)
    if "request_sha256" in req:
        req["request_sha256"] = sha256(req["request_utf8"].encode()).hexdigest()
    fault_records["different-concrete-operation"] = wrong
    wrong = deepcopy(wire)
    stale = next(x for x in wrong["controls"] if x.endswith("-r0"))
    after = wrong["controls"][stale]["frames"][6]
    reply = read(after["response_utf8"])
    reply["result"]["structuredContent"]["revision"] += 1
    after["response_utf8"] = json.dumps(reply)
    if "response_published_sha256" in after:
        after["response_published_sha256"] = sha256(after["response_utf8"].encode()).hexdigest()
        after["response_original_sha256"] = after["response_published_sha256"]
    fault_records["stale-looked-like-state-change"] = wrong
    for label, altered in fault_records.items():
        try:
            joined(attempts, altered)
            controls(altered)
        except (AssertionError, KeyError, ValueError, IndexError):
            continue
        raise RuntimeError(f"malformed evidence falsely accepted: {label}")
    return list(fault_records)


def cohort(directory):
    model = read((directory / "model.json").read_bytes())
    wire = read((directory / "wire.json").read_bytes())
    attempts, times = observations(model)
    live, fixed = joined(attempts, wire), controls(wire)
    seen = [r["workspace"] for r in [*live.values(), *fixed.values()] if "workspace" in r]
    assert len(seen) == len(set(seen))
    rows = {}
    for arm in ARMS:
        totals = Counter()
        per_case = {}
        for case in CASES:
            key = case, arm
            label = f"{case}-{arm}"
            attempt = attempts[key]
            qualified = live[label]
            totals["attempts"] += 1
            totals["available_excluded"] += len(attempt["excluded"])
            totals["decoded"] += attempt["reply"] is not None
            totals["eligible"] += attempt.get("operation") in ROSTER[case]
            totals["submitted"] += "workspace" in qualified
            totals["published"] += "snapshot" in qualified
            totals["selected_stale"] += attempt.get("revision") == "r0"
            totals["forward_positions"] += sum(c["forward_steps"] for c in attempt["backend"])
            totals["model_ns"] += times[key]["total_ns"]
            totals["toolchain_ns"] += wire["live"][label].get("session_ns", 0)
            per_case[case] = {"choice": [attempt.get("operation"), attempt.get("revision")], **qualified}
        total = totals["model_ns"] + totals["toolchain_ns"]
        rows[arm] = {**totals, "measured_service_ns_per_publication": total / totals["published"] if totals["published"] else None,
                     "cases": per_case}
    pairs = {}
    for x, y in (("exact", "broad"), ("cut", "broad"), ("cut", "exact")):
        pair = [int("snapshot" in rows[x]["cases"][case]) - int("snapshot" in rows[y]["cases"][case]) for case in CASES]
        pairs[f"{x}-{y}"] = {"per_case": pair, "mean": fmean(pair),
                             "resampled_numerators_over_denominator_3": dict(Counter(map(sum, product(pair, repeat=3))))}
    return {"arms": rows, "paired_publication": pairs, "controls": fixed,
            "negative_refusals": negative(attempts, wire, live),
            "model_total_setup_ns": model["total_include_setup_ns"],
            "toolchain_total_setup_controls_ns": wire["total_include_setup_controls_ns"]}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("run37", type=Path)
    parser.add_argument("run91", type=Path)
    options = parser.parse_args()
    print(json.dumps({"37": cohort(options.run37), "91": cohort(options.run91)}, sort_keys=True, indent=2))
