"""Corrupt individual records, including both representations of a response."""
import json
from pathlib import Path
from tempfile import TemporaryDirectory

from audit import check, HERE


def corrupt(d, mode):
    group = d["cases"]["F16"]
    calls = group["duplicateA"]["calls"]
    call = calls[0]
    if mode == "omit":
        del group["sharedB"]
    elif mode == "duplicate":
        calls.append(call)
    elif mode == "revision":
        call["request"]["params"]["arguments"]["expected_revision"] = 0
    elif mode == "query":
        call["wire"][1]["wire"][-4] = "(assert false)"
    elif mode == "order":
        group["heldA"]["release"] = call["begin"]
    else:
        result = call["reply"][1]["result"]
        row = result["structuredContent"]["report"]["report"]["floating_checks"][0]
        if mode == "subject":
            row["implementation_hash"] = group["freshB"]["edited"]["identities"]["identity"]
        elif mode == "verdict":
            row["status"] = "REJECTED"
        result["content"][0]["text"] = json.dumps(result["structuredContent"])


with TemporaryDirectory() as root:
    path = Path(root) / "broken.json"
    for mode in ("omit", "duplicate", "revision", "query", "order", "subject", "verdict"):
        data = json.loads((HERE / "matched.json").read_bytes())
        corrupt(data, mode)
        path.write_text(json.dumps(data))
        try:
            check(path, True)
        except (AssertionError, ValueError):
            print("rejected", mode)
        else:
            raise RuntimeError(mode)
