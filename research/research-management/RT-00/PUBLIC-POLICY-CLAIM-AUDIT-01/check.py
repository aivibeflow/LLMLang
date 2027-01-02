"""Independently check the pinned T14–T17 raw observations and selected proof identities."""

from collections import Counter
from functools import cache
from hashlib import sha256
from itertools import product
import gzip
import json
import platform
import struct
import subprocess

PIN = "2851dd71a397ddfbaeec18e0284bf2e39a19b347"
ROOT = "research/language-design/RT-01/"
SUBJECTS = {14: "POLICY-CUTOVER", 15: "PROMOTION-CHOICE", 16: "PARTIAL-REFUND", 17: "DISCOUNT-ALLOCATION"}
EXACT_INPUTS = {}


@cache
def raw(path):
    """Read and identify an immutable Git blob."""
    target = f"{PIN}:{path}"
    value = subprocess.check_output(["git", "show", target])
    EXACT_INPUTS[path] = {"git_blob": subprocess.check_output(["git", "rev-parse", target], text=True).strip(),
                          "sha256": sha256(value).hexdigest()}
    return value


def subject(number):
    """Resolve the report, exact receipt and data path independently of its runner."""
    name = f"T{number}-{SUBJECTS[number]}"
    raw(f"{ROOT}RT-01-{name}.md")
    folder = f"{ROOT}{name}-01/"
    return json.loads(raw(folder + "evidence.json")), folder + "generated/"


def packed(folder, file, format_, expected_digest):
    """Decode the retained stream in its declared byte order and verify its content identity."""
    payload = gzip.decompress(raw(folder + file))
    assert sha256(payload).hexdigest() == expected_digest
    return struct.iter_unpack(format_, payload)


def cutover():
    """Check piecewise pricing and the four immutable recovery observations separately."""
    receipt, directory = subject(14)
    quantities = 0
    for edition, threshold, plateau, ordinary in ((1, 1000, 1212, 100), (2, 1500, 1800, 150)):
        values = packed(directory, f"policy-{edition}.words.gz", ">q", receipt["result_sha256"][str(edition)])
        for (observed,), (gross, member) in zip(values, product(range(40001), (False, True)), strict=True):
            if member:
                expected = 250 if gross >= 3000 else ordinary if threshold <= gross < plateau else gross // 12
            else:
                expected = ordinary if gross >= threshold else 0
            assert observed == expected
            quantities += 1
    recovered = {row["mode"]: row for row in receipt["cutovers"]}
    assert len(recovered) == 4
    for name, active, tagged, resume in (("before_activate", 1, False, "old-policy"),
                                         ("after_activate", 2, True, "new-policy"),
                                         ("normal", 2, True, "new-policy"),
                                         ("mixed_activation", 2, False, "refused-mixed-generation")):
        observed = recovered[name]
        assert observed["resume"] == resume and observed["historical_preserved"]
        state = observed["recovered"]
        assert (state["active"], state["has_policy_column"], state["paused"], state["admitted"]) == (active, tagged, True, 0)
    left = recovered["normal"]["example"]
    assert left == recovered["after_activate"]["example"]
    assert left["historical_replies"] == {"1": [1, 1112], "2": [3, 0]}
    assert left["fresh_quotes"] == [1212, 1350] and left["final"]["history"] == [[1, 1, 4], [2, 6, 1]]
    assert left["final"]["deadlines"] == [6, 7, 11, 1] and left["expired"] == [1]
    return {"archived_prices": quantities, "recovery_modes": len(recovered), "successful_resume_modes": 2}


def promotion():
    """Rebuild promotion fault labels from the byte streams using the checked earlier price data."""
    prices, directory = subject(14)
    base = list(packed(directory, "policy-1.words.gz", ">q", prices["result_sha256"]["1"]))
    receipt, directory = subject(15)
    result = {}
    for variant, original in receipt["outcomes"].items():
        changes = Counter()
        stream = packed(directory, f"{variant}.words.gz", ">BH", original["sha256"])
        for (tag, cents), (gross, member, bonus, exclusive) in zip(
                stream, product(range(40001), (False, True), (False, True), (False, True)), strict=True):
            ordinary, = base[2 * gross + member]
            selected_tag, amount = (1, ordinary + 75) if bonus and gross >= 600 else (2, ordinary)
            if exclusive and gross >= 1200 and amount <= 180:
                selected_tag, amount = 0, 180
            diffs = (tag != selected_tag, cents != amount)
            if any(diffs):
                changes[{(True, True): "both", (True, False): "tag", (False, True): "amount"}[diffs]] += 1
        assert changes == original["mismatches"]
        result[variant] = changes
    return result


