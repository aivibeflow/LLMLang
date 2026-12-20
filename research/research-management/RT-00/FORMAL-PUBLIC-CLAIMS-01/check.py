"""Independently reconcile later public verification claims against an exact Git tree."""

from functools import cache
from fractions import Fraction
import gzip
from hashlib import sha256
from itertools import combinations, product
import json
from math import comb, perm
import platform
import subprocess

PIN = "d1561eea0ea9af6dca9a6495ffbf5a521141b74a"
ROOT = "research/language-design/RT-01/"
DIRECTIONS = {
    44: "UNSIGNED-SORT", 45: "LIST-REVERSAL", 46: "AVL-TREE", 47: "WIDE-ALLOCATION",
    48: "CHUNK-EQUIVALENCE", 49: "CHECKED-DIVIDE-IR", 50: "LINKED-COPY",
    52: "GENERATION-QUEUE", 53: "QUOTA-TRANSFERS", 54: "DISTRIBUTED-PAYMENT", 55: "SCHEDULER-REFINEMENT",
}
INPUTS = {}


@cache
def raw(path):
    """Read immutable recorded bytes and retain their Git and byte identities."""
    locator = f"{PIN}:{path}"
    binary = subprocess.check_output(["git", "show", locator])
    object_id = subprocess.check_output(["git", "rev-parse", "--verify", locator], text=True).strip()
    INPUTS[path] = {"blob": object_id, "sha256": sha256(binary).hexdigest()}
    return binary


def get(number):
    """Resolve a report and confirm every declared producing source against the pinned tree."""
    root = f"T{number}-{DIRECTIONS[number]}"
    raw(ROOT + f"RT-01-{root}.md")
    directory = ROOT + root + "-01/"
    receipt = json.loads(raw(directory + "evidence.json"))
    for path, expected in receipt["sources_sha256"].items():
        assert sha256(raw(path)).hexdigest() == expected, (number, path)
    return receipt, directory


def sort_frame():
    """Derive both sort faults and observation counts with an independent minimum-index selection loop."""
    receipt, _ = get(44)
    alphabet = receipt["alphabet"]
    reference_swaps = comparisons = duplicate_faults = restore_faults = 0
    cases = 0
    for size in range(5):
        for items in product(alphabet, repeat=size):
            for lo in range(size + 1):
                for hi in range(lo, size + 1):
                    cases += 1
                    comparisons += (hi - lo) * (hi - lo - 1) // 2
                    restore_faults += 0 < lo < hi
                    regular, duplicate = list(items), list(items)
                    for start in range(lo, hi):
                        index = min(range(start, hi), key=regular.__getitem__)
                        reference_swaps += index != start
                        regular[start], regular[index] = regular[index], regular[start]
                        second = min(range(start, hi), key=duplicate.__getitem__)
                        duplicate[start] = duplicate[second]
                    assert regular[lo:hi] == sorted(items[lo:hi])
                    assert duplicate[lo:hi] == sorted(duplicate[lo:hi])
                    duplicate_faults += sorted(items[lo:hi]) != sorted(duplicate[lo:hi])
    for build in receipt["builds"].values():
        done = build["counts"]
        assert done["trace"]["cases"] == cases
        assert done["trace"]["reads"] == (comparisons + reference_swaps) * 2
        assert done["trace"]["writes"] == reference_swaps * 2
        assert done["duplicate"]["ordered_but_wrong_multiplicity"] == duplicate_faults
        assert done["restore"]["frame_controls"] == restore_faults
    return {"cases": cases, "duplicate_faults": duplicate_faults, "restored_writes_detected": restore_faults}


def reversal():
    """Independently count all sparse-node permutations and validate the recorded three-node walk."""
    receipt, _ = get(45)
    n = len(receipt["arena_ids"])
    layouts = 2 * sum(perm(n, k) for k in range(n + 1))
    visited = 2 * sum(k * perm(n, k) for k in range(n + 1))
    multi = layouts - 2 * (1 + n)
    for build in receipt["builds"].values():
        rows = build["counts"]
        assert rows["monitored"]["cases"] == rows["ordinary"]["double_restores"] == layouts
        assert rows["forward_only"]["bad_backward_walks"] == multi and rows["monitored"]["visited"] == visited
        first = next(case for case in build["examples"]["monitored"] if case[0] == [8, 2, 9])
        assert first[2:5] == [[9, 8], ["end", [9, 2, 8]], ["end", [8, 2, 9]]]
        assert first[-1] == [[8, 0, 2, 2, 0], [2, 8, 9, 9, 8], [9, 2, 0, 0, 2]]
    return {"layouts": layouts, "visits": visited, "multinode_faults": multi}


