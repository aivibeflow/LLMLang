"""Independent staged operation and observable journal oracle."""
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent
ROSTER = json.loads((ROOT / "cohort.json").read_bytes())
FIELDS = {"binding", "call", "order", "delta"}
NAMES = ROSTER["shape"]
BIND = {"P", "A"}
CALL = BIND | {"selected"}
ORDERS = {"LR", "RL"}


def parse(text):
    def unique(pairs):
        out = dict(pairs)
        if len(out) != len(pairs):
            raise ValueError("duplicate key")
        return out

    value = json.loads(text, object_pairs_hook=unique, parse_constant=lambda _: None)
    if type(value) is not dict or set(value) != {"task", "stages"} or type(value["task"]) is not str:
        raise ValueError("shape")
    stages = value["stages"]
    if type(stages) is not list or len(stages) != 2:
        raise ValueError("length")
    for item in stages:
        if type(item) is not dict or set(item) != FIELDS:
            raise ValueError("stage")
        if (item["binding"] not in BIND or item["call"] not in CALL or item["order"] not in ORDERS
                or type(item["delta"]) is not int or not -20 <= item["delta"] <= 20):
            raise ValueError("typed fields")
    return value


def known(task):
    return {"task": task, "stages": [dict(zip(NAMES, vals, strict=True)) for vals in ROSTER["oracle"][task]]}


def history(stage, left, right):
    via = stage["binding"] if stage["call"] == "selected" else stage["call"]
    value = left + right if via == "P" else left - right
    ports = {"L": left, "R": right}
    return via, value + stage["delta"], [(label, ports[label]) for label in stage["order"]]


def check(task, text):
    try:
        obj = parse(text)
    except (ValueError, TypeError):
        return "malformed"
    if obj["task"] != task:
        return "scope"
    target = known(task)
    for selected, expected in zip(obj["stages"], target["stages"], strict=True):
        if (selected["binding"], selected["call"]) != (expected["binding"], expected["call"]):
            return "binding"
        observed = [history(selected, a, b) for a, b in ((0, 0), (2, 2), (3, -1), (-1, 3))]
        modeled = [history(expected, a, b) for a, b in ((0, 0), (2, 2), (3, -1), (-1, 3))]
        if any(o[2] != m[2] for o, m in zip(observed, modeled, strict=True)):
            return "order"
        if observed != modeled:
            return "value"
    return "accepted"


def controls(task):
    reference = known(task)
    vals = {"accepted": reference}
    for expected, field, mutate in [
        ("binding", "binding", lambda x: "A" if x == "P" else "P"),
        ("call", "call", lambda x: "A" if x != "A" else "P"),
        ("order", "order", lambda x: "RL" if x == "LR" else "LR"),
        ("value", "delta", lambda x: x + 1),
    ]:
        value = known(task)
        value["stages"][0][field] = mutate(value["stages"][0][field])
        vals[expected] = value
    vals["scope"] = dict(known(task), task="out-of-scope")
    outcome = {key:check(task, json.dumps(value)) for key, value in vals.items()}
    assert all(wanted == result or (wanted, result) == ("call", "binding") for wanted, result in outcome.items())
    outcome["malformed"] = check(task, '{"task": "duplicate", "task": "shadow"}')
    assert outcome["malformed"] == "malformed"
    return outcome
