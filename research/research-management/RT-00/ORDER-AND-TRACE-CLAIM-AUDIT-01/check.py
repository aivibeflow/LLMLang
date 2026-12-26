"""Cross-check receipt identities, milestones and finite stream predictions for T40, T41 and T43."""

from collections import Counter
from functools import cache
from hashlib import sha256
from itertools import accumulate, product
import json
from math import comb
import platform
import re
import subprocess

PIN = "5c2e84b2a8c1ac81a21c18a2d2b6df30998f2e26"
ROOT = "research/language-design/RT-01/"
IDENTITIES = {}


@cache
def raw(path):
    """Read one immutable blob and record its exact Git and byte identities."""
    target = f"{PIN}:{path}"
    data = subprocess.check_output(["git", "show", target])
    identity = subprocess.check_output(["git", "rev-parse", "--verify", target], text=True).strip()
    IDENTITIES[path] = {"blob": identity, "sha256": sha256(data).hexdigest()}
    return data


def subject(name):
    """Check each receipt source digest against the pinned tree before inspecting claims."""
    raw(ROOT + "RT-01-" + name + ".md")
    report = json.loads(raw(ROOT + name + "-01/evidence.json"))
    for path, digest in report["sources_sha256"].items():
        assert sha256(raw(path)).hexdigest() == digest, path
    return report


def line(result):
    """Encode the declared observation record, including its newline boundary."""
    return json.dumps(result, sort_keys=True, separators=(",", ":")).encode() + b"\n"


def checkout():
    """Reconcile order effects, both TLC witness endpoints and exact generated model bytes."""
    name = "T40-DISTRIBUTED-ORDER"
    receipt = subject(name)
    prefix = ROOT + name + "-01/generated/"
    assert sha256(raw(prefix + "Order.tla")).hexdigest() == receipt["model_sha256"]
    graph = receipt["graph"]
    assert sum(graph["by_operation"].values()) == graph["edges"] == graph["edge_rows"] == 5980
    assert receipt["tlc"]["safety"]["exit"] == receipt["tlc"]["progress"]["exit"] == 0
    assert receipt["tlc"]["safety"]["distinct"] == receipt["tlc"]["progress"]["distinct"] == graph["states"] == 2427
    for case, expected in (("worker_key", 12), ("no_receipt", 13)):
        assert receipt["tlc"][case]["exit"] == expected
        config = raw(prefix + case + ".cfg").decode()
        assert ("WorkerScoped = TRUE" in config) == (case == "worker_key")
        assert ("FairReceipt = FALSE" in config) == (case == "no_receipt")
    double = "\n".join(receipt["tlc"]["worker_key"]["witness"])
    assert double.count("dispatches = {1, 2}") == 1
    assert re.search(r"State \d+: <Dispatch[^\n]*>\n(?:[^\n]+\n)*[^\n]*dispatches = \{1, 2\}", double)
    unfair = "\n".join(receipt["tlc"]["no_receipt"]["witness"])
    tail = unfair.rsplit("State ", 2)[-2]
    assert "reply_ready = TRUE" in tail and "terminal = 0" in tail and unfair.endswith("Stuttering")
    observations = {}
    for cash, record in sorted(receipt["runtime"].items()):
        log = [(kind, json.loads(payload)) for kind, payload in record["applied_log"]]
        quantity, total = log[0][1]
        assert quantity * 3 == total
        sufficient = int(cash) >= total
        terminal = "Fulfilled" if sufficient else "Cancelled"
        verb = "Commit" if sufficient else "Abort"
        assert [kind for kind, _ in log] == ["Submit", "Vote", "Vote", "Decision", "Ack", "Ack", terminal]
        assert log[1:4] == [("Vote", [1, 1]), ("Vote", [2, int(sufficient)]), ("Decision", verb)]
        assert log[4:6] == [("Ack", [1, verb]), ("Ack", [2, verb])]
        assert record["membership"] == {"duplicate_only": False, "joint": True}
        effect = record["durable_settlement"]
        assert effect["result"] == verb
        assert len(record["dispatches"]) == int(sufficient)
        for balance, credit, node in zip((2, int(cash)), (quantity, total), effect["local"], strict=True):
            expected = [balance - credit, 0, credit] if sufficient else [balance, 0, 0]
            assert node[:3] == expected
        if sufficient:
            _, dispatched, returned = record["dispatches"][0]
            assert (dispatched, returned) == (quantity, log[-1][1][-1])
            initial, stale, continued = [event[2] for event in record["shipment"]]
            assert continued == initial == ["Receipt", returned] and stale == ["Fenced"]
        else:
            assert not record["shipment"] and log[-1][1] == []
        observations[cash] = {"status": terminal, "journal_records": len(log), "dispatches": len(record["dispatches"])}
    return {"state_count": graph["states"], "labeled_edges": graph["edges"], "durable": observations,
            "controls": ["worker-scoped double dispatch", "stuttering with receipt available"]}


