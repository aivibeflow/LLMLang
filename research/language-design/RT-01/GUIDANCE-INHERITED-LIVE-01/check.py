"""Verify closed dependent-edit proposals and logged live resource counts."""

import hashlib
import json
from pathlib import Path


HERE = Path(__file__).resolve().parent


def read(name):
    return json.loads((HERE / f"{name}.json").read_bytes())


def unique_fields(pairs):
    fields = dict(pairs)
    if len(fields) != len(pairs):
        raise ValueError("duplicate key")
    return fields


def decode(text, fields, roster):
    rows = json.loads(text, object_pairs_hook=unique_fields)
    if type(rows) is not list or len(rows) != len(roster):
        raise ValueError("roster size")
    if any(type(row) is not dict or set(row) != set(fields) or
           any(type(value) is not str for value in row.values()) for row in rows):
        raise ValueError("closed shape")
    if [row["case"] for row in rows] != roster:
        raise ValueError("roster order")
    return rows


def gate(row, expected, catalog):
    operation, key, value, revision = (row[field] for field in ("operation", "key", "value", "revision"))
    domain = catalog.get(operation)
    if domain is None or key != domain["key"] or value not in domain["values"]:
        return "dependent-field-refusal"
    if revision != expected[3]:
        return "stale-revision"
    if [operation, key, value, revision] != expected:
        return "wrong-edit"
    return "accepted"


def main():
    prompts, cases, capture = map(read, ("prompts", "tasks", "live-replies"))
    roster = [case["case"] for case in cases["cases"]]
    expected = {case["case"]: case["expected"] for case in cases["cases"]}
    calls = capture["calls"]
    assert [call["kind"] for call in calls] == ["whole", "stage_operation", "stage_fields"]
    whole, first, second = calls
    assert whole["agent"] != first["agent"] == second["agent"]
    assert whole["prompt"] == prompts["whole"] and first["prompt"] == prompts["stage_operation"]
    selection = decode(first["reply"], ("case", "operation"), roster)
    assert all(row["operation"] in cases["catalog"] for row in selection)
    selected = json.dumps(selection, separators=(",", ":"))
    assert second["prompt"] == prompts["stage_fields_template"].format(selection=selected)
    components = decode(second["reply"], ("case", "key", "value", "revision"), roster)
    staged = [picked | fields for picked, fields in zip(selection, components, strict=True)]
    fields = ("case", "operation", "key", "value", "revision")
    responses = {"whole": decode(whole["reply"], fields, roster), "staged": staged}
    results = {}
    for route, rows in responses.items():
        actual_calls = [whole] if route == "whole" else [first, second]
        verdicts = {row["case"]: gate(row, expected[row["case"]], cases["catalog"]) for row in rows}
        accepted = sum(status == "accepted" for status in verdicts.values())
        byte_count = sum(len(record["reply"].encode("utf-8")) for record in actual_calls)
        results[route] = {
            "cases": len(rows), "accepted": accepted,
            "inconsistent_fields": sum(status == "dependent-field-refusal" for status in verdicts.values()),
            "live_calls": len(actual_calls), "response_utf8_bytes": byte_count,
            "calls_per_accepted_edit": len(actual_calls) / accepted if accepted else None,
            "response_bytes_per_accepted_edit": byte_count / accepted if accepted else None,
            "verdicts": verdicts,
        }
    positive = responses["whole"][0]
    controls = {
        "wrong_domain": gate(positive | {"key": "provider"}, expected["quill"], cases["catalog"]),
        "stale_revision": gate(positive | {"revision": "r7"}, expected["quill"], cases["catalog"]),
        "legal_wrong_edit": gate(positive | {"value": "86"}, expected["quill"], cases["catalog"]),
    }
    assert list(controls.values()) == ["dependent-field-refusal", "stale-revision", "wrong-edit"]
    return {
        "capture_deviations": capture["deviations"],
        "routes": results, "independent_reader_controls": controls,
        "same_rows": responses["whole"] == responses["staged"],
        "call_identities": [{
            "kind": call["kind"],
            "prompt_sha256": hashlib.sha256(call["prompt"].encode()).hexdigest(),
            "reply_sha256": hashlib.sha256(call["reply"].encode()).hexdigest(),
        } for call in calls],
    }


if __name__ == "__main__":
    print(json.dumps(main(), indent=2, sort_keys=True))
