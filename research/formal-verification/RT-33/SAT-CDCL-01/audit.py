"""Independent replay of signed input semantics and trace invariants."""
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import re
import sys

if not __debug__:
    raise RuntimeError("assertions required")

# Expected signed requests in protocol order. The last field counts learned rows.
CASES = [
    ("empty", 0, [], 0),
    ("clash", 0, [[]], 0),
    ("duplicates", 1, [[1, 1]], 0),
    ("opposed", 1, [[1], [-1]], 0),
    ("four", 2, [[1, 2], [1, -2], [-1, 2], [-1, -2]], 1),
    ("root", 3, [[1, 3], [1, -3], [2, -2]], 1),
    ("jump", 4, [[1, 3, 4], [1, 3, -4], [2, -2]], 1),
]


def check(lines):
    rows = iter(lines)
    total = 0
    for name, n, db, count in CASES:
        assert next(rows) == f"input {name} {n} {db}"
        models = []
        for bits in product([False, True], repeat=n):
            if all(any(bits[abs(x)-1] == (x > 0) for x in row) for row in db):
                models.append(bits)
        for restart in ("false", "true"):
            answer = next(rows)
            head = f"{name} restart={restart} answer="
            assert answer.startswith(head)
            body = answer[len(head):]
            if not models:
                assert body == "none"
            else:
                assert body.startswith("some ")
                values = json.loads(body[5:])
                assert all(type(v) is bool for v in values) and tuple(values) in models
            for _ in range(count):
                event = re.fullmatch(r"  decisions=(\[.*?\]) learned=(\[.*?\]) keep=(\[.*?\])", next(rows))
                assert event
                trail, learned, keep = map(json.loads, event.groups())
                assert len(set(trail)) == len(trail) and set(trail) <= set(range(1, n+1))
                assert learned and len(set(learned)) == len(learned)
                assert set(learned) <= set(trail) and trail[:len(keep)] == keep
                assert all(any(m[i-1] for i in trail) for m in models)
                assert all(any(m[i-1] for i in learned) for m in models)
                if restart == "false":
                    assert set(learned) - set(keep) == {trail[-1]}
                else:
                    assert keep == []
                if name == "jump":
                    assert trail == [1, 2, 3] and set(learned) == {1, 3}
                    assert keep == ([1] if restart == "false" else [])
                total += 1
    assert list(rows) == ["bad model and false UNSAT rejected", "jump budget=0 UNKNOWN",
                          "jump budget=1 UNKNOWN", "jump budget=2 SAT",
                          "watch repair, retention, unit, satisfaction and conflict OK"]
    return total


def reject(lines):
    try:
        check(lines)
    except (AssertionError, StopIteration):
        return
    raise AssertionError("accepted altered output")


def audit(data):
    assert data["protocol"] == "944be025ea8410f39496ab6daf91c31becf9436f"
    assert data["extension"] == "c3547f544871012cf58fc4400b842ad7e22d6f13"
    assert data["lean"] == "db7f559d05795e7af52e42bc966c90240a39dcb9712161c54c97afa546e20c00"
    assert data["files"] == {p: sha256(Path(p).read_bytes()).hexdigest() for p in
                             ["../SAT-EXECUTABLE-01/Search.lean", "Main.lean", "CDCL.lean", "Watches.lean"]}
    proofs = {
        "Search": "exactDPLL complete accepted checker_spec backjump afterJump sameVerdict preserves refutation",
        "CDCL": "traceSound phase minimize progress jumpEquivalent deleteLearned exactCDCL equivalent checked restart_equivalent",
        "Watches": "watchEquivalent unitAgreement",
    }
    for module, names in proofs.items():
        namespace = "Sat" if module == "Search" else "Cdcl"
        expected = []
        for name in names.split():
            standard = "propext, Classical.choice, Quot.sound"
            if name in ("deleteLearned", "checker_spec"):
                standard = "propext, Quot.sound"
            expected.append(f"'{namespace}.{name}' depends on axioms: [{standard}]")
        assert data[module] == [0, expected]
    for mutation, needle in [("learning", "Blocks d (i :: j :: tail)"),
                             ("termination", "0 < 0"), ("trace", "learned := []")]:
        _, code, log = data[mutation]
        assert code == 1 and "error:" in log[0] and needle in "\n".join(log)
    code, lines = data["runner"]
    assert code == 0
    events = check(lines)
    reject(lines[1:])
    reject(lines[:1] + lines)
    reject([lines[1], lines[0]] + lines[2:])
    reject(["input empty 0 [[]]"] + lines[1:])
    reject([lines[0], "empty restart=false answer=none"] + lines[2:])
    reject([line.replace("learned=[3, 1]", "learned=[3]") for line in lines])
    print(f"{2*len(CASES)} answers, {events} events, 6 altered logs rejected, 3 kernel mutations rejected")


if __name__ == "__main__":
    audit(json.load(sys.stdin))
