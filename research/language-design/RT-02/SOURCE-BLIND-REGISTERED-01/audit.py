#!/usr/bin/env python3
"""Audit the preregistered replay from exact records, without running the model."""
import argparse
from itertools import product
import json
from pathlib import Path
import re


def unique(pairs):
    if len({key for key, _ in pairs}) != len(pairs):
        raise ValueError("duplicate object key")
    return dict(pairs)


def source_counts(family, clauses):
    candidates = []
    if family == "order":
        clock = (None, *range(10))
        for scope, status, confirmed, notified in product(
            ("retail", "wholesale"), ("succeeded", "failed"), clock, clock,
        ):
            source = scope == "wholesale" or (
                confirmed is None if status == "failed" else confirmed in range(6))
            allowed = {True}
            for c in clauses.values():
                if c["scope"] in [scope, "all"] and c["condition"] == status:
                    event = confirmed if c["action"] == "confirmation" else notified
                    start = 2 if c["origin"] == "reservation observation" else 0
                    interval = range(start, 10 if c["deadline"] is None else start+c["deadline"]+1)
                    allowed.add((event in interval) == (c["mode"] == "require"))
            candidates.append((source, all(allowed)))
    else:
        for old, amt, succeeds, new in product(range(-2, 7), range(-2, 7), (False, True), range(-10, 11)):
            success = 0 < amt <= old
            source = (succeeds, new) == (success, old - amt if success else old)
            allow = True
            for kind, *args in clauses:
                if kind == "success":
                    relation, low, high = args
                    in_range = (amt > 0 or (amt == 0 and low == "inclusive")) and (
                        amt < old or (amt == old and high == "inclusive"))
                    pair = in_range, succeeds
                    allow &= pair not in {"iff": {(False, True), (True, False)},
                                          "necessary": {(False, True)},
                                          "sufficient": {(True, False)}}[relation]
                elif kind == "post":
                    branch, amount = args
                    expected = {"subtract": old-amt, "preserve": old, "amount": amt}[amount]
                    allow &= succeeds != branch or new == expected
                else:
                    allow &= old >= 0
            candidates.append((source, allow))
    assert len(candidates) == (484 if family == "order" else 3402)
    return {"candidate_only": candidates.count((False, True)),
            "source_only": candidates.count((True, False))}


def decode(family, lines):
    if family == "order":
        result = {}
        for line in lines:
            prefix = re.fullmatch(r"\[([a-zA-Z-]+)\] For (\w+) orders when reservation (\w+), "
                                 r"(\w+) (\w+) (.*?)\.", " ".join(line.split()))
            if prefix is None:
                return None
            key, scope, cond, mode, action, rest = prefix.groups()
            key = {"A":"deadline", "B":"exception"}.get(key, key)
            if (not re.fullmatch("[a-z-]+", key) or key in result or
                scope not in ("all", "retail", "wholesale") or cond not in ("succeeded", "failed") or
                mode not in ("require", "forbid") or action not in ("confirmation", "notification")):
                return None
            windows = {f"from {o} through {n} seconds after it, inclusive": (o, n)
                       for o in ("payment registration","reservation observation") for n in range(8)}
            windows["throughout the observed interval"] = None, None
            if rest not in windows:
                return None
            origin, deadline = windows[rest]
            result[key] = dict(id=key, scope=scope, condition=cond, mode=mode, action=action,
                               origin=origin, deadline=deadline)
        return result
    relation={"iff":"if and only if","necessary":"only if","sufficient":"if"}
    lower={"strict":"is positive","inclusive":"is nonnegative"}
    upper={"strict":"is less than","inclusive":"does not exceed"}
    cases={f"The operation succeeds {relation[r]} the amount {lower[l]} and {upper[u]} the old balance.":
           ["success",r,l,u] for r,l,u in product(relation, lower, upper)}
    values={"subtract":"the old balance minus the amount", "preserve":"the old balance","amount":"the amount"}
    for good,value in product((True,False),values):
        when = "success" if good else "failure"
        cases[f"On {when}, the new balance equals {values[value]}."] = ["post",good,value]
    cases["The old balance is always nonnegative."] = ["nonnegative"]
    return [cases[line] for line in lines] if all(line in cases for line in lines) else None


