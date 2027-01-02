"""Check raw cohort membership and outcomes without importing the runner."""

import argparse
from collections import Counter
from itertools import product
import json
import re
from pathlib import Path

HERE = Path(__file__).resolve().parent
P = json.loads((HERE / "protocol.json").read_text())
FIXTURE = json.loads((HERE / "cases.json").read_text())
VARIANTS = ("positive", "invalid_shared", "invalid_overlap")
ROUTES = ("direct", "aliased")


def need(condition, detail):
    if not condition:
        raise ValueError(detail)


def expected_observation(initial, replacement, mode):
    earlier, middle, terminal = {
        0: (initial, initial, initial),
        1: (initial, replacement, replacement),
        2: (initial, replacement, initial),
    }[mode]
    return [earlier, middle, terminal, terminal, terminal]


def observations(rows):
    inputs = list(product(range(3), repeat=3))
    need([list(coords) for coords in inputs] == FIXTURE["inputs"], "wrong fixture cohort")
    roster = list(product(ROUTES, inputs))
    need(len(rows) == len(roster), "observation count")
    for raw, (route, coords) in zip(rows, roster, strict=True):
        need((raw["route"], tuple(raw["input"])) == (route, coords), "observation roster/order")
        need(raw["observations"] == expected_observation(*coords), "ordered observation")
    swaps = 0
    for raw in rows:
        earlier, middle, later, cell, result = raw["observations"]
        swapped = [earlier, later, middle, cell, result]
        swaps += swapped != expected_observation(*raw["input"])
    need(swaps == 12, "negative-control count")
    return {"matches": len(rows), "swap_mismatches": swaps}


def verify_header(row, expected):
    header = bytes.fromhex(row["header"])
    if expected == "ELF64-X86_64":
        valid = header[:6] == b"\x7fELF\x02\x01" and header[16:20] == b"\x01\x00\x3e\x00"
    else:
        valid = header[:8] == b"\xcf\xfa\xed\xfe\x0c\x00\x00\x01"
    need(valid and row["type"] == expected and row["bytes"] > len(header), "target object header")


