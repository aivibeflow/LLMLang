"""Offline structural audit; expected request hashes must come from independently fixed inputs."""
import argparse
import json
import math
import re
from collections import Counter
from statistics import median

class Invalid(ValueError):
    pass

def check(ok, message):
    if not ok:
        raise Invalid(message)

def uint(x):
    return type(x) is int and x >= 0

def audit(receipt, pins):
    engines = ("sglang", "vllm")
    scopes = ("cold", "warm")
    scenarios = ("free", "schema")
    keys = {"free", "schema", "schema_sha256"}
    check(set(pins) == keys and all(type(h) is str and re.fullmatch("[0-9a-f]{64}", h) for h in pins.values())
          and len(set(pins.values())) == 3, "independent pins")
    check(receipt["status"] == "isolated engine measurement" and receipt["schema_sha256"] == pins["schema_sha256"]
          and type(receipt["concurrency"]) is int and receipt["concurrency"] == 1, "header")
    roster = [(i, s, e) for i in range(7) for s in scenarios for e in (engines if i % 2 == 0 else engines[::-1])]
    check(len(receipt["pairs"]) == len(roster), "pair count")
    counts, prompt_sizes, times = Counter(), {}, {}
    paired_text = {}
    for row, (trial, scenario, engine) in zip(receipt["pairs"], roster):
        check(type(row["trial"]) is int and (row["trial"], row["scenario"], row["engine"]) == (trial, scenario, engine), "pair identity/order")
        observed = []
        for scope in scopes:
            r = row[scope]
            u = r["usage"]
            n, out = u["prompt_tokens"], u["completion_tokens"]
            details = u.get("prompt_tokens_details")
            check(details is None or isinstance(details, dict), "token details")
            hits = details.get("cached_tokens") if details is not None else None
            check(uint(n) and n > 0 and uint(out) and out > 0 and (hits is None or uint(hits) and hits <= n), "raw usage")
            check(type(r["cached_prompt_tokens"]) is type(hits) and r["cached_prompt_tokens"] == hits, "derived cache count")
            check(r["request_sha256"] == pins[scenario] and prompt_sizes.setdefault(scenario, n) == n, "matched request")
            first, elapsed = r["first_text_ns"], r["elapsed_ns"]
            check(uint(first) and uint(elapsed) and 0 < first <= elapsed, "timing")
            rate = r["completion_tokens_per_s"]
            check(type(rate) in (int, float) and math.isclose(rate, out * 1e9 / elapsed, rel_tol=1e-12), "throughput")
            check(isinstance(r["response"], str) and r["response"], "response")
            times.setdefault(f"{engine}/{scenario}/{scope}", []).append(first)
            paired_text.setdefault((trial, scenario), []).append(r["response"])
            observed.append(hits)
        cold, warm = observed
        category = ("missing" if None in observed else "cold_nonzero" if cold else "warm_zero" if not warm else "cold_zero_warm_positive")
        counts[category] += 1
    expected = {k: median(v) for k, v in times.items()}
    check(receipt["median_first_text_ns"] == expected and all(type(v) in (int, float) for v in receipt["median_first_text_ns"].values()), "first-text medians")
    return {"pair_classes": dict(sorted(counts.items())), "four_response_groups": len(paired_text),
            "groups_with_different_text": sum(len(set(v)) != 1 for v in paired_text.values())}

if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("receipt", type=argparse.FileType("r"))
    parser.add_argument("pins", type=argparse.FileType("r"))
    args = parser.parse_args()
    try:
        result = audit(json.load(args.receipt), json.load(args.pins))
    except (KeyError, TypeError, ValueError) as e:
        parser.exit(1, f"Invalid receipt: {e}\n")
    print(json.dumps(result, sort_keys=True))
