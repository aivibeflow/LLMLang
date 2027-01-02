"""Replay the sealed packet and independently judge archived live output."""

import hashlib
import itertools
import json
import re
import runpy
import subprocess
import sys
import tempfile
from pathlib import Path


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
ALIASES = {"A": "deadline", "B": "exception"}


def read(name):
    return json.loads((HERE / f"{name}.json").read_bytes())


def git(*args):
    return subprocess.check_output(["git", "-C", str(ROOT), *args])


def closed_object(entries):
    value = dict(entries)
    if len(entries) != len(value):
        raise ValueError("duplicate key")
    return value


def safe_packet(text, expected, blocked):
    if any(fragment in text for fragment in blocked):
        return False
    _, separator, typed = text.partition("\nTyped packets: ")
    return bool(separator) and json.loads(typed, object_pairs_hook=closed_object) == expected


def proposals(text, expected):
    try:
        cases = json.loads(text, object_pairs_hook=closed_object)
        if type(cases) is dict and set(cases) == set(expected):
            return {k: v for k, v in cases.items()
                    if type(v) is list and all(type(line) is str for line in v)}
    except ValueError:
        pass
    return {}


def renderer(path, typed):
    return json.loads(subprocess.check_output([sys.executable, "-I", "-B", str(path)],
                      cwd=path.parent, timeout=10, input=json.dumps(typed), text=True))


def assess(typed, draft, rendered, decode, difference, provenance=True):
    from_model = decode(draft) if draft is not None else None
    deterministic = decode(rendered)
    assert deterministic == typed
    model = "unreadable" if from_model is None else "faithful" if from_model == typed else "changed"
    fallback = model != "faithful"
    def decision(delta):
        if not provenance:
            return "unresolved-provenance"
        return "source-disagreement" if any(delta.values()) else "eligible"
    return {"model_fidelity": model, "live_source_difference": difference(from_model) if from_model is not None else None,
            "typed_source_difference": difference(typed), "fallback_used": fallback,
            "deterministic": decision(difference(deterministic)),
            "hybrid": decision(difference(deterministic if fallback else from_model))}


def order(paths, packet, live):
    original = json.loads(paths["order_fixture"].read_bytes())
    engine = runpy.run_path(str(paths["order_oracle"]))
    direction = runpy.run_path(str(paths["order_direction"]))
    base = {c["id"]: c for c in original["clauses"]}
    assert len(engine["TRACES"]) == 484
    def decode(lines):
        mapped = [re.sub(r"^\[([AB])\]", lambda m: f"[{ALIASES[m[1]]}]", line) for line in lines]
        return engine["decode"](mapped)
    def diff(value):
        result = direction["compare"](base, value, engine["TRACES"])
        return {key: result[key] for key in ("candidate_only", "source_only")}
    def one(label, draft, provenance=True):
        clauses = packet[label]
        canonical = {ALIASES[c["id"]]: c | {"id": ALIASES[c["id"]]} for c in clauses}
        return assess(canonical, draft, renderer(paths["order_renderer"], clauses)["lines"], decode, diff, provenance)
    unknown = original["clauses"][0] | {"refs": ["intent", "operator", "missing"]}
    assert engine["source_problems"](original, [unknown, original["clauses"][1]])
    control = one("T1", live.get("T1"), provenance=False)
    assert control["hybrid"] == "unresolved-provenance"
    edit = one("T1", renderer(paths["order_renderer"], packet["T2"])["lines"])
    assert edit["fallback_used"] and edit["hybrid"] == "eligible"
    assert edit["live_source_difference"] == {"candidate_only": 22, "source_only": 0}
    return {name: one(name, live.get(name)) for name in packet}, {"same_packet_missing_provenance": control, "wrong_draft": edit}


def withdrawal(paths, packet, live):
    engine = runpy.run_path(str(paths["withdrawal_oracle"]))
    # Half-unit scaled integers preserve the order and subtraction of the pinned grid.
    population = tuple(itertools.product(range(-2, 7), range(-2, 7), (False, True), range(-10, 11)))
    assert len(population) == 3402
    def decode(lines):
        try:
            return tuple(engine["parse"](line) for line in lines)
        except ValueError:
            return None
    def diff(value):
        result = engine["compare"](value, population)
        return {"candidate_only": result["newly_admitted"], "source_only": result["newly_forbidden"]}
    def one(label, draft):
        clauses = packet[label]
        return assess(tuple(map(tuple, clauses)), draft, renderer(paths["withdrawal_renderer"], clauses), decode, diff)
    control = one("T1", ["unreadable"])
    assert control["model_fidelity"] == "unreadable" and control["fallback_used"] and control["hybrid"] == "eligible"
    return {name: one(name, live.get(name)) for name in packet}, {"unreadable_draft": control}


def main():
    protocol, packets, prompts, capture = map(read, ("protocol", "packets", "prompts", "live-replies"))
    results = {}
    with tempfile.TemporaryDirectory(prefix="rt02-blind-audit-") as scratch:
        paths = {}
        for key, pin in protocol["inputs"].items():
            rev = f"{protocol['baseline']}:{pin['path']}"
            assert git("rev-parse", rev).decode().strip() == pin["blob"]
            path = Path(scratch) / pin["path"]
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(git("cat-file", "blob", pin["blob"]))
            paths[key] = path
        assert len({entry["agent"] for entry in capture.values()}) == len(capture) == 2
        source = json.loads(paths["order_fixture"].read_bytes())
        canary = protocol["evaluator_only_canary"]
        forbidden = [canary, "CF-006", "source_fragments", "authorized_fragments",
                     *[val for val in source["source_fragments"].values() if isinstance(val, str)]]
        for name, checker in (("order", order), ("withdrawal", withdrawal)):
            entry = capture[name]
            assert entry["prompt"] == prompts[name]
            assert safe_packet(entry["prompt"], packets[name], forbidden)
            assert not any(fragment in entry["reply"] for fragment in forbidden)
            assert not safe_packet(entry["prompt"] + "\n" + canary, packets[name], forbidden)
            assert not safe_packet(entry["prompt"].replace('"T1"', '"answer-provenance"'), packets[name], forbidden)
            rows, controls = checker(paths, packets[name], proposals(entry["reply"], packets[name]))
            results[name] = {
                "rows": rows, "offline_controls": controls, "synthetic_contamination_refused": 2,
                "model_calls": 1, "response_bytes": len(entry["reply"].encode()),
                **{key + "_sha256": hashlib.sha256(entry[key].encode()).hexdigest() for key in ("prompt", "reply")},
            }
    return results


if __name__ == "__main__":
    print(json.dumps(main(), indent=2, sort_keys=True))