def ordered_sum():
    """Predict every stream record using a separately expressed prefix-sum and modulo rule."""
    receipt = subject("T41-CHECKED-ARRAY-SUM")
    low, high = -(2 ** 63), 2 ** 63 - 1
    counts, reference, wrapping = Counter(), sha256(), sha256()
    alphabet = receipt["alphabet"]
    assert alphabet == [low, low + 1, -2, -1, 0, 1, 2, high - 1, high]
    for length in range(5):
        for items in product(alphabet, repeat=length):
            scans = list(accumulate(items, initial=0))
            good = all(low <= prefix <= high for prefix in scans)
            fault = next((n for n, prefix in enumerate(scans) if prefix < low or prefix > high), 0)
            expected = ["Sum", scans[-1]] if good else ["Overflow", fault - 1]
            traversed = length if good else fault
            modular = ["Sum", ((scans[-1] + 2 ** 63) & (2 ** 64 - 1)) - 2 ** 63]
            for stream, result in ((reference, expected), (wrapping, modular)):
                stream.update(line([items, expected, list(range(traversed)), result]))
            counts["cases"] += 1
            counts["expected_" + expected[0]] += 1
            counts["overflow_with_in_range_final_sum"] += not good and low <= scans[-1] <= high
    assert counts["cases"] == sum(len(alphabet) ** n for n in range(5))
    for name, report in receipt["variants"].items():
        for profile in report["observations"].values():
            assert profile["counts"] == counts | {"disagreements": 0 if name == "reference" else counts["expected_Overflow"]}
            expected_guard = "Overflow(1)" if name == "reference" else "SIGSEGV"
            assert profile["guard"] == {"upper": expected_guard, "lower": expected_guard}
            assert profile["stream_sha256"] == (reference if name == "reference" else wrapping).hexdigest()
    return {"per_build_counts": counts, "stream_digests_match": 4, "guard_status_records": 8}


def unsigned_search():
    """Recompute native probe predictions from linear match ranks, without loading the runner."""
    receipt = subject("T43-UNSIGNED-SEARCH")
    alphabet, keys = receipt["alphabet"], receipt["keys"]
    assert len(alphabet) == 9 and len(keys) == 15 and keys == sorted(set(keys))
    counts, predicted = Counter(), sha256()
    for length in range(6):
        for data in product(alphabet, repeat=length):
            if any(a > b for a, b in zip(data, data[1:])):
                continue
            for key in keys:
                first = sum(value < key for value in data)
                last = length - sum(value > key for value in data)
                offset, width = 0, length
                probes, answer = [], 2 ** 64 - 1
                while width:
                    middle = offset + width // 2
                    probes.append([offset, offset + width, middle])
                    if first <= middle < last:
                        answer = middle
                        break
                    if middle < first:
                        width, offset = offset + width - middle - 1, middle + 1
                    else:
                        width = middle - offset
                hit = last > first
                assert hit == (answer != 2 ** 64 - 1)
                counts["cases"] += 1
                counts["hits"] += hit
                counts["misses"] += not hit
                counts["duplicate_hits"] += last - first > 1
                counts["probes"] += len(probes)
                predicted.update(line([data, key, answer, probes]))
    assert counts["cases"] == len(keys) * sum(comb(len(alphabet) + n - 1, n) for n in range(6))
    for profile in receipt["builds"].values():
        assert profile["counts"] == counts and profile["observations_sha256"] == predicted.hexdigest()
        assert profile["stall"]["native"] == "deadline expired" and profile["stall"]["verified_repeated_interval"] == [0, 1]
    return {"per_build_counts": counts, "stream_digests_match": 2, "stall_reports": 2}


def main():
    """Save all observations and exact dependencies in a reproducible evidence record."""
    checks = {"T40": checkout(), "T41": ordered_sum(), "T43": unsigned_search()}
    print(json.dumps({"pin": PIN, "python": platform.python_version(), "checks": checks,
                      "git": subprocess.check_output(["git", "--version"], text=True).strip(),
                      "exact_inputs": IDENTITIES}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
