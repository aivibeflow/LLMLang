"""Independently audit the visible packets, explicit source semantics and local times."""

import argparse
from collections import Counter, defaultdict
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import re
from statistics import median


ARMS = ("prose", "prose+scenarios", "prose+provenance", "prose+scenarios+provenance")
COMMON = {"complete", "policy", "prose"}
EVENTS = (None, *range(10))
DOMAINS = {
    "timed-order": tuple(product(("retail", "wholesale"), ("succeeded", "failed"), EVENTS, EVENTS)),
    "withdrawal": tuple(product(range(-2, 7), range(-2, 7), (False, True), range(-10, 11))),
}
ORDER_CLAUSE = re.compile(
    r"\[([a-z-]+)\] For (retail|wholesale|all) orders when reservation (succeeded|failed), "
    r"(require|forbid) (confirmation|notification) (.*)\."
)
WINDOW = re.compile(r"from (payment registration|reservation observation) through ([0-9]+) seconds after it, inclusive")


def read(path):
    """Read the complete receipt without invoking the measured judge."""
    return json.loads(path.read_bytes())


def source_order(row):
    """Derive the fixed approved timed-order rule from its stated case boundaries."""
    market, reservation, confirms_at, _ = row
    if market == "wholesale":
        return True
    if reservation == "failed":
        return confirms_at is None
    return confirms_at is not None and 0 <= confirms_at <= 5


def source_cash(row):
    """Derive CF-006 directly on exact doubled-integer amounts."""
    old, amount, actual_success, actual_balance = row
    permitted = 0 < amount <= old
    expected_balance = old - amount if permitted else old
    return (actual_success, actual_balance) == (permitted, expected_balance)


def rendered_order(prose, row):
    """Interpret the candidate sentence independently of the production decoder."""
    market, reservation, confirmation, notification = row
    for sentence in prose:
        _, scope, trigger, mode, action, window = ORDER_CLAUSE.fullmatch(" ".join(sentence.split())).groups()
        if scope not in ("all", market) or reservation != trigger:
            continue
        if window == "throughout the observed interval":
            first, last = 0, 9
        else:
            origin, duration = WINDOW.fullmatch(window).groups()
            first = 0 if origin == "payment registration" else 2
            last = first + int(duration)
        instant = confirmation if action == "confirmation" else notification
        occurs = instant is not None and first <= instant <= last
        if occurs != (mode == "require"):
            return False
    return True


def rendered_cash(prose, row):
    """Interpret the controlled withdrawal sentence shapes over exact source arguments."""
    old, amount, success, new = row
    for sentence in prose:
        if sentence == "The old balance is always nonnegative.":
            if old < 0:
                return False
        elif sentence.startswith("The operation succeeds "):
            lower = amount >= 0 if "is nonnegative" in sentence else amount > 0
            upper = amount <= old if "does not exceed" in sentence else amount < old
            region = lower and upper
            if "if and only if" in sentence:
                if region != success:
                    return False
            elif "only if" in sentence:
                if success and not region:
                    return False
            elif region and not success:
                return False
        else:
            when, result = sentence.split(", the new balance equals ")
            assert when in ("On success", "On failure")
            expected = {"the old balance minus the amount.": old - amount, "the amount.": amount,
                        "the old balance.": old}[result]
            if success == (when == "On success") and new != expected:
                return False
    return True


