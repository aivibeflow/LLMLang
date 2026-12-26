"""Recompute the nine recovery rows from archived process outputs and device bytes."""
import json
from hashlib import sha256
from itertools import product
from pathlib import Path

RAW = Path("raw")


def require(ok, field):
    if not ok:
        raise ValueError(field)


def audit():
    data = (RAW / "attempts.jsonl").read_bytes()
    require(sha256(data).hexdigest() == "b30383e6ab8421b1a8887f2f3595bedb1c58aa251eeced05727e9572fab52c5c",
            "trace")
    rows = list(map(json.loads, data.splitlines()))
    require(len(rows) == 18, "length")
    fixture = json.loads(Path("fixture.json").read_text())
    names = ["pin.py", "protocol.md", "host.py", "worker.py", "fixture.json", "check.py"]
    pins = {n: sha256(Path(n).read_bytes()).hexdigest() for n in names}
    print("policy cut effects ack unacked restored rollback exact conflict final_effects duplicates")
    for index, (policy, cut) in enumerate(product(fixture["policies"], fixture["cuts"])):
        first, second = rows[2*index:2*index+2]
        for n, row in enumerate((first, second), 1):
            require(row["revision"] == "08480af175dd6f074bcc60cb646d161fbef75680"
                    and row["sha256"] == pins, "inputs")
            require((row["policy"], row["cut"], row["request"]["generation"]) ==
                    (policy, cut, n), "roster")
            require(row["snapshot"] == "1" and not row["stderr"], "child")
        require(first["exit"] == {"before": 41, "after": 42, "replied": 43}[cut]
                and second["exit"] == 0, "exit")
        effects = first["effects"].splitlines()
        n = len(effects)
        acks = list(map(json.loads, first["stdout"].splitlines()))
        require(n == 2 + (cut != "before") and effects == fixture["requests"][:n], "prefix")
        require(len(acks) == 2 + (cut == "replied") and
                acks == [dict(ack=s, counter=i+1) for i, s in enumerate(effects[:len(acks)])], "ack")
        state, *answers = map(json.loads, second["stdout"].splitlines())
        restored = {"cold": 0, "checkpoint": int(first["snapshot"]), "reconstruct": n}[policy]
        require(state == dict(restored=restored), "counter")
        count = restored
        queries = [fixture["requests"][-1], fixture["conflict"]]
        require(second["request"]["queries"] == queries and len(answers) == 2, "queries")
        for q, reply in zip(queries, answers):
            verdict = "AMBIGUOUS"
            if policy == "reconstruct":
                key = q.partition(":")[0]
                if q in effects:
                    verdict = "RETAINED"
                elif any(r.partition(":")[0] == key for r in effects):
                    verdict = "CONFLICT"
                else:
                    effects.append(q)
                    count += 1
                    verdict = "APPLIED"
            require(reply == dict(request=q, counter=count, verdict=verdict), "decision")
        final = second["effects"].splitlines()
        require(final == effects, "final bytes")
        print(policy, cut, n, len(acks), n-len(acks), restored, n-restored,
              *(r["verdict"] for r in answers), len(final), len(final)-len(set(final)))
    receipt = list(map(json.loads, (RAW / "check.jsonl").read_text().splitlines()))
    labels = ("omit duplicate order revision policy wrong-cut false-reply checkpoint "
              "lost-effect duplicated-effect wrong-subject false-success wrong-exit").split()
    expected = [dict(clean="accepted", records=18)]
    for name, i in zip(labels, [0, 0, 1, 1, 2, 3, 3, 8, 15, 16, 16, 16, 17]):
        reason = f"record {i}" if i else "length"
        expected.append(dict(control=name, result=reason, required=reason))
    require(receipt == expected, "controls")
    for name, value in [("errors.txt", ""), ("exits.txt", "0 0\n"), ("timeout-exit.txt", "0\n")]:
        require((RAW / name).read_text() == value, name)


if __name__ == "__main__":
    audit()