def rows(directory, variant, original):
    """Verify and load an archived JSON Lines observation stream."""
    stream = gzip.decompress(raw(directory + f"{variant}.jsonl.gz"))
    assert sha256(stream).hexdigest() == original["sha256"]
    return (json.loads(line) for line in stream.splitlines())


def refund():
    """Check exact prefix deltas, grid coverage, generated proof binds and host retry outcomes."""
    receipt, directory = subject(16)
    result = {}
    for variant, original in receipt["outcomes"].items():
        seen = set()
        changes = Counter()
        count_steps = 0
        for units, paid, plan, credits in rows(directory, variant, original):
            assert all(q > 0 for q in plan) and sum(plan) == units and paid in receipt["prices"] and 1 <= units <= 9
            key = (units, paid, tuple(plan))
            assert key not in seen
            seen.add(key)
            cumulative, previous, faults = 0, 0, 0
            for q, credit in zip(plan, credits, strict=True):
                cumulative += q
                expected = (paid * cumulative) // units
                faults += credit != expected - previous
                previous = expected
                count_steps += 1
            if faults:
                changes.update(partitions=1, steps=faults)
        assert len(seen) == len(receipt["prices"]) * (2**9 - 1) == original["partitions"]
        assert count_steps == original["steps"] and changes == original["mismatches"]
        backend = raw(directory + f"{variant}.bpl")
        replay = raw(directory + f"{variant}-ground.bpl").decode()
        assert sha256(backend).hexdigest() == original["proof"]["boogie_sha256"]
        check, = original["proof"]["checks"]
        assert f"procedure {check['body_procedure']}(" in backend.decode()
        assert replay.count("\nprocedure replay_") == 2 * len(original["ground"])
        assert all(row["native_result"] == "verified" for row in original["ground"])
        result[variant] = {"partitions": len(seen), "steps": count_steps, "faults": changes}
    histories = receipt["histories"]
    held = histories["none"]["trace"]
    assert held[0]["reply"] == held[2]["reply"] == [1, 366]
    assert held[1]["refund_state"] == held[2]["refund_state"] == [2, 733]
    assert held[-1]["refund_state"] == [3, 1100]
    assert histories["duplicate_credit"]["first_divergence"] == 3 and histories["reprice_remainder"]["first_divergence"] == 1
    return result


def allocation():
    """Reconstruct a rounded allocation by sorting quotient residues, independent of the native rank code."""
    receipt, directory = subject(17)
    results = {}
    for variant, original in receipt["allocation"].items():
        changes = Counter()
        count = positions = 0
        for gross, discount, observed in rows(directory, variant, original):
            total = sum(gross)
            pieces = [divmod(discount * value, total) if total else (0, 0) for value in gross]
            expected = [floor for floor, _ in pieces]
            order = sorted(range(len(gross)), key=lambda index: (-pieces[index][1], index))
            for index in order[:discount - sum(expected)]:
                expected[index] += 1
            assert sum(observed) == discount and all(0 <= amount <= price for amount, price in zip(observed, gross, strict=True))
            if observed != expected:
                changes.update(vectors=1, positions=sum(x != y for x, y in zip(observed, expected, strict=True)))
            count += 1
            positions += len(observed)
        assert changes == original["faults"] and count == original["vectors"] and positions == original["positions"]
        results[variant] = {"vectors": count, "positions": positions, "faults": changes}
    control = receipt["identity_controls"]["product_grouping"]
    assert sum(control["positional"]) == sum(control["merged_then_redistributed"]) == 101
    assert control["positional"] != control["merged_then_redistributed"]
    return results


def main():
    """Emit independent calculations and every exact input identity."""
    findings = {"T14": cutover(), "T15": promotion(), "T16": refund(), "T17": allocation()}
    print(json.dumps({"revision": PIN, "python": platform.python_version(), "findings": findings, "inputs": EXACT_INPUTS},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
