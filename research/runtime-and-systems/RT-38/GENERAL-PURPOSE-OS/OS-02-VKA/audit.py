"""Offline acceptance and negative controls on copies of a real serial log."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from check import trace, require
from prepare import prepare


def verify(path):
    lines = [line.strip() for line in path.read_text().splitlines() if line.strip()]
    markers = ["Starting test 0: Test that there are tests", "Starting test 1: DOMAINVKA0001",
               "Starting test 3: Test all tests ran",
               "Test suite passed. 3 tests passed. 0 tests disabled.",
               "All is well in the universe"]
    observed = [s for s in lines if s.startswith(("Starting test ", "Test suite ", "All is well"))
                and not s.startswith("Starting test suite ")]
    require(observed == markers, observed)
    require(not any("FAILURES DETECTED" in s or "ALL tests not run" in s for s in lines), "failure")
    receipts = [i for i, s in enumerate(lines) if s.startswith("VKA ")]
    require(len(receipts) == 26 and lines.index(markers[1]) < min(receipts)
            and max(receipts) < lines.index(markers[2]), "receipt boundary")
    trace(path)


def audit(out, revision, bundle, tools):
    identity = json.loads((out / "identity.json").read_text())
    require(identity == dict(prepare(bundle, tools), revision=revision), "identity")
    stop = json.loads((out / "stop.json").read_text())
    require(stop["reason"] == "marker" and stop["exit"] in (0, -15), stop)
    raw = out / "serial.log"
    verify(raw)
    lines = raw.read_text().splitlines(keepends=True)
    indices = [i for i, line in enumerate(lines) if line.startswith("VKA ")]
    with TemporaryDirectory() as temp:
        copy = Path(temp) / "control.log"
        for control in ("omit", "duplicate", "order", "charge", "sibling", "result"):
            changed = lines.copy()
            i, j = indices[11:13]
            if control == "omit":
                del changed[i]
            elif control == "duplicate":
                changed.insert(i, lines[i])
            elif control == "order":
                changed[i], changed[j] = changed[j], changed[i]
            elif control == "result":
                changed = [s.replace("Test suite passed.", "Test suite failed.") for s in lines]
            else:
                k = indices[18]
                row = lines[k].split()
                if control == "charge":
                    row[11] = "0"
                else:
                    row[4] = lines[indices[0]].split()[4]
                changed[k] = " ".join(row) + "\n"
            copy.write_text("".join(changed))
            try:
                verify(copy)
            except ValueError:
                print(control, "rejected")
            else:
                raise ValueError("accepted " + control)
    print("one complete functional trace")


if __name__ == "__main__":
    audit(Path(sys.argv[1]), sys.argv[2], Path(sys.argv[3]).resolve(), Path(sys.argv[4]).resolve())
