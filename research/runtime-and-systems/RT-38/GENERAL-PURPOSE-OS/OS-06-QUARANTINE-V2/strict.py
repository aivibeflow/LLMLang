"""Read-only recovery admission for the frozen two-digit, one-letter record format."""
import json
import os
import re
import sys


def classify(raw):
    committed = {}
    while raw:
        line, end, raw = raw.partition(b"\n")
        if not end:
            return "INCOMPLETE", {}
        if not re.fullmatch(rb"[0-9]{2}:[A-Z]", line):
            return "FORMAT", {}
        key, value = line.decode("ascii").split(":")
        if key in committed:
            return ("DUPLICATE" if value == committed[key] else "CONFLICTING_ID"), {}
        committed[key] = value
    return "CLEAN", committed


if __name__ == "__main__":
    fd = int(sys.argv[1])
    request = json.load(sys.stdin)
    status, ledger = classify(os.pread(fd, os.fstat(fd).st_size, 0))
    ok = status == "CLEAN"
    print(json.dumps(dict(status=status, restored=len(ledger) if ok else None), sort_keys=True))
    for query in request["queries"]:
        key, value = query.split(":")
        if not ok:
            verdict = "QUARANTINE"
        elif key not in ledger:
            verdict = "ABSENT"
        else:
            verdict = "RETAINED" if ledger[key] == value else "CONFLICT"
        print(json.dumps(dict(request=query, verdict=verdict), sort_keys=True))
    sys.exit(0 if ok else 20)
