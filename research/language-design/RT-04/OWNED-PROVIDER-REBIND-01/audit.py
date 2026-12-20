"""Reconstruct the expected ownership, state and provider-binding observations."""
import gzip
from itertools import product
import json
from pathlib import Path
import sys


PROVIDERS = {
    "first": [("upper", 2)],
    "second": [("lower", 0), ("upper", 1), ("lower", "upper"), ("upper", 2)],
    "third": [("upper", 2), ("lower", "upper")],
}
VERSIONS = (("first", "first"), ("second", "first"), ("second", "second"), ("third", "second"))
BASE = {"lower": 0, "upper": 0, "phase": 0}


def apply(state, changes):
    for field, value in changes:
        state = state | {field: state[value] if isinstance(value, str) else value}
        yield state


def wrapper_changes(callee):
    return [("lower", 0), *PROVIDERS[callee], ("upper", 1), ("phase", 1)]


def invariant(state):
    return 0 <= state["lower"] <= state["upper"] <= 2 and 0 <= state["phase"] <= 1


def finite_checks():
    states = [dict(zip(BASE, values, strict=True)) for values in product(range(3), repeat=3)]
    valid = [state for state in states if invariant(state)]
    for state in valid:
        for changes in PROVIDERS.values():
            trace = list(apply(state, changes))
            assert all(map(invariant, trace))
            assert trace[-1]["phase"] >= state["phase"]
        for callee in ("first", "second"):
            trace = list(apply(state, wrapper_changes(callee)))
            assert all(map(invariant, trace)) and trace[-1]["phase"] == 1
        failure = list(apply(state, wrapper_changes("third")))
        assert all(map(invariant, failure[:3])) and not invariant(failure[3])
    return len(valid)


def footprint(changes):
    return {"reads": [[value] for _, value in changes if isinstance(value, str)],
            "writes": [[field] for field, _ in changes]}


def normalized_layout(layout, receipt):
    versions = receipt["versions"]
    assert len(versions) == len(VERSIONS)
    first, second, _, third = [record["provider"] for record in versions]
    providers = {"first": first, "second": second, "third": third}
    assert len(set(providers.values())) == 3
    assert versions[0]["wrapper"] == versions[1]["wrapper"] != versions[2]["wrapper"] == versions[3]["wrapper"]
    assert versions[0]["saved_wrapper_body"] == versions[1]["saved_wrapper_body"]
    assert versions[2]["saved_wrapper_body"] == versions[3]["saved_wrapper_body"]
    assert len({row["wrapper_signature_hash"] for row in versions}) == 1
    cases = {}
    for index, (record, (provider, callee)) in enumerate(zip(versions, VERSIONS, strict=True), 1):
        assert int(record["version"]) == index and record["report_status"] == "VERIFIED"
        assert record["provider"] == providers[provider] and record["callee"] == providers[callee]
        assert providers[callee] in record["saved_wrapper_body"] and record["required"] in record["saved_wrapper_body"]
        caller = wrapper_changes(callee)
        wrapper_exits = [row for row in record["wrapper_checks"]
                         if row["check_boundary"] == "operation_exit" and "callee_impl_hash" not in row]
        provider_exits = [row for row in record["provider_checks"] if row["check_boundary"] == "operation_exit"]
        for rows, steps in ((wrapper_exits, caller), (provider_exits, PROVIDERS[provider])):
            assert {row["rule_kind"] for row in rows} == {"invariant", "transition"}
            expected = footprint(steps)
            assert all(row["status"] == "VERIFIED" and row["reads"] == expected["reads"]
                       and row["writes"] == expected["writes"] for row in rows)
        call_at = [row for row in record["wrapper_checks"] if row.get("callee_impl_hash")]
        assert call_at and all(row["callee_impl_hash"] == providers[callee]
                               and row["required_contract_hash"] == record["required"]
                               and row["step"] == 2 for row in call_at)
        expected_call_writes = footprint(PROVIDERS[callee])["writes"]
        event_writes = [row for row in call_at if row["check_boundary"] == "write"]
        assert {row["callee_step"] for row in event_writes} == set(range(1, len(expected_call_writes) + 1))
        assert all(row["writes"] == [expected_call_writes[row["callee_step"] - 1]] for row in event_writes)
        end = list(apply(BASE, caller))[-1]
        direct = list(apply(BASE, PROVIDERS[provider]))[-1]
        cases[str(index)] = {"wrapper_final": end, "direct_provider_final": direct, "wrapper_effect": footprint(caller)}
        observed = [row for row in receipt["native"] if row["version"] == str(index)]
        assert {row["optimization"] for row in observed} == {0, 3}
        sentinel, size = (13, 32) if layout == "padded" else (-1, 24)
        expected_native = [*end.values(), sentinel, size, *direct.values(), 1]
        assert all(row["result"] == expected_native and row["native_authoring_status"] == "unchecked" for row in observed)

    refusal = receipt["negative"]
    assert refusal["status"] == "REJECTED" and refusal["prior_package_unchanged"]
    assert refusal["callee"] == providers["third"]
    invalid = next(row for row in refusal["failures"] if row["step"] == 3 and row["write"] == ["upper"])
    trace = list(apply(BASE, wrapper_changes("third")))
    assert {field: invalid["before"][field] for field in BASE} == trace[2]
    assert {field: invalid["after"][field] for field in BASE} == trace[3]
    if layout == "padded":
        assert invalid["before"]["sentinel"] == invalid["after"]["sentinel"]
    call_steps = [row for row in refusal["ctx_checks"] if row.get("callee_impl_hash")]
    assert call_steps and all(row["status"] == "VERIFIED" and row["callee_impl_hash"] == providers["third"]
                              for row in call_steps)
    identity = receipt["owned_identity"]
    assert identity["status"] == "UNSUPPORTED" and identity["snapshot"] is None
    assert len(identity["failures"]) == 3 and all(row["kind"] == "unsupported-state-contract"
                                                  for row in identity["failures"])
    compiled = [row["negative_compile"] for row in receipt["native"] if "negative_compile" in row]
    assert compiled == [{"moved_open": ["E0382"], "settled_receiver": ["E0308"]}]
    return {"versions": cases, "invalid_wrapper_first_write": {"before": trace[2], "after": trace[3]},
            "by_value_identity": identity["status"], "negative_compile": compiled[0]}


def compare(replays):
    expected = []
    for replay in replays:
        assert set(replay["layouts"]) == {"plain", "padded"}
        expected.append({name: normalized_layout(name, value) for name, value in replay["layouts"].items()})
    assert all(item == expected[0] for item in expected)
    assert all(item["baseline"] == replays[0]["baseline"] and item["inputs_sha256"] == replays[0]["inputs_sha256"]
               for item in replays)
    return {"baseline": replays[0]["baseline"], "finite_invariant_entry_states": finite_checks(), "layouts": expected[0],
            "native_runs": sum(len(receipt["native"]) for item in replays for receipt in item["layouts"].values())}


def load(path):
    data = Path(path).read_bytes()
    return json.loads(gzip.decompress(data) if data.startswith(b"\x1f\x8b") else data)


if __name__ == "__main__":
    print(json.dumps(compare([load(path) for path in sys.argv[1:]]), indent=2, sort_keys=True))
