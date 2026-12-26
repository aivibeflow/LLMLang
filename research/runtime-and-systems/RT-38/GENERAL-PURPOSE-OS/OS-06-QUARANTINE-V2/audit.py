"""Offline reconstruction from the archived byte histories. No host or parser imports."""
from hashlib import sha256
import json
from pathlib import Path

RAW = Path("raw")
BASE = "../OS-06-APPEND-C1/worker.py"


def require(ok, field):
    if not ok:
        raise ValueError(field)


def audit():
    receipt = json.loads(Path("qualification.json").read_text())
    require(json.loads((RAW / "errors.txt").read_text()) == receipt, "prerequisite")
    require([receipt[k] for k in ("before", "mask", "after", "add_result", "size")]
            == [0, 15, 15, 0, 0], "empty file")
    fixture = json.loads(Path("fixture.json").read_text())
    data = (RAW / "attempts.jsonl").read_bytes()
    require(sha256(data).hexdigest() == "095165d56a4498b4268cbbacaa7ed84d58c121e14d386fffbcbf372531a62f64",
            "trace")
    rows = list(map(json.loads, data.splitlines()))
    names = ["protocol.md", "pin.py", "qualify.py", "qualification.json", "fixture.json",
             "host.py", "strict.py", BASE, "check.py"]
    hashes = {name: sha256(Path(name).read_bytes()).hexdigest() for name in names}
    require(len(rows) == 12 and len(fixture["cases"]) == 6, "roster")
    for i, (name, text) in enumerate(fixture["cases"]):
        # Derive decisions from the complete sequence of observed values per ID.
        history = {}
        lines = text.rstrip("\n").split("\n")
        for record in lines:
            key, value = record.split(":")
            history.setdefault(key, []).append(value)
        status = "CLEAN"
        if len(text) % 5:
            status = "INCOMPLETE"
        elif any(len(set(v)) > 1 for v in history.values()):
            status = "CONFLICTING_ID"
        elif len(lines) > len(history):
            status = "DUPLICATE"
        for j, worker in enumerate([BASE, "strict.py"]):
            row = rows[2*i+j]
            require(row["revision"] == "7bc01268716bf3555260a1fdbe21a3c91ffe85c6"
                    and row["sha256"] == hashes and row["environment"] == receipt["environment"], "pins")
            require(row["case"] == name and row["worker"] == worker, "identity")
            require(row["before"] == row["after"] == text.encode().hex() and row["seals"] == 15, "bytes")
            queries = fixture["queries"]
            require(row["request"] == dict(generation=2, policy="reconstruct", queries=queries), "request")
            refused = bool(j and status != "CLEAN")
            require(row["exit"] == (20 if refused else 0) and row["stderr"] == "", "exit")
            head = dict(restored=None if refused else len(lines))
            if j:
                head["status"] = status
            expected = [head]
            for q in queries:
                key, value = q.split(":")
                verdict = "RETAINED" if history[key][-1] == value else "CONFLICT"
                answer = dict(request=q, verdict="QUARANTINE" if refused else verdict)
                if not j:
                    answer["counter"] = len(lines)
                expected.append(answer)
            require(list(map(json.loads, row["stdout"].splitlines())) == expected, "responses")
        print(name, len(lines), history["02"], status)
    labels = ("omit duplicate order revision subject unsealed silently-completed lost-refusal "
              "order-insensitive false-success append wrong-reason").split()
    checks = [dict(clean="accepted", records=12)]
    for label, n in zip(labels, [0, 0, 1, 1, 2, 3, 4, 6, 7, 8, 10, 12]):
        reason = f"record {n}" if n else "length"
        checks.append(dict(control=label, result=reason, required=reason))
    require(list(map(json.loads, (RAW / "check.jsonl").read_text().splitlines())) == checks, "controls")
    require((RAW / "exits.txt").read_text() == "0 0\n"
            and (RAW / "timeout-exit.txt").read_text() == "0\n", "wrapper")


if __name__ == "__main__":
    audit()
