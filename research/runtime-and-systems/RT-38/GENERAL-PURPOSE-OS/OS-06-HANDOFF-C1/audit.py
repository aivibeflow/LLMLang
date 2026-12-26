"""Read only the two pinned archives. Derive recovery points without the worker or checker."""
import json
from hashlib import sha256
from itertools import product
from pathlib import Path

OPS = ["01:A", "02:B", "03:C"]
CUTS = ["before", "after", "replied"]
RAW = Path("raw")


def require(ok, label):
    if not ok:
        raise ValueError(label)


def read(path, digest):
    data = path.read_bytes()
    require(sha256(data).hexdigest() == digest, str(path))
    return list(map(json.loads, data.splitlines()))


def summarize(policy, cut, initial, acks, restored, replies, final):
    records = initial.splitlines()
    require(records == OPS[:2 + (cut != "before")], "initial records")
    require(acks == OPS[:2 + (cut == "replied")], "initial replies")
    end = records.copy()
    if replies[0] == "APPLIED":
        end.append("03:C")
    require(end == final.splitlines() and len(set(x[:2] for x in end)) == len(end), "effects")
    print(policy, cut, len(records), len(acks), restored, len(records)-restored,
          *replies, len(end))


def current():
    rows = read(RAW / "attempts.jsonl", "d975fa738b9fafc75f20667fed57903243978eba64cc19311c727243e84a8c03")
    names = ["protocol.md", "pin.py", "fixture.json", "host.py", "worker.py", "check.py"]
    pins = {n: sha256(Path(n).read_bytes()).hexdigest() for n in names}
    require(len(rows) == 9, "fresh roster")
    for row, (policy, cut) in zip(rows, product(["journal", "standby", "migration"], CUTS)):
        require(row["revision"] == "f77edba14161241ce9e795c58141020c438a3796"
                and row["sha256"] == pins, "pins")
        require(row["policy"] == policy and row["task"] == dict(cut=cut, requests=OPS), "case")
        events = row["trace"]
        pids = {e[1]: e[2] for e in events if e[0] == "start"}
        source, target = pids["source"], pids["successor"]
        first, last = [e for e in events if e[0] == "exit"]
        require(first[1:3] == [source, 0 if policy == "migration" else 41 + CUTS.index(cut)]
                and last[1:3] == [target, 0], "exit")
        promote = ["in", target, ["promote", ["03:C", "03:X"]]]
        require(events.index(first) < events.index(promote) < events.index(last), "promotion")
        outputs = [e[2] for e in events if e[0] == "out"]
        acks = [e[1] for e in outputs if e[0] == "ack"]
        device, journal = first[3]
        require(journal == last[3][1], "journal changed")
        if policy == "journal":
            entries = journal.splitlines()
            intents = [s[2:] for s in entries if s.startswith("P ")]
            known = [s[2:] for s in entries if s.startswith("C ")]
            require(intents == OPS and known == acks, "journal prefix")
            uncertain = intents != known
        else:
            staged = [e[1] for e in outputs if e[0] == "staged"]
            uncertain = policy == "standby"
            require(not journal and staged == ([OPS[:1], OPS[:2]] if uncertain
                                                else [device.splitlines()]), "staged")
            known = staged[-1]
        count = len(known)
        require(outputs[-3] == ["restored", count, uncertain], "restore")
        exact = "RETAINED" if "03:C" in known else ("AMBIGUOUS" if uncertain else "APPLIED")
        conflict = "AMBIGUOUS" if exact == "AMBIGUOUS" else "CONFLICT"
        final = count + (exact == "APPLIED")
        require(outputs[-2:] == [["result", "03:C", exact, final],
                                 ["result", "03:X", conflict, final]], "decision")
        summarize(policy, cut, device, acks, count, [exact, conflict], last[3][0])
    labels = ("omit duplicate order revision policy lost-effect false-commit lost-ack stale-replica "
              "false-success wrong-payload duplicate-append lost-transfer wrong-restoration wrong-exit")
    expected = [dict(clean="accepted", cases=9)]
    for name, index in zip(labels.split(), [0,0,1,1,2,2,1,3,4,6,7,7,8,9,9]):
        reason = f"case {index}" if index else "length"
        expected.append(dict(control=name, result=reason, required=reason))
    require(list(map(json.loads, (RAW / "check.jsonl").read_text().splitlines())) == expected, "controls")
    for name, value in [("errors.txt", ""), ("exits.txt", "0 0\n"), ("timeout-exit.txt", "0\n")]:
        require((RAW / name).read_text() == value, name)


def historical():
    rows = read(Path("../OS-06-APPEND-C1/raw/attempts.jsonl"),
                "b30383e6ab8421b1a8887f2f3595bedb1c58aa251eeced05727e9572fab52c5c")
    require(len(rows) == 18, "historical roster")
    for i, (policy, cut) in enumerate(product(["cold", "checkpoint", "reconstruct"], CUTS)):
        old, new = rows[2*i:2*i+2]
        for g, row in enumerate((old, new), 1):
            require((row["policy"], row["cut"], row["request"]["generation"]) ==
                    (policy, cut, g), "historical case")
        acks = [json.loads(s)["ack"] for s in old["stdout"].splitlines()]
        state, *answers = map(json.loads, new["stdout"].splitlines())
        summarize(policy, cut, old["effects"], acks, state["restored"],
                  [r["verdict"] for r in answers], new["effects"])


if __name__ == "__main__":
    print("policy cut initial acknowledgements restored rollback exact conflict final")
    print("Historical only")
    historical()
    print("Fresh")
    current()