def avl():
    """Recount all admitted shapes by subtree heights and check a detached-middle witness."""
    receipt, _ = get(46)
    heights = [{0: 1}]
    for n in range(1, 8):
        current = {}
        for left in range(n):
            for high_left, a in heights[left].items():
                for high_right, b in heights[n - 1 - left].items():
                    if abs(high_left - high_right) <= 1:
                        actual = 1 + max(high_left, high_right)
                        current[actual] = current.get(actual, 0) + a * b
        heights.append(current)
    width = len(receipt["keys"])
    trees = sum(comb(width, size) * sum(counts.values()) for size, counts in enumerate(heights))
    native = receipt["variants"]["reference"]["builds"]["O0"]["counts"]
    assert native["cases"] == trees * width and native["entry_scans"] == 2 * trees
    lost = receipt["variants"]["lost_middle"]["builds"]["O0"]
    assert lost["counts"]["lost_membership"] == sum(native[rot + "_middle"] for rot in ("LL", "LR", "RR", "RL"))
    tree, key, after, _, _, scan, observed = lost["examples"]["lost_membership"]

    def flatten(item):
        """List a fixture tree's actual keys by independent recursive structure."""
        return [] if item is None else flatten(item[1]) + [item[0]] + flatten(item[2])

    bad = set(flatten(tree)) | {key}
    assert set(scan) == set(flatten(after)) < bad and observed["unreachable_nodes"] == 1
    return {"admitted_trees": trees, "cases": trees * width,
            "lost_membership": lost["counts"]["lost_membership"], "witness_detached": sorted(bad - set(scan))}


