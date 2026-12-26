"""Replay only archived evidence, independently of the host probe and ordinal checker."""
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path

RAW = Path("raw")


def require(value, context):
    if not value:
        raise ValueError(context)


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def audit():
    trace = RAW / "attempts.jsonl"
    require(digest(trace) == "2c95ef187f3aede26de6e43781edd1d7199d5922417c042ee8013dc2567d9ca2", "trace")
    pins = {n: digest(Path(n)) for n in ["fixture.json", "protocol.md", "pin.py", "host.py", "check.py"]}
    meta = dict(revision="24dcf1dbcb78d8667ccfec2a47f4be5b11114a9c", sha256=pins,
                python="3.12.16", kernel="6.18.64", uid=1000)
    fixture = json.loads(Path("fixture.json").read_text())
    rows = list(map(json.loads, trace.read_text().splitlines()))
    require(len(rows) == len(fixture["steps"]) == 16, "roster")
    paths = {p: p for p in fixture["files"]}
    data = fixture["files"].copy()
    modes = {p: 0o400 if p.endswith("next") else 0o600 for p in paths}
    grants, identities = {}, {}
    counts = Counter()
    for i, (request, row) in enumerate(zip(fixture["steps"], rows), 1):
        op, name, *args = request
        result = 0
        if op == "open":
            client, access = args
            obj = paths[client + "/data/report"]
            if access == "rw" and not modes[obj] & 0o200:
                result = "EACCES"
            else:
                grants[name] = (obj, 2 if access == "rw" else 0)
                identities.setdefault(obj, row["handles"][name][:2])
        elif op == "chmod":
            modes[grants[name][0]] = int(args[0], 8)
        elif op == "replace":
            paths[name + "/data/report"] = paths.pop(name + "/data/next")
        elif op == "write":
            obj, flags = grants[name]
            if flags == 2:
                data[obj] = args[0] + data[obj][1:]
                result = 1
            else:
                result = "EBADF"
        else:
            raise ValueError(op)
        views = {h: identities[obj] + [modes[obj], list(paths.values()).count(obj), flags, data[obj]]
                 for h, (obj, flags) in grants.items()}
        want = dict(meta, step=i, request=request, handles=views, result=result)
        require(json.dumps(want, sort_keys=True) == json.dumps(row, sort_keys=True), i)
        counts[op, result] += 1
    require(len({tuple(pair) for pair in identities.values()}) == 3, "objects")
    controls = list(map(json.loads, (RAW / "check.jsonl").read_text().splitlines()))
    labels = ("omit duplicate order revision client denial old-retarget lost-write "
              "rights-gain false-success sibling stale-read").split()
    verdicts = [dict(clean="accepted", steps=16)]
    for label, step in zip(labels, [0, 0, 1, 1, 8, 6, 7, 9, 11, 12, 14, 14]):
        verdicts.append(dict(control=label, result=f"step {step}" if step else "count"))
    require(controls == verdicts, "controls")
    for name, value in [("errors.txt", ""), ("exits.txt", "0 0\n"), ("timeout-exit.txt", "0\n")]:
        require((RAW / name).read_text() == value, name)
    print(dict(counts))
    print(identities, data)


if __name__ == "__main__":
    audit()
