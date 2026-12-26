"""Tabulated prefix and recovery oracle. Do not import either process implementation."""
import json
from pathlib import Path
import sys
from pin import provenance

# Cut -> exit, externally visible record count, delivered acknowledgement count.
CUTS = {"before": (41, 2, 2), "after": (42, 3, 2), "replied": (43, 3, 3)}
# Values are restored count, final count, exact and conflicting results.
OUTCOMES = {
    "cold": (0, 0, "AMBIGUOUS", "AMBIGUOUS"),
    "checkpoint": (1, 1, "AMBIGUOUS", "AMBIGUOUS"),
    "reconstruct": {
        "before": (2, 3, "APPLIED", "CONFLICT"),
        "after": (3, 3, "RETAINED", "CONFLICT"),
        "replied": (3, 3, "RETAINED", "CONFLICT"),
    }
}
INPUT = ["01:A", "02:B", "03:C"]
PREFIX = {2: "01:A\n02:B\n", 3: "01:A\n02:B\n03:C\n"}


class Mismatch(Exception):
    pass


def output(*lines):
    return "".join(json.dumps(line, sort_keys=True) + "\n" for line in lines)


def expected(meta):
    for policy, ledger in OUTCOMES.items():
        for cut, (code, effects, replies) in CUTS.items():
            common = dict(meta, policy=policy, cut=cut, snapshot="1", stderr="")
            acks = [dict(ack=INPUT[i], counter=i+1) for i in range(replies)]
            yield dict(common, request=dict(generation=1, requests=INPUT, cut=cut),
                       exit=code, effects=PREFIX[effects], stdout=output(*acks))
            restored, final, exact, conflict = ledger[cut] if isinstance(ledger, dict) else ledger
            response = output(dict(restored=restored),
                              dict(request="03:C", verdict=exact, counter=final),
                              dict(request="03:X", verdict=conflict, counter=final))
            yield dict(common, request=dict(generation=2, policy=policy, queries=["03:C", "03:X"]),
                       exit=0, effects=PREFIX[max(final, effects)], stdout=response)


def verify(lines, meta):
    if len(lines) != 18:
        raise Mismatch("length")
    for i, row in enumerate(expected(meta)):
        if lines[i] != json.dumps(row, sort_keys=True):
            raise Mismatch(f"record {i+1}")


def controls(lines):
    yield "omit", lines[:-1], "length"
    yield "duplicate", lines + lines[:1], "length"
    yield "order", [lines[1], lines[0]] + lines[2:], "record 1"
    for label, n, key, value in [
        ("revision", 1, "revision", "0"*40),
        ("policy", 2, "policy", "checkpoint"),
        ("wrong-cut", 3, "cut", "before"),
        ("false-reply", 3, "stdout", json.loads(lines[4])["stdout"]),
        ("checkpoint", 8, "snapshot", "2"),
        ("lost-effect", 15, "effects", PREFIX[2]),
        ("duplicated-effect", 16, "effects", PREFIX[3]+"03:C\n"),
        ("wrong-subject", 16, "request", dict(generation=2, policy="reconstruct",
                                              queries=["03:X", "03:C"])),
        ("false-success", 16, "stdout", json.loads(lines[15])["stdout"].replace("CONFLICT", "APPLIED")),
        ("wrong-exit", 17, "exit", 42),
    ]:
        changed = lines.copy()
        row = json.loads(changed[n-1])
        row[key] = value
        changed[n-1] = json.dumps(row, sort_keys=True)
        yield label, changed, f"record {n}"


if __name__ == "__main__":
    meta = provenance()
    lines = Path(sys.argv[1]).read_text().splitlines()
    verify(lines, meta)
    print(json.dumps(dict(clean="accepted", records=len(lines))), flush=True)
    checks = []
    for label, changed, required in controls(lines):
        try:
            verify(changed, meta)
        except Mismatch as error:
            result = str(error)
        else:
            result = "accepted"
        checks.append(result == required)
        print(json.dumps(dict(control=label, result=result, required=required)), flush=True)
    if len(checks) != 13 or not all(checks):
        raise SystemExit("Control failure")