def quotas():
    """Check directed ties, arbitrary-width products and recipient quota correspondence."""
    receipt, _ = get(47)
    records = receipt["variants"]
    reference = records["reference"]["builds"]["O0"]
    for case in reference["examples"].values():
        amount, num, den, fields, result = case
        rounded = round(Fraction(amount * num, den))
        if result is None:
            assert not -(2 ** 63) <= rounded < 2 ** 63
            continue
        assert result[0] == rounded and sum(result[1]) == rounded
        quotas = [Fraction(abs(rounded) * weight, sum(w for _, w in fields)) for _, weight in fields]
        base = [quota.numerator // quota.denominator for quota in quotas]
        extras = abs(rounded) - sum(base)
        order = sorted(range(len(fields)), key=lambda i: (base[i] - quotas[i], fields[i][0]))
        expected = [(d + int(i in order[:extras])) * (-1 if rounded < 0 else 1) for i, d in enumerate(base)]
        assert result[1] == expected
    assert reference["examples"]["5"][-1] == [2, [0, 1, 1]]
    assert records["reference"]["binding"] != records["midpoint_toward_zero"]["binding"]
    return {"cases": reference["counts"]["cases"], "independent_directed_examples": len(reference["examples"]),
            "tie_faults": records["ties_descending"]["builds"]["O0"]["counts"]["disagreement"]}


def account():
    """Reconstruct all tested partition counts and separately check the wide symbolic trace limit."""
    receipt, _ = get(48)
    scenarios = [(n, 5 ** n, 16) for n in range(5)]
    scenarios.extend([(2, 1, 16), (2, 1, 10), (3, 1, 10), (4, 1, 10), (3, 1, 10)])
    partitions = 0
    histories = 0
    for n, sequences, per_partition in scenarios:
        partitions_for_n = 3 if n == 0 else sum(comb(n - 1, cuts) * (cuts + 3) for cuts in range(n))
        partitions += sequences * partitions_for_n
        histories += sequences * partitions_for_n * per_partition
    reference = receipt["variants"]["reference"]["builds"]["O0"]
    assert (reference["counts"]["cases"], reference["counts"]["partitions"]) == (histories, partitions)
    credit = reference["symbolic"]
    product_value = credit["amount"] * credit["repetitions"]
    assert (1 << 63) - 1 < product_value < 1 << 64
    assert credit["positive"] == [product_value, 0, 0, product_value]
    assert credit["negative"] == [0, product_value, product_value, 0]
    fault = receipt["variants"]["reordered"]["builds"]["O0"]["counts"]
    assert fault["changed"] == fault["same_balance_bad_trace"]
    return {"cases": histories, "partitions": partitions, "symbolic_delta": product_value,
            "same_balance_reordered_traces": fault["changed"]}


def divide():
    """Verify exact generated IR identities and the single transformed instruction boundary."""
    receipt, directory = get(49)
    captured = {}
    for name, expected in receipt["artifacts"].items():
        data = raw(directory + "generated/" + name)
        assert sha256(data).hexdigest() == expected
        captured[name] = data.decode()
    plain, optimized = (captured[name].splitlines() for name in ("original.ll", "optimized.ll"))
    difference, = [(a, b) for a, b in zip(plain, optimized, strict=True) if a != b]
    assert difference == (receipt["decoded"]["original_instruction"], receipt["decoded"]["alias_instruction"])
    assert "i32 %x, i32 %d, ptr %count" in difference[0] and "add i64 %q, 0" in difference[1]
    data = receipt["observations"]
    alphabet = data["alphabet"]
    valid = sum(d != 0 and not (x == -(1 << 31) and d == -1) for x, d in product(alphabet, repeat=2))
    assert data["counts"]["optimized"]["counter_disagreements"] == valid * len(alphabet)
    assert data["counts"]["optimized"]["semantic_disagreements"] == 0
    return {"generated_artifacts": len(captured), "changed_instructions": 1, "saved_divides": valid * len(alphabet)}


def linked():
    """Read the archived ELF, extract its exact entry bytes and validate representative native observations."""
    receipt, directory = get(50)
    blob = gzip.decompress(raw(directory + "generated/copy.elf.gz"))
    decoded = json.loads(raw(directory + "generated/entry.json"))
    entry = receipt["linked_subject"]
    selected = blob[entry["offset"]:entry["offset"] + entry["extent"]]
    assert sha256(blob).hexdigest() == entry["artifact"]
    assert sha256(selected).hexdigest() == entry["entry_sha256"]
    opcodes = [decoded[p] for p in sorted(decoded, key=int)]
    assert b"".join(bytes.fromhex(row["bytes"]) for row in opcodes) == selected
    assert all(target in decoded for instruction in opcodes for target in map(str, instruction["successors"]))
    assert all(not entry["entry"] <= row[1] < entry["entry"] + entry["extent"] for row in entry["relocations"])
    for fixture, sample in receipt["observations"].items():
        count = int(fixture.split("-")[0])
        assert sample["loaded_entry_verified"] and sample["return_stack_restored"] and sample["return_slot_reads"] == 1
        assert sample["accesses"] == [[kind, i] for i in range(count) for kind in ("read", "write")]
    return {"entry_bytes": len(selected), "reachable_instructions": len(opcodes),
            "loaded_examples": len(receipt["observations"]), "relocations_outside_entry": len(entry["relocations"])}


def queue():
    """Validate the complete observed directed queue traces and reconcile finite state counts."""
    receipt, directory = get(52)
    assert sha256(raw(directory + "generated/Queue.tla")).hexdigest() == receipt["model_sha256"]
    assert sum(receipt["graph"]["actions"].values()) == receipt["graph"]["edges"]
    sample = receipt["native"]["O0"]
    assert sample["tail"][2][5][1] == 0 and sample["tail"][4][5][1] == 2
    for winner, row in sample["forced"].items():
        acquired, parked = row["take"]
        assert acquired[1] == int(winner) and acquired[3] == ["Taken", 2] and parked[3] == ["Waiting", 2]
        assert row["directed"][-1][3] == ["Stale", 0] and row["directed"][-1][4] == row["directed"][-1][5]
        assert row["finish"][-1][-1][7] == [2, 3]
    assert receipt["tlc"]["slot_only"]["exit"] != 0 and receipt["tlc"]["no_resolution"]["exit"] != 0
    return {"states": receipt["graph"]["states"], "forced_consumer_orders": len(sample["forced"])}


def transfers():
    """Recount full command choices and check quota reconstruction in each threaded observation."""
    receipt, directory = get(53)
    assert sha256(raw(directory + "generated/Transfers.tla")).hexdigest() == receipt["model_sha256"]
    checked = receipt["logical_counts"]
    assert checked["first"] + checked["replay"] + checked["initial"] == receipt["tlc"]["safety"]["generated"]
    assert checked["first"] + checked["replay"] == 6 * receipt["tlc"]["safety"]["distinct"]
    assert sum(checked[f"reply_{n}"] for n in range(1, 7)) == checked["first"]
    orders = receipt["native"]["O0"]["histories"]
    checked_steps = 0
    for history in orders.values():
        for row in history:
            _, use, _, group, left, status, charges, spent, origin, _ = row["after"]
            expected = [sum(a for a, site in zip(use, origin, strict=True) if site == g) for g in (1, 2)]
            assert expected == spent
            assert charges[1:] == [spent[g - 1] + sum(a for a, site, closed in zip(left, group, status, strict=True)
                                                     if not closed and site == g) for g in (1, 2)]
            assert charges[0] == sum(charges[1:])
            if row["replayed"]:
                assert row["before"] == row["after"]
            checked_steps += 1
    replays = json.loads(raw(directory + "liveness-replays.json"))
    assert all(any("Stuttering" in line for line in row["witness"]) for row in replays["runs"].values())
    return {"initial": checked["initial"], "first": checked["first"], "replay": checked["replay"],
            "threaded_steps_checked": checked_steps}


def payments():
    """Recompute monetary value from each independent committed store's observed history."""
    receipt, directory = get(54)
    assert sha256(raw(directory + "generated/Payment.tla")).hexdigest() == receipt["model_sha256"]
    checked, cuts = 0, 0
    for scenario in receipt["native"]["O0"].values():
        for row in scenario["steps"]:
            after = row["after"]
            s, b, _, wallet, bank, escrow, stage, verdict, *_ = after["state"]
            left, right = after["histories"]
            assert (wallet, escrow, bank) == (s + sum(ev[1] for ev in left), sum(ev[2] for ev in left),
                                             b + sum(ev[1] for ev in right))
            assert wallet + bank + (0 if verdict == 1 else escrow) == s + b
            if row["cut"] == "before":
                assert row["before"] == after
            cuts += row["cut"] is not None
            checked += 1
    assert "Back to state" in "\n".join(receipt["tlc"]["no_reply"]["witness"])
    return {"scenarios": len(receipt["native"]["O0"]), "observations": checked, "exit_cuts": cuts}


def scheduler():
    """Check key split-step observations and the identity of the instantiated concrete model."""
    receipt, directory = get(55)
    assert sha256(raw(directory + "generated/Concrete.tla")).hexdigest() == receipt["model_sha256"]
    assert raw(directory + "generated/Abstract.tla") == raw(directory + "Abstract.tla")
    pairs = receipt["native"]["O0"]["paired_commit"]
    assert pairs[0]["before"][0][5] == 0 and pairs[1]["before"][0][5] == 1
    assert pairs[0]["before"][0][:5] == pairs[1]["before"][0][:5]
    assert pairs[0]["after"][0][0] == 3 and pairs[1]["after"][0][0] == 0
    ends = receipt["counterexample_endpoints"]
    assert ends["duplicate"][0][1] == ends["duplicate"][1][1] != 0
    assert any(row[0] == 6 and row[8] == 0 for row in ends["early"])
    assert any(row[0] == 2 and row[5] == 0 and row[9] == 1 for row in ends["lost"])
    return {"states": receipt["graph"]["states"], "exact_pending_commit_pair": True,
            "concrete_counterexample_endpoints": len(ends)}


def main():
    """Preserve scoped dispositions and explicit measure boundaries for the claim cohort."""
    audited = dict(zip(DIRECTIONS, (sort_frame(), reversal(), avl(), quotas(), account(), divide(), linked(),
                                    queue(), transfers(), payments(), scheduler()), strict=True))
    print(json.dumps({"pin": PIN, "python": platform.python_version(), "checks": audited, "exact_inputs": INPUTS,
                      "git": subprocess.check_output(["git", "--version"], text=True).strip()}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
