"""Negative receipt controls for the shared evaluator."""
from copy import deepcopy
import json

import audit
import run


def challenge():
    records = [json.loads(line) for line in (run.HERE / "heldout.json").read_bytes().splitlines()]
    with run.setup() as e:
        roster = list(run.plan(e, "heldout"))
        results = audit.grade(e, roster, records)
        for bad in (records[1:], records + [records[-1]],
                    [dict(records[0], request_sha256="stale"), *records[1:]],
                    [dict(records[0], prompt=records[1]["prompt"]), *records[1:]]):
            try:
                audit.grade(e, roster, bad)
            except (AssertionError, ValueError):
                continue
            raise AssertionError("altered roster admitted")
        expected = json.loads((run.HERE / "results.json").read_bytes())
        assert expected["verdicts"] == results
        forged = deepcopy(results)
        forged[0]["status"] = "unsupported"
        assert audit.summarize(records, forged) != audit.summarize(records, results)
        swapped = deepcopy(records)
        swapped[0]["output"] = records[1]["output"]
        assert audit.grade(e, roster, swapped)[0]["status"] == "syntax-error"


if __name__ == "__main__":
    challenge()
    run.HERE = run.HERE / "serial"
    challenge()
