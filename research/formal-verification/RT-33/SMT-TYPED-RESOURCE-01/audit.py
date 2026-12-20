"""Check typed outputs, backend dispositions, scope persistence and exact retry inputs."""
import argparse
from collections import Counter
import json
from pathlib import Path
import re

from check import HERE, actual_checks, digest, wire_formula

REASON = "max. resource limit exceeded"


def check_observation(observation, decisions, budget=None):
    events = observation["backend"]
    observed = actual_checks(events)
    assert [item["response"] for item in observed] == [[verdict] for verdict in decisions]
    for item in events:
        if item["event"] != "transaction":
            assert item["event"] == "spawn"
            continue
        if item in observed:
            assert item["rlimit"] == budget
            request = item["request"]
            assert request[-2] == "(check-sat)"
            assert item["forwarded"] == request[:-2] + [f"(set-option :rlimit {budget})"] + request[-2:]
            assert not [line for line in request if ":rlimit" in line]
        else:
            assert item["rlimit"] is None and item["forwarded"] == item["request"]
    reasons = [item for item in events if "(get-info :reason-unknown)" in item.get("request", [])]
    assert len(reasons) == decisions.count("unknown")
    assert all(item["response"] == [f'(:reason-unknown "{REASON}")'] for item in reasons)
    models = [item for item in events if any(line.startswith("(get-value ") for line in item.get("request", []))]
    assert len(models) == decisions.count("sat")
    result_rows = observation["verdict"].get("rows", [])
    for item, row in zip(models, result_rows):
        values = {key: int(number) for key, number in re.findall(r"\((record_\w+) (\d+)\)", " ".join(item["response"]))}
        assert values == {"record_input_0": row["arguments"]["sample"],
                          "record_actual_0": row["result"]["value"], "record_actual_1": row["result"]["tag"],
                          "record_expected_0": row["expected"]["value"], "record_expected_1": row["expected"]["tag"]}
        assert 0 <= row["arguments"]["sample"] <= 255 and row["result"]["tag"] == 1 and row["expected"]["tag"] == 2
        assert row["result"]["value"] == row["expected"]["value"] == row["arguments"]["sample"]
    if "check_stats" in observation["verdict"] and events:
        assert observation["verdict"]["check_stats"]["direct_z3_checks_started"] == len(decisions)
    return [wire_formula(item) for item in observed]


def counts(old, new):
    o, n = (Counter((kind, status, id_) for kind, status, id_, certificate in phase if not certificate)
            for phase in (old, new))
    assert sum(o.values()) == 12 and sum(n.values()) == 6
    assert len(n) == 2
    assert o == n + Counter({(kind, "UNKNOWN", id_): number for (kind, status, id_), number in n.items()
                            if status == "VERIFIED"})
    assert all(status == "VERIFIED" and count == 3 for (_, status, _), count in n.items())


def audit(raw):
    assert raw["protocol_sha256"] == digest(HERE / "protocol.json")
    assert raw["direct_control_protocol_sha256"] == digest(HERE / "direct-control-protocol.json")
    figures = {}
    for label, bundle in raw["results"].items():
        prime, fresh, direct = (bundle[track] for track in ("transition", "fresh", "direct"))
        positive = label == "A"
        definitive = "unsat" if positive else "sat"
        limited = []
        for phase in ("low_first", "low_repeat", "low_commit"):
            capture = prime[phase]
            limited.extend(check_observation(capture, ["unknown"] * 2, 1))
            assert capture["cache_entries"] == capture["verdict"]["reused_state_checks"] == 0
            assert capture["verdict"]["status"] == "UNKNOWN"
            assert [(row["status"], row["reason"]) for row in capture["verdict"]["rows"]] == [("UNKNOWN", REASON)] * 2
            assert not capture["verdict"]["failures"]
        assert prime["low_commit"]["verdict"]["code"] == "VerificationFailed"
        assert not prime["low_commit"]["verdict"]["published"]
        assert prime["scope"] == fresh["scope"] == direct["scope"]
        assert prime["schema"] == fresh["schema"] == direct["schema"]
        for schema in prime["schema"].values():
            assert schema["additionalProperties"] is False
            assert set(schema["properties"]) == {"workspace_id", "expected_revision", "run_process_cases"}
        first = check_observation(prime["retry"], [definitive] * 2, 0)
        assert first == check_observation(fresh["fresh"], [definitive] * 2, 0)
        assert first * 3 == limited
        assert prime["retry"]["verdict"]["reused_state_checks"] == 0
        assert len({event["child"] for key in ("low_first", "low_repeat", "low_commit", "retry")
                    for event in prime[key]["backend"]}) == 1
        assert sum(event["event"] == "spawn" for key in ("low_first", "low_repeat", "low_commit", "retry")
                   for event in prime[key]["backend"]) == 1
        for key, value in (("retry", "fresh"), ("repeat", "repeat")):
            oracle_verdict = direct[value]["verdict"]
            assert prime[key]["verdict"]["rows"] == fresh[value]["verdict"]["rows"] == oracle_verdict["rows"]
            assert oracle_verdict["check_stats"]["direct_z3_checks_started"] == (0 if positive and key == "repeat" else 2)
            assert not direct[value]["backend"]
        assert prime["retry"]["verdict"]["status"] == direct["fresh"]["verdict"]["status"] == (
            "VERIFIED" if positive else "REJECTED")
        assert prime["repeat"]["verdict"]["reused_state_checks"] == (2 if positive else 0)
        assert prime["repeat"]["cache_entries"] == (2 if positive else 0)
        check_observation(prime["repeat"], [] if positive else ["sat"] * 2, 0)
        check_observation(prime["commit"], [] if positive else ["sat"] * 2, 0)
        if positive:
            assert prime["commit"]["verdict"]["published"]
            assert fresh["commit"]["verdict"] == direct["commit"]["verdict"]
            counts(prime["commit"]["verdict"]["runs"], direct["commit"]["verdict"]["runs"])
        else:
            assert (prime["commit"]["verdict"]["code"] == direct["commit"]["verdict"]["code"]
                    == "VerificationFailed")
        assert bundle["grounded"] == {"sat": 0 if positive else 256, "unsat": 256 if positive else 0,
                                      "inputs": [0, 255]}
        figures[label] = {"limited_checks": len(limited), "recovered": definitive,
                          "grounded_matches": sum(bundle["grounded"][key] for key in ("sat", "unsat"))}
    return figures


def normalize(value):
    if isinstance(value, dict):
        return {key: normalize(item) for key, item in value.items()}
    if isinstance(value, list):
        return [normalize(item) for item in value
                if not (isinstance(item, str) and item.startswith("(set-option :timeout "))]
    return value


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("evidence", type=Path, nargs="+")
    args = parser.parse_args()
    raw = [json.loads(file.read_text()) for file in args.evidence]
    for file, run in zip(args.evidence, raw):
        print(file.name, audit(run))
    assert all(normalize(run) == normalize(raw[0]) for run in raw)


if __name__ == "__main__":
    main()
