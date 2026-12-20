"""Independently reconstruct the ordered P01–P05 result streams and compare archived receipts."""

from collections import Counter
from hashlib import sha256
from itertools import combinations, combinations_with_replacement, permutations, product
import json
from pathlib import Path
import platform
import struct
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "16aa9067541d375550ce22b642ab6715c8207c6d"
RT = "research/formal-verification/RT-07"
I32_MIN, I32_MAX = -(2**31), 2**31 - 1


def read(path):
    """Read bytes at the audit revision, independent of working-tree changes."""
    return subprocess.check_output(("git", "-C", str(ROOT), "show", f"{PIN}:{path}"), timeout=30)


def snapshot_rows():
    """Construct interval triples in the capture order from legal interval pairs."""
    patterns = ((8, 1, 0), (0,) * 8, tuple(range(8)), tuple((i * 89 + 19) % 256 for i in range(8)))
    for pattern in patterns:
        size = len(pattern)
        for src, dst in product(range(size + 1), repeat=2):
            for length in range(size - max(src, dst) + 1):
                yield pattern, src, dst, length


def snapshot(shifted):
    """Compare immutable slices for data and separate scratch effects."""
    digest = sha256()
    counts = Counter()
    witness = None
    for pattern, src, dst, length in snapshot_rows():
        entry = (*pattern, 251)
        kept = entry[src:src + length]
        expected = entry[:dst] + kept + entry[dst + length:]
        target = dst + shifted
        output = entry[:target] + kept + entry[target + length:]
        stage = kept + (252,) * (len(entry) - length)
        counts.update({
            "cases": 1, "wrong_result": output != expected,
            "destination_failures": output[dst:dst + length] != kept,
            "frame_failures": output[:dst] + output[dst + length:] != entry[:dst] + entry[dst + length:],
            "padding_changed": output[-1] != entry[-1],
        })
        if pattern == (8, 1, 0) and (src, dst, length) == (0, 1, 1):
            witness = {"initial": entry, "expected": expected, "observed": output}
        digest.update(bytes((len(pattern), src, dst, length, *entry, *output, *stage)))
    return {"counts": dict(counts), "dafny_input": witness, "null_empty": True,
            "output_sha256": digest.hexdigest()}


def small_sorted(length, alphabet):
    """Enumerate fixed-sum value frequencies in lexicographic expanded order."""
    if len(alphabet) == 1:
        yield (alphabet[0],) * length
        return
    for head in range(length, -1, -1):
        for remainder in small_sorted(length - head, alphabet[1:]):
            yield (alphabet[0],) * head + remainder


def search_rows():
    """Generate sorted vectors with count vectors followed by the declared edge inputs."""
    for length in range(9):
        for array in small_sorted(length, (-3, -1, 0, 1, 3)):
            for key in range(-4, 5):
                yield array, key
    for length in [2**power + delta for power in range(4, 11) for delta in (-1, 0)]:
        array = tuple(range(0, 2 * length, 2))
        for key in (-1, 0, 1, length - 1, length, 2 * length - 2, 2 * length - 1, 2 * length):
            yield array, key
    array = (I32_MIN, I32_MIN, -1, 0, I32_MAX, I32_MAX)
    for key in (I32_MIN, I32_MIN + 1, -1, 0, 1, I32_MAX - 1, I32_MAX):
        yield array, key


def selected_index(array, key, discard):
    """Recurse on relative slices and reconstruct the chosen absolute index."""
    if not array:
        return -1
    split = len(array) // 2
    chosen = array[split]
    if key == chosen:
        return split
    if key < chosen:
        return selected_index(array[:split], key, discard)
    if discard:
        return -1
    remainder = selected_index(array[split + 1:], key, discard)
    return -1 if remainder == -1 else split + 1 + remainder


def search(discard):
    """Hash outputs and test the signed hit/miss observation against linear membership."""
    inputs, outputs = sha256(), sha256()
    count = rejects = 0
    first = None
    for array, key in search_rows():
        inputs.update((" ".join(map(str, (key, *array))) + "\n").encode())
        index = selected_index(array, key, discard)
        outputs.update(index.to_bytes(8, "big", signed=True))
        count += 1
        if index >= 0:
            assert array[index] == key
        elif key in array:
            rejects += 1
            if first is None:
                first = {"values": array, "key": key, "observed": index,
                         "model": selected_index(array, key, False)}
    return ({"executions": count, "contract_failures": rejects, "first": first,
             "outputs_sha256": outputs.hexdigest()}, inputs.hexdigest())


