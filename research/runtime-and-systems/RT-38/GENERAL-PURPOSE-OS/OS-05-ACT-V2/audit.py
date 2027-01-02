"""Audit stored V2 receipts and transition effects. No processes or mutations run."""
from hashlib import sha256
import json
from pathlib import Path

OLD = Path("../OS-05-ACT-C1")
NEW = Path(".")
V2 = "7dea0beb2aabc5b3dac47f3de8520a7b591391c7"
V1 = "0627bb50de5e39eb856ea42f6c7add599d95adb6"


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def pins(folder, revision):
    names = ["protocol.md", "host.py", "pin.py", "service.py", "fixture.json", "check.py"]
    return dict(revision=revision, kernel="6.18.64", uid=1000, python="3.12.16",
                sha256={n: sha256((folder / n).read_bytes()).hexdigest() for n in names})


def audit(mode, source, revision, path):
    receipt = Path("raw") / mode
    log = list(map(json.loads, (receipt / "check.jsonl").read_text().splitlines()))
    rows = list(map(json.loads, path.read_text().splitlines()))
    require(len(rows) == 4, "length")
    require(log[0] == dict(mode=mode, subject=revision, checker=pins(NEW, V2),
                           digest=sha256(path.read_bytes()).hexdigest(), clean="accepted"), "receipt")
    labels = ("omit duplicate order revision client two-leaders early-ready false-success "
              "leak stale-binding old-generation warm-launch wrong-exit missing-cleanup").split()
    reasons = ["count", "count", "wave-order", "wave 1", "wave 1", "wave 2", "wave 2",
               "wave 1", "wave 1", "wave 1", "wave 2", "wave 3", "shutdown", "cleanup-shape"]
    require(log[1:] == [dict(control=k, result=v) for k, v in zip(labels, reasons)], "controls")
    require((receipt / "errors.txt").read_bytes() == b"", "stderr")
    exits = {"exit.txt": "0\n"} if mode == "archive" else {
        "exits.txt": "0 0\n", "timeout-exit.txt": "0\n"}
    for name, expected in exits.items():
        require((receipt / name).read_text() == expected, name)
    for row in rows:
        for k, v in pins(source, revision).items():
            require(row[k] == v, k)
    live = None
    generation = 0
    fixture = json.loads((source / "fixture.json").read_text())
    require(len(fixture) == 3, "schedule")
    for i, (spec, row) in enumerate(zip(fixture, rows), 1):
        require((i, spec) == (row["wave"], row["request"]), "request")
        cold = live is None
        if cold:
            generation += 1
            pid, g, line = row["launch"]
            require(g == generation and pid > 0, "start")
            require(len({x[1] for x in row["entries"]}) == 2, "overlap")
            if spec["fault"]:
                require(line == "", "unexpected readiness")
                check_close(row["cleanup"], pid, 23)
            else:
                require(line == f"READY {pid} {g}", "readiness")
                live = pid
        else:
            require(row["launch"] is None, "unexpected child")
        require(len(row["entries"]) == len(row["replies"]) == 2, "pair")
        for j, client in enumerate(spec["order"]):
            c, tid, g, leader, ready = row["entries"][j]
            require(tid > 0 and (c, g, leader, ready) ==
                    (client, generation, cold and j == 0, not cold), "admission")
            reply = f"{client} N {live} {generation}" if live else "EACTIVATE"
            require(row["replies"][j] == [client, reply], "reply")
        require(row["alive"] == row["bound"] == bool(live), "binding")
        if live:
            require(row["cleanup"] is None, "premature cleanup")
    check_close(rows[-1]["shutdown"], live, 0)
    print(mode, "waves", len(fixture), "starts", generation, "rejections", len(log)-1)


def check_close(value, pid, status):
    child, code, fds, closed = value
    require((child, code) == (pid, status) and len(fds) == len(set(fds)) == 2
            and closed == [True, True], "cleanup")


if __name__ == "__main__":
    audit("archive", OLD, V1, OLD / "raw/attempts.jsonl")
    audit("fresh", NEW, V2, Path("raw/fresh/attempts.jsonl"))
