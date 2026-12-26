"""Independent literal byte and outcome ledger. Neither parser is imported."""
import json
from pathlib import Path
import sys
from pin import provenance

# Prefix 01:A LF followed by the literal suffix below.
# Columns are fixture, suffix hex, physical count, legacy B/X decisions, strict reason.
LEDGER = [
    ("clean", "30323a420a", 2, "RC", "CLEAN"),
    ("missing-lf", "30323a42", 2, "RC", "INCOMPLETE"),
    ("partial", "30323a", 2, "CC", "INCOMPLETE"),
    ("conflict-bx", "30323a420a30323a580a", 3, "CR", "CONFLICTING_ID"),
    ("conflict-xb", "30323a580a30323a420a", 3, "RC", "CONFLICTING_ID"),
    ("identical", "30323a420a30323a420a", 3, "RC", "DUPLICATE"),
]
CODES = dict(R="RETAINED", C="CONFLICT", Q="QUARANTINE")


class Rejection(Exception):
    pass


def expected(meta):
    queries = ["02:B", "02:X"]
    request = dict(generation=2, policy="reconstruct", queries=queries)
    for name, suffix, count, decisions, status in LEDGER:
        data = "30313a410a" + suffix
        for worker in ("../OS-06-APPEND-C1/worker.py", "strict.py"):
            original = worker != "strict.py"
            rejected = not original and status != "CLEAN"
            head = dict(restored=count if original else (None if rejected else 2))
            if not original:
                head["status"] = status
            outputs = [head]
            for q, code in zip(queries, decisions if original else ("QQ" if rejected else "RC")):
                answer = dict(request=q, verdict=CODES[code])
                if original:
                    answer["counter"] = count
                outputs.append(answer)
            stdout = "".join(json.dumps(x, sort_keys=True) + "\n" for x in outputs)
            yield dict(meta, case=name, worker=worker, request=request, seals=15,
                       before=data, after=data, exit=20 if rejected else 0, stderr="", stdout=stdout)


def verify(lines, meta):
    if len(lines) != 12:
        raise Rejection("length")
    for i, wanted in enumerate(expected(meta), 1):
        if lines[i-1] != json.dumps(wanted, sort_keys=True):
            raise Rejection(f"record {i}")


def controls(lines):
    yield "omit", lines[1:], "length"
    yield "duplicate", lines + lines[-1:], "length"
    yield "order", [lines[1], lines[0]] + lines[2:], "record 1"
    for label, n, field, value in [
        ("revision", 1, "revision", "0"*40),
        ("subject", 2, "worker", "../OS-06-APPEND-C1/worker.py"),
        ("unsealed", 3, "seals", 0),
        ("silently-completed", 4, "before", json.loads(lines[0])["before"]),
        ("lost-refusal", 6, "exit", 0),
        ("order-insensitive", 7, "stdout", json.loads(lines[8])["stdout"]),
        ("false-success", 8, "stdout", json.loads(lines[7])["stdout"].replace("QUARANTINE", "RETAINED", 1)),
        ("append", 10, "after", json.loads(lines[9])["after"]+"30333a430a"),
        ("wrong-reason", 12, "stdout", json.loads(lines[11])["stdout"].replace("DUPLICATE", "CONFLICTING_ID")),
    ]:
        changed = lines.copy()
        row = json.loads(changed[n-1])
        row[field] = value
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
        except Rejection as error:
            result = str(error)
        else:
            result = "accepted"
        checks.append(result == required)
        print(json.dumps(dict(control=label, result=result, required=required)), flush=True)
    if len(checks) != 12 or not all(checks):
        raise SystemExit("Control failure")