def judge(family, typed, label, text):
    try:
        packet = json.loads(text, object_pairs_hook=unique)
        decoded = (decode(family, packet[label]) if type(packet) is dict and set(packet)=={label}
                   and type(packet[label]) is list and all(type(x) is str for x in packet[label]) else None)
    except ValueError:
        decoded = None
    if family == "order":
        typed = {key: c | {"id": key} for c in typed
                 for key in ({"A":"deadline","B":"exception"}[c["id"]],)}
    fidelity = "unreadable" if decoded is None else "faithful" if typed == decoded else "changed"
    d = source_counts(family, typed)
    return {"model_fidelity": fidelity, "fallback_used": fidelity != "faithful",
            "live_source_difference": None if decoded is None else source_counts(family, decoded),
            "typed_source_difference": d, "deterministic": "source-disagreement" if any(d.values()) else "eligible",
            "hybrid": "source-disagreement" if any(d.values()) else "eligible"}


def main():
    arg = argparse.ArgumentParser(description=__doc__)
    arg.add_argument("first", type=Path)
    arg.add_argument("second", type=Path)
    args=arg.parse_args()
    p=json.loads(Path(__file__).with_name("protocol.json").read_bytes())
    observations=[json.loads(x.read_bytes(), object_pairs_hook=unique) for x in (args.first,args.second)]
    first,second=observations
    if first["stable"]!=second["stable"]:
        raise ValueError("seed replay stable records differ")
    data=first["stable"]
    assert data["registration"]=="b475713008c2a55962fc8545cd1d9cc43f14dbf9"
    expected_times={f"{f}/{k}" for f,group in p["prompts"].items() for k in group}
    for record in observations:
        assert set(record["timings"])==expected_times
    assert set(data["routes"])==set(p["prompts"])
    summary={}
    for family, prompts in p["prompts"].items():
        route=data["routes"][family]
        for group in ("actual", "actual_judgments", "positive", "positive_baseline"):
            assert set(route[group])==set(prompts)
        for label, prompt in prompts.items():
            shown=json.loads(prompt.split("\nTyped packets: ",1)[1], object_pairs_hook=unique)[label]
            item=route["actual"][label]
            control=route["positive"][label]
            parts=[bytes.fromhex(hexes) for _,hexes in item["pieces"]]
            assert b"".join(parts).hex()==item["raw_hex"]
            visible=b"".join(x for x in parts if len(x)!=1 or
                            x[0] in {9,10,11,12,13,*range(32,127)}).decode("utf-8",errors="replace")
            assert visible==item["visible"]
            prefix = len(item["prompt_ids"])
            assert len(control["completion_token_ids"])+1==control["completion_including_stop"]<=80
            assert prefix==control["prompt_tokens"] and prefix+80<=256
            assert item["forward_calls"]==prefix-1+len(parts)+int(item["stop"]==1)
            assert len(parts)+int(item["stop"]==1)<=80 and (item["stop"]==1 or len(parts)==80)
            assert not item["recognized_withheld_fragments"]
            assert p["evaluator"]["canary"] not in prompt and p["evaluator"]["canary"] not in visible
            checked=judge(family,shown,label,visible)
            positive=judge(family,shown,label,control["reply"])
            assert positive==route["positive_baseline"][label] and positive["model_fidelity"]=="faithful"
            assert checked==route["actual_judgments"][label]
            summary[f"{family}/{label}"]={"generated_tokens":len(parts),"terminated":item["stop"]==1,
                                            "positive_tokens_including_stop": control["completion_including_stop"],
                                            "prompt_tokens":prefix, **checked}
    time={str(seed):{kind:sum(row[kind] for row in record["timings"].values())
                     for kind in ("wall_ns","child_cpu_ns")}
          for seed,record in zip((37,91), observations)}
    print(json.dumps({"stable_equal":True, "cases":summary,"timings":time},indent=2,sort_keys=True))


if __name__=="__main__":
    main()
