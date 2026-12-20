#!/usr/bin/env python3
"""Independently recompute case roster, BM25 scores and dispositions."""
import argparse
import json
import math
from collections import Counter
from pathlib import Path


def projection(protocol, case, route):
    active = dict(protocol["active"])
    corpus = active | dict(case["archive"]) if route == "shared" else active
    counts = {key: Counter(body.split()) for key, body in corpus.items()}
    size = len(counts)
    mean_length = sum(row.total() for row in counts.values()) / size
    idf = {}
    for term in protocol["query"]:
        frequency = sum(term in row for row in counts.values())
        weight = math.log((size - frequency + 0.5) / (frequency + 0.5))
        idf[term] = weight if weight > 0 else 1e-6
    scores = {}
    for key in active:
        row = counts[key]
        denominator_offset = 1.2 * (0.25 + 0.75 * row.total() / mean_length)
        terms = [term for term in idf if term in row]
        if terms:
            scores[key] = -sum(
                idf[term] * 2.2 * row[term] / (row[term] + denominator_offset)
                for term in terms
            )
    return sorted(scores.items(), key=lambda pair: (pair[1], pair[0]))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("evidence", type=Path)
    parser.add_argument("--protocol", type=Path, default=Path(__file__).with_name("protocol.json"))
    args = parser.parse_args()
    protocol = json.loads(args.protocol.read_text(encoding="utf-8"))
    evidence = json.loads(args.evidence.read_text(encoding="utf-8"))
    cases = {case["id"]: case for case in protocol["cases"]}
    attempt_keys = [(row["case"], row["route"], row["reverse"]) for row in evidence["attempts"]]
    expected = [(name, route, reverse) for name in cases for route in ("shared", "dedicated")
                for reverse in (False, True)]
    if (evidence["study"] != protocol["study"] or
            evidence["registration"] != "88a7ecfac897d52c557baa1eb096260fbda69ae1" or
            attempt_keys != expected):
        raise ValueError("wrong evidence subject, registration, or attempt roster/order")
    max_abs_difference = 0.0
    order_summary = {}
    original_rows = {}
    for row in evidence["attempts"]:
        case, route = cases[row["case"]], row["route"]
        got = row["rows"]
        prediction = projection(protocol, case, route)
        order = [key for key, _ in got]
        prescribed = case["expected_shared"] if route == "shared" else protocol["expected_dedicated"]
        if order != [key for key, _ in prediction] or order != prescribed:
            raise ValueError(f"rank or eligibility does not match for {case['id']} {route}: {order}")
        if row["reverse"]:
            if original_rows[(case["id"], route)] != got:
                raise ValueError("insertion order altered SQLite output")
        else:
            original_rows[(case["id"], route)] = got
            order_summary.setdefault(case["id"], {})[route] = order
        for (_, real), (_, oracle) in zip(got, prediction, strict=True):
            discrepancy = abs(real - oracle)
            if not math.isfinite(discrepancy) or discrepancy > 1e-12:
                raise ValueError(f"score disagreement: {real} vs {oracle}")
            max_abs_difference = max(max_abs_difference, discrepancy)
    print(json.dumps(dict(attempts=len(expected), score_checks=2 * len(expected),
                          max_abs_difference=max_abs_difference, orders=order_summary), indent=2))


if __name__ == "__main__":
    main()