def sort_arrays():
    """Use base-3 expansion to generate the small exhaustive arrays."""
    for width in range(7):
        for number in range(3**width):
            yield tuple((number // (3**i)) % 3 - 1 for i in reversed(range(width)))
    yield (I32_MAX, I32_MIN, 0, I32_MAX, I32_MIN, 1, -1, 0)
    yield tuple(reversed(range(16)))


def sort(duplicate):
    """Reconstruct every successive suffix using minimum-by-value/index selection."""
    digest = sha256()
    counts = Counter()
    first = None
    for array in sort_arrays():
        for start, end in combinations_with_replacement(range(len(array) + 1), 2):
            source = array[start:end]
            suffix = list(source)
            fixed = []
            wanted = sorted(suffix)
            for budget in range(len(source) + 1):
                actual = tuple(fixed + suffix)
                finished = not suffix
                preserves = Counter(actual) == Counter(source)
                outside = array[:start] + actual + array[end:]
                assert fixed == sorted(fixed) and (not fixed or not suffix or fixed[-1] <= min(suffix))
                if not duplicate:
                    assert preserves and fixed == wanted[:budget]
                if not preserves and first is None:
                    first = {"entry": array, "start": start, "length": len(source), "passes": budget,
                             "observed": outside, "correct_range": wanted}
                counts.update({
                    "executions": 1, "complete": finished, "proper_prefix": not finished,
                    "multiplicity_failures": not preserves,
                    "complete_multiplicity_failures": finished and not preserves,
                })
                digest.update(struct.pack(f">4I{len(array)}i", len(array), start, end, budget, *outside))
                if suffix:
                    low, index = min((value, index) for index, value in enumerate(suffix))
                    head = suffix.pop(0)
                    if index:
                        suffix[index - 1] = low if duplicate else head
                    fixed.append(low)
    return {"counts": dict(counts), "first_fault": first, "result_sha256": digest.hexdigest()}


def partial_bijections(size):
    """Generate maps by picking active sources and an ordered list of distinct targets."""
    result = []
    for width in range(size + 1):
        for sources in combinations(range(size), width):
            for targets in permutations(range(size), width):
                map_out = dict(zip(sources, targets, strict=True))
                result.append(tuple(map_out.get(i, -1) for i in range(size)))
    return sorted(result)


def cells(forward, backward):
    """Serialize the two independent link fields for each vertex."""
    return tuple(field for pair in zip(backward, forward, strict=True) for field in pair)


def links(label):
    """Compute expected write sets from outgoing and incoming edge maps."""
    result = sha256()
    counts = Counter()
    first = None
    for size in (3, 4, 5):
        for forward in partial_bijections(size):
            backward = tuple(forward.index(i) if i in forward else -1 for i in range(size))
            initial = cells(forward, backward)
            for left, right, other in permutations(range(size), 3):
                if forward[left] != -1 or backward[right] != -1:
                    continue
                required = list(initial)
                required[2 * left + 1], required[2 * right] = right, left
                actual = required.copy()
                if label == "unilateral":
                    actual[2 * right] = -1
                if label == "delete_unrelated" and forward[other] >= 0:
                    actual[2 * other + 1] = -1
                    actual[2 * forward[other]] = -1
                created = list(zip(actual[1::2], actual[::2], strict=True))
                outgoing = {(source, pair[0]) for source, pair in enumerate(created) if pair[0] >= 0}
                incoming = {(pair[1], target) for target, pair in enumerate(created) if pair[1] >= 0}
                changes = {i for i, (a, b) in enumerate(zip(actual, initial, strict=True)) if a != b}
                counts.update({
                    "cases": 1, f"cases_len_{size}": 1, "exact_result_failures": actual != required,
                    "reciprocity_failures": outgoing != incoming,
                    "frame_failures": bool(changes - {2 * left + 1, 2 * right}),
                    "endpoint_failures": actual[2 * left + 1] != right or actual[2 * right] != left,
                })
                if actual != required and first is None:
                    first = {"initial": initial, "left": left, "right": right, "unrelated": other,
                             "expected": required, "observed": actual}
                result.update(struct.pack(f">{len(actual)}q", *actual))
    return {"counts": dict(counts), "first_failure": first, "result_words_sha256": result.hexdigest()}


def tree_words():
    """Generate ordered tree postfix words bottom-up, followed by the long right combs."""
    layers = [[b"0"]]
    for size in range(1, 9):
        layers.append([left + right + b"1" for left_size in range(size)
                       for left in layers[left_size] for right in layers[size - 1 - left_size]])
    for layer in layers:
        yield from layer
    for depth in (16, 32, 64, 128, 256):
        yield b"0" * (depth + 1) + b"1" * depth


def flat_tree(word, pad):
    """Fold the postfix grammar into physical cells, a node count and a left depth."""
    arena = [-1, -1] * pad
    stack = []
    for symbol in word:
        if symbol == ord("0"):
            stack.append((-1, 0, 0))
        else:
            right, right_count, _ = stack.pop()
            left, left_count, left_depth = stack.pop()
            index = len(arena) // 2
            arena.extend((left, right))
            stack.append((index, 1 + left_count + right_count, left_depth + 1))
    (root, count, depth), = stack
    return arena, root, count, depth


def count_tree(wrong_child):
    """Compare postorder input and count streams with an independent iterative fold."""
    inputs, outputs = sha256(), sha256()
    observed = Counter()
    first = None
    for word, pad in product(tree_words(), (0, 2)):
        arena, root, count, depth = flat_tree(word, pad)
        result = 2**depth - 1 if wrong_child else count
        inputs.update(struct.pack(f">{len(arena) + 3}q", pad, root, len(arena), *arena))
        outputs.update(result.to_bytes(8, "big"))
        observed.update({"cases": 1, "null_empty_inputs": not arena,
                         "deep_inputs": count > 8, "wrong_counts": count != result})
        if count != result and first is None:
            first = {"cells": arena, "root": root, "expected": count, "observed": result}
    return dict(observed) | {"first_wrong_count": first, "inputs_sha256": inputs.hexdigest(),
                             "counts_sha256": outputs.hexdigest()}


def equivalent(actual, expected, label):
    """Compare full projections, including exact-order digests and witness values."""
    assert json.dumps(actual, sort_keys=True) == json.dumps(expected, sort_keys=True), label


def main():
    """Compare every result-bearing subject at both archived optimization profiles."""
    reference_search, input_hash = search(False)
    discard_search, discard_inputs = search(True)
    assert input_hash == discard_inputs
    workloads = {
        "P01-SNAPSHOT-FAULT": ("variants", {"reference": snapshot(False), "shifted": snapshot(True)}),
        "P02-NATIVE-SEARCH": ("cases", {"reference": reference_search, "discard_lower": discard_search}),
        "P03-NATIVE-SORT": ("variants", {"reference": sort(False), "duplicate_write": sort(True)}),
        "P04-NATIVE-LINK": ("variants", {label: links(label) for label in ("reference", "unilateral", "delete_unrelated")}),
        "P05-NATIVE-TREE": ("runs", {"reference": count_tree(False), "wrong_child": count_tree(True)}),
    }
    evidence = {}
    total = 0
    for name, (key, variants) in workloads.items():
        path = f"{RT}/DAFNY-{name}-01/evidence.json"
        raw = read(path)
        document = json.loads(raw)
        for source, expected in document["source_sha256"].items():
            assert sha256(read(source)).hexdigest() == expected, source
        for label, projection in variants.items():
            rows = document[key][label]["native"]
            assert set(rows) == {"0", "3"}
            for optimization, observed in rows.items():
                equivalent(projection, observed, (name, label, optimization))
                counts = projection.get("counts", projection)
                total += counts.get("executions", counts.get("cases"))
        evidence[name] = {"receipt": path, "sha256": sha256(raw).hexdigest(), "checked_variants": variants}
        if name == "P02-NATIVE-SEARCH":
            equivalent(input_hash, document["model"]["inputs_sha256"], "P02 input digest")
            stall = document[key]["stalled_lower"]["native"]
            assert stall["0"] == stall["3"] == {"deadline_ms": 1000, "key": 2,
                                               "termination": "deadline-after-native-entry", "values": [1]}
            evidence[name]["archived_timeout_only"] = stall
    assert total == 465048
    print(json.dumps({"revision": PIN, "python": platform.python_version(),
                      "auditor_sha256": sha256(Path(__file__).read_bytes()).hexdigest(),
                      "enumerated_observations": total, "cases": evidence}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
