"""Fixed-case oracle independent of the replay generator and matching code."""
from collections import Counter
import json
from pathlib import Path
import sys


def audit(rows):
    expected = {}
    for phase, code in zip(("current", "expired", "rotated", "revoked", "fresh"), "AAAAB"):
        for binding in range(2):
            for names in ("ve", "v", "e", "vv", "vex", ""):
                roles = [{"v": "value", "e": "error", "x": "extra"}[n] for n in names]
                usable = phase in ("current", "fresh") and not binding
                matched = [r if usable and r != "extra" else None for r in roles]
                expected[phase, binding, tuple(code+r for r in roles)] = (
                    matched, bool(usable and names == "ve"))
    for case, key in [("wrong-query", "query"), ("wrong-subject", "subject"),
                      ("corrupt", "bad"), ("changed-set", "roster")]:
        expected[case, 0, ("Bvalue-"+key, "Berror")] = ([None, "error"], False)
    expected["mixed", 0, ("Avalue", "Berror")] = ([None, "error"], False)
    expected["missing-list", 0, ("Bvalue", "Berror")] = ([None, None], False)
    expected["rebound", 1, ("Bvalue-new", "Berror-new")] = (["value", "error"], True)
    expected["partial-rebind", 1, ("Bvalue-new", "Berror")] = (["value", None], False)
    for row in rows:
        phase = row["phase"]
        assert row["root"] == ("A" if phase in ("current", "expired", "revoked") else "B")
        assert row["crl"] == {"revoked": "revoked", "missing-list": "missing"}.get(phase, "clear")
        assert row["year"] == 2030 + (phase == "expired")
        key = phase, row["target"], tuple(a+b for a, b in row["offered"])
        assert key in expected and expected.pop(key) == (row["matched"], row["complete"])
    assert not expected
    return Counter(r["phase"] for r in rows if r["complete"])


if not __debug__:
    sys.exit("Assertions required")
rows = json.loads(Path(sys.argv[1]).read_text())["rows"]
print(len(rows), audit(rows))
for mutation in (rows[1:], rows+[rows[0]], [dict(rows[0], complete=False)]+rows[1:],
                 [dict(rows[0], offered=[["B", "value"], ["B", "error"]])]+rows[1:]):
    try:
        audit(mutation)
    except AssertionError:
        continue
    sys.exit("missed mutation")