def classify(data):
    need(data["baseline"] == P["baseline"], "wrong baseline")
    need(set(data["authoring"]) == set(VARIANTS), "authoring variants")
    need(data["host"] == ["Linux", "x86_64"], "unknown execution host")
    expected = [(profile, opt, variant) for profile in P["matrix"]
                for opt in profile["optimizations"] for variant in VARIANTS]
    rows = data["matrix"]
    need(len(rows) == len(expected), "profile count")
    authoring = data["authoring"]
    bodies = json.loads((HERE / "bodies.json").read_bytes())
    for variant, disposition in authoring.items():
        if disposition["stage"] == "published":
            sources = {"make": "make", "direct": "direct", "aliased": "aliased" if variant == "positive" else variant}
            token = re.compile(r"::|!=|==|[A-Za-z0-9_]+|[^\s]")
            intended = {public: bodies[source]["canonicalBody"] for public, source in sources.items()}
            implementation = disposition["record_implementation"]
            need(re.fullmatch(r"[0-9a-f]{64}", implementation), "wrong bound record")
            intended["make"] = intended["make"].replace(
                "record::rt13_alias_portability::Frame", f"Record_{implementation}"
            )
            need(disposition["source_roles"] == sources and {
                public: token.findall(body) for public, body in disposition["stored_bodies"].items()
            } == {public: token.findall(body) for public, body in intended.items()},
                 "wrong saved source tokens")
            need(len(set(disposition["implementations"].values())) == 3, "unexpected implementation roster")
        else:
            need(disposition["stage"] in {"author", "publication"} and disposition["code"] != "unknown",
                 "unreported source disposition")

    result, counts = [], Counter()
    for row, (profile, opt, variant) in zip(rows, expected, strict=True):
        target = profile["target"]
        need((row["target"], row["optimization"], row["variant"]) == (target, opt, variant), "profile roster")
        need(row["route"] == profile["expected"], "profile premise changed")
        status = row["status"]
        request = {"target": target, "optimize": opt == 3, "artifact_kind": "native"}
        outcome = {"target": target, "opt": opt, "variant": variant, "status": status, "stage": row["stage"]}
        if status in {"native-executed", "emit-only", "invalid-source-emitted", "build-refused"}:
            request["snapshot_id"] = authoring[variant]["snapshot"]
        need(row["stock_request"] == request, "wrong stock build request")
        if status in {"native-executed", "emit-only", "invalid-source-emitted"}:
            objects = row["artifact"]["objects"]
            need(bool(objects) and (variant == "positive" or status == "invalid-source-emitted"),
                 "improper artifact scope")
            need(row["verification_status"] == "unchecked", "unexpected native verification label")
            for member in objects:
                verify_header(member, profile["object"])
            outcome["object_types"] = sorted({member["type"] for member in objects})
        if status == "native-executed":
            need(target == "linux-x86_64" and variant == "positive", "execution unsupported for lane")
            outcome |= observations(row["rows"])
        else:
            need("rows" not in row and "consumer_sha256" not in row, "unexecuted row claims observations")
        if status == "source-refused":
            need(authoring[variant]["stage"] == row["stage"] != "published", "not a source refusal")
            outcome["code"] = authoring[variant]["code"]
        if status == "build-refused":
            need(bool(row["message"]), "missing refusal diagnostic")
            outcome["code"] = row["code"]
            if profile["expected"] == "unsupported-target":
                need(row["code"] == "UnsupportedProfile", "wrong selector refusal")
            if profile["expected"] != "unsupported-target" and variant != "positive":
                expected_error = {"invalid_shared": "E0594", "invalid_overlap": "E0499"}[variant]
                errors = re.findall(r"^error\[(E[0-9]+)\]:", row["message"], re.MULTILINE)
                need(row["code"] == "BuildFailed" and errors == [expected_error], "wrong borrow refusal")
                outcome["rustc_error"] = expected_error
        if status == "selector-control-uses-positive":
            need(variant != "positive" and profile["expected"] == "unsupported-target", "bad selector control scope")
        counts[status] += 1
        result.append(outcome)
    return {"counts": dict(counts), "lanes": result,
            "verification": {name: data["authoring"][name].get("verification_status") for name in VARIANTS}}


def controls(rows):
    def capture(name, changed):
        try:
            observations(changed)
        except ValueError as error:
            return name, str(error)
        raise ValueError(f"accepted mutation: {name}")

    dupe = [rows[1], *rows[1:]]
    changed = [dict(row) for row in rows]
    witness = next(row for row in changed if row["observations"][1] != row["observations"][2])
    earlier, middle, later, cell, result = witness["observations"]
    witness["observations"] = [earlier, later, middle, cell, result]
    return dict([capture("missing-row", rows[1:]), capture("duplicate-row", dupe),
                 capture("same-result-order-mutation", changed)])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("seed37", type=Path)
    parser.add_argument("seed91", type=Path)
    args = parser.parse_args()
    first, second = (json.loads(path.read_bytes()) for path in (args.seed37, args.seed91))
    result = classify(first)
    for key in ("experiment", "host", "server_sha256", "rustc", "rust_target_libcores", "authoring"):
        need(first[key] == second[key], f"seed source or environment divergence: {key}")
    need(result == classify(second), "seed outcome divergence")
    for left, right in zip(first["matrix"], second["matrix"], strict=True):
        need(left.get("rows") == right.get("rows") and left.get("message") == right.get("message"),
             "trace or refusal diagnostic changed between seeds")
    supported = [row for row in first["matrix"] if row["status"] == "native-executed"]
    result["planted_controls"] = controls(supported[0]["rows"]) if supported else {
        "status": "unavailable", "reason": "no actual native observations"
    }
    result["baseline"] = P["baseline"]
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