def visible_roster(cells):
    """Verify each exact visible-packet hash and the input match across arms."""
    groups = defaultdict(dict)
    for row in cells:
        arm, packet = row["arm"], row["packet"]
        expected = COMMON.copy()
        if "scenarios" in arm:
            expected.add("scenarios")
        if "provenance" in arm:
            expected.add("references")
        assert set(packet) == expected
        encoded = json.dumps(packet, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()
        assert sha256(encoded).hexdigest() == row["packet_sha256"]
        cohort = groups[(row["family"], row["case"])]
        assert arm not in cohort
        cohort[arm] = row
    assert Counter(family for family, _ in groups) == {"timed-order": 19, "withdrawal": 14}
    for cohort in groups.values():
        assert set(cohort) == set(ARMS)
        invariant = {key: cohort["prose"]["packet"][key] for key in COMMON}
        for row in cohort.values():
            assert {key: row["packet"][key] for key in COMMON} == invariant
            assert row["answer"] == cohort["prose"]["answer"]
        assert cohort["prose+scenarios"]["packet"]["scenarios"] == cohort["prose+scenarios+provenance"]["packet"]["scenarios"]
        assert cohort["prose+provenance"]["packet"]["references"] == cohort["prose+scenarios+provenance"]["packet"]["references"]
    return groups


def recompute_semantics(groups):
    """Check every supported clause comparison and explicitly separate parser abstentions."""
    oracles = {"timed-order": (source_order, rendered_order), "withdrawal": (source_cash, rendered_cash)}
    observations, paired = {}, Counter()
    for (family, name), cohort in groups.items():
        bare = cohort["prose"]
        prose = bare["packet"]["prose"]
        source, rendered = oracles[family]
        if bare["packet"]["complete"] and prose and bare["reason"] != "unparsed-prose":
            disagreements = Counter()
            for row in DOMAINS[family]:
                actual, required = rendered(prose, row), source(row)
                if actual != required:
                    disagreements["newly_admitted" if actual else "newly_forbidden"] += 1
            assert bool(disagreements) == (bare["reason"] == "source-disagreement")
            observations[f"{family}/{name}"] = {"points": len(DOMAINS[family]), **disagreements}
            for arm in cohort.values():
                if arm["prose_witness"] is not None:
                    row = arm["prose_witness"]
                    assert rendered(prose, row) != source(row)
                for field, predict in (("scenario_source", source),
                                       ("scenario_rendering", lambda row: rendered(prose, row))):
                    row = arm[field]
                    if row is not None:
                        offered, = [decision for values, decision in arm["packet"]["scenarios"] if values == row]
                        assert offered != predict(row)
        for variant in ARMS[1:]:
            trial = cohort[variant]
            paired[(family, variant, bare["decision"] + " / " + trial["decision"])] += 1
            if bare["reason"] != trial["reason"]:
                paired[(family, variant, "changed reason")] += 1
    return {"domain_points": sum(row["points"] for row in observations.values()),
            "semantic_differences": observations, "paired": {" / ".join(key): n for key, n in sorted(paired.items())}}


def timing(cells, timed):
    """Check exact sample denominators and recompute descriptive extrema and medians."""
    timings = defaultdict(list)
    for raw in timed:
        assert raw["clock"] == "perf_counter_ns" and raw["rounds"] == 17 and len(raw["samples"]) == len(cells)
        for cell, values in zip(cells, raw["samples"], strict=True):
            assert len(values) == 17 and all(type(value) is int and value > 0 for value in values)
            timings[(cell["family"], cell["arm"])].extend(values)
    return {" / ".join(key): {"count": len(values), "min_ns": min(values), "median_ns": median(values),
                              "max_ns": max(values)} for key, values in sorted(timings.items())}


def main():
    """Read exact seed ledgers and emit a detached independent comparison."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("semantic_37", type=Path)
    parser.add_argument("semantic_91", type=Path)
    parser.add_argument("timing_37", type=Path)
    parser.add_argument("timing_91", type=Path)
    args = parser.parse_args()
    assert args.semantic_37.read_bytes() == args.semantic_91.read_bytes()
    cells = read(args.semantic_37)["cells"]
    cohorts = visible_roster(cells)
    semantic = recompute_semantics(cohorts)
    counts = Counter((row["family"], row["arm"], row["answer"], row["decision"]) for row in cells)
    print(json.dumps({"counts": {" / ".join(key): count for key, count in sorted(counts.items())},
                      "timing": timing(cells, (read(args.timing_37), read(args.timing_91))),
                      "independent_semantics": semantic}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
