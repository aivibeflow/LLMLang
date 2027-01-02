"""Check recorded outcomes against the protocol, without invoking the probe."""
from collections import Counter
from pathlib import Path
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
PIN = "e62d542a0e9ac2865edc5a5a09f1de17527d754e"


def audit(raw):
    rows = iter(line for line in raw.splitlines() if line)
    totals = Counter()
    for opt in (0, 3):
        assert next(rows) == f"OPT {opt}"
        assert next(rows) == "running 1 test"
        end = {}
        for arm in ("early", "late", "partial", "after", "after_partial"):
            assert next(rows) == f"BEGIN {arm}"
            delivered = arm.startswith("after")
            early = arm == "early"
            events = ["entered", "denied"]
            if early:
                events += ["ack", "repeat", "denied2"]
            elif delivered:
                events += ["AZ" if arm == "after" else "errorAZ", "ack", "repeat", "duplicate"]
            else:
                events += ["ack", "repeat", "unavailable", "discarded"]
            events += ["settled", "old", "BCD"]
            polls, delegates, order = [], [], []
            held, results = 3, []
            while True:
                line = next(rows)
                if line.startswith("END "):
                    break
                kind, key, *fields = line.split()
                order.append(key)
                if kind == "E":
                    assert events.pop(0) == key
                    if key in ("AZ", "errorAZ"):
                        held = 0
                        results.append(len(b"AZ"))
                    if key == "unavailable" or (early and key == "settled"):
                        held = 0
                    if key == "BCD":
                        results.append(len(b"BCD"))
                    spent = sum(results)
                    assert held + spent <= 5
                    assert list(map(int, fields)) == [held, spent, spent, len(results)]
                    continue
                tid, start, stop, *data = fields
                assert re.fullmatch(r"ThreadId\(\d+\)", tid)
                assert end.get(tid, 0) <= int(start) <= int(stop)
                end[tid] = int(stop)
                totals[kind + key] += 1
                totals[kind + key + "_ns"] += int(stop) - int(start)
                if kind == "P":
                    ready, = data
                    polls.append((key, tid, ready))
                else:
                    assert kind == "D"
                    payload, prefix, size, before, after = data
                    assert size == "8192" and int(before) in range(4) and int(after) in (1, 3)
                    assert tid != polls[0][1]
                    delegates.append((key, payload, prefix))
                    totals["udp"] += len(payload)
            assert not events
            assert delegates == [("A:1", "AZxy", "2"), ("B:3", "BCDz", "3")]
            assert order.index("denied") < order.index("A:1") < order.index("settled")
            assert order.index("old") < order.index("B:3") < order.index("BCD")
            assert (order.index("ack") < order.index("A:1")) == early
            t = polls[0][1]
            expected = [("A", t, "false"), ("B", t, "false")]
            if not early:
                expected.append(("A", t, "true"))
            assert polls == expected + [("B", t, "false"), ("B", t, "true")]
            assert line == ("END 2 1 3 1" if delivered else "END 0 0 3 1")
            totals["logical"] += sum(results)
            totals["arms"] += 1
        assert next(rows) == "."
        assert next(rows).startswith("test result: ok. 1 passed; 0 failed;")
    assert next(rows, None) is None
    return totals


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("enable Python assertions")
    manifest = subprocess.check_output(
        ["git", "show", PIN + ":./inputs.sha256"], cwd=HERE)
    subprocess.run(["sha256sum", "-c", "-"], cwd=HERE, input=manifest, check=True)
    raw = Path(sys.argv[1]).read_text()
    print(audit(raw))
    for old, new in [
        ("E denied 3 0 0 0\n", ""),
        ("E denied 3 0 0 0\n", "E denied 3 0 0 0\n" * 2),
        ("D A:1", "D B:3"), ("P A", "P B"), ("E ack 3", "E ack 0"),
        ("E duplicate 0 2", "E duplicate 0 4"), ("AZxy 2", "AZxy 4"),
        ("OPT 3", "OPT 0"), ("8192", "4096"),
    ]:
        assert old in raw
        try:
            audit(raw.replace(old, new, 1))
        except (AssertionError, StopIteration, ValueError):
            continue
        raise AssertionError((old, new))
    print("9 corruptions rejected")
