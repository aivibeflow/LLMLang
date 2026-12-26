"""Accept a complete paired run and apply controls only to its actual bytes."""
import json
from pathlib import Path
import sys

from ledger import Ledger
from prepare import prepare, require


def verify(lines):
    markers = ["Starting test 0: Test that there are tests", "Starting test 1: DOMAINPAIR0001",
               "Starting test 3: Test all tests ran", "Test suite passed. 3 tests passed. 0 tests disabled.",
               "All is well in the universe"]
    observed = [s for s in lines if s.startswith(("Starting test ", "Test suite ", "All is well"))
                and not s.startswith("Starting test suite ")]
    require(observed == markers, observed)
    require(not any("FAILURES DETECTED" in s or "ALL tests not run" in s or
                    s.startswith("VKA ") for s in lines), "failed or unrelated test")
    rows = [i for i, s in enumerate(lines) if s.startswith("PAIR ")]
    require(rows and lines.index(markers[1]) < min(rows) and max(rows) < lines.index(markers[2]),
            "receipt boundary")
    return Ledger(lines).compare()


def controls(lines):
    def find(prefix):
        return next(i for i, line in enumerate(lines) if line.startswith(prefix))
    first = find("PAIR 0 2 cancel ")
    for edit in ("omit", "duplicate", "order", "policy", "pressure", "revoke", "owner",
                 "sibling", "reuse", "cookie", "summary"):
        changed = lines.copy()
        if edit == "omit":
            del changed[first]
        elif edit == "duplicate":
            changed.insert(first, lines[first])
        elif edit == "order":
            changed[first], changed[first + 1] = changed[first + 1], changed[first]
        elif edit == "summary":
            changed[find("Test suite passed.")] = "Test suite failed."
        else:
            prefix, field = {
                "policy": ("PAIR 1 0 begin ", 1),
                "pressure": ("PAIR 0 2 central ", 6),
                "revoke": ("PAIR 1 2 revoke ", 4),
                "owner": ("PAIR 1 3 open ", 2),
                "sibling": ("PAIR 1 1 reread ", 7),
                "reuse": ("PAIR 0 0 reuse ", 7),
                "cookie": ("PAIR 1 0 return ", 7),
            }[edit]
            i = find(prefix) + (2 if edit == "pressure" else 0)
            row = lines[i].split()
            if edit == "pressure":
                require(row[6] == "10", row)
                row[6] = "0"
            elif edit == "revoke":
                row[4] = lines[find("PAIR 1 1 partition ")].split()[5]
            else:
                row[field] = str(int(row[field]) ^ (4096 if edit in ("reuse", "sibling") else 1))
            changed[i] = " ".join(row)
        try:
            verify(changed)
        except ValueError:
            print(edit, "rejected")
        else:
            raise ValueError("accepted control " + edit)


def audit(out, revision, bundle, tools):
    identity = json.loads((out / "identity.json").read_text())
    require(identity == dict(prepare(bundle, tools), revision=revision), "identity")
    stop = json.loads((out / "stop.json").read_text())
    require(stop["reason"] == "marker" and stop["exit"] in (0, -15), stop)
    lines = [s.strip() for s in (out / "serial.log").read_text().splitlines() if s.strip()]
    result = verify(lines)
    controls(lines)
    print(json.dumps(result, sort_keys=True))


if __name__ == "__main__":
    audit(Path(sys.argv[1]), sys.argv[2], Path(sys.argv[3]).resolve(), Path(sys.argv[4]).resolve())
