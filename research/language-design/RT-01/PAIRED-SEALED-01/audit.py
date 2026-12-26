"""Validate public pins and, only with private custody, recompute sealed counts."""
from collections import Counter
from copy import deepcopy
import json
from pathlib import Path
import sys

from check import HERE, BASE, TASKS, audit, pinned, require, sha256


def canonical(value):
    return json.dumps(value, sort_keys=True, ensure_ascii=False).encode()


def digest(data):
    return sha256(data).hexdigest()


def opening(root, public, receipt):
    pins = json.loads((HERE / "freeze.json").read_bytes())
    require(root.stat().st_mode & 0o077 == 0)
    for name in ("locked", "observations", "run.py"):
        item = root / name
        require(item.is_file() and not item.is_symlink() and item.stat().st_mode & 0o077 == 0)
    manifest = (root / "locked").read_bytes()
    observations = (root / "observations").read_bytes()
    require(digest(manifest) == pins["manifest"])
    require(digest((root / "run.py").read_bytes()) == pins["runner"])
    require(digest(manifest + observations) == receipt["archive_sha256"])
    records, raw = json.loads(manifest), json.loads(observations)
    require(len(raw) == len(records) == 70)
    require(len({r["salt"] for r in records}) == len({r["rule"] for r in records}) == 70)
    require(len({r["uid"] for r in records}) == 70)
    for n in range(56, 69, 2):
        group = receipt["pairs"][f"T{n}-T{n+1}"]
        pairs = [(r, obs) for r, obs in zip(records, raw) if r["pair"] == n]
        require(sorted(r["index"] for r, _ in pairs) == list(range(10)))
        require(Counter(r["clean"] for r, _ in pairs) == {True: group["clean"], False: group["faulty"]})
        passed = rejected = starters = 0
        for (record, observation), commitment in zip(pairs, group["commitments"], strict=True):
            uid, reference, omission, frozen = observation
            require(uid == record["uid"] and commitment == [uid, digest(canonical(record))])
            require(record["baseline"] == BASE and record["split"] == "held-development")
            require(record["reviewer"] is None and record["review_date"] is None)
            passed += canonical(record["answer"]) == canonical(reference)
            rejected += canonical(omission) != canonical(record["answer"])
            require(canonical(frozen) != canonical(reference))
            roles = record["inputs"]
            require(set(roles) == {f"T{n}", f"T{n+1}"})
            for role, files in roles.items():
                packet = public["packets"][role]
                require(set(files) == set(packet))
                project, = set(files) - {"brief.md"}
                require(files[project].encode() == pinned(TASKS / "examples/projects" / project))
                brief = files["brief.md"]
                require(digest(brief.encode()) != packet["brief.md"])
                require(brief.count(record["rule"]) == 1)
                require(brief.count("### Supplied contract") == int(role[1:]) % 2)
                require(all(record[k] not in brief for k in ("uid", "salt", "probe")))
                starters += 1
        require([passed, rejected] == group["controls"] and starters == group["starter_checks"])


def main():
    receipt = json.loads((HERE / "aggregate.json").read_bytes())
    public = json.loads((HERE / "public.json").read_bytes())
    audit(receipt)
    for i in range(5):
        changed = deepcopy(receipt)
        row = changed["pairs"]["T56-T57"]
        cells = row["commitments"]
        if i == 0:
            cells.pop()
        elif i == 1:
            cells[0] = cells[1]
        elif i == 2:
            changed["baseline"] = "0" * 40
        elif i == 3:
            row["controls"][1] -= 1
        else:
            changed["pairs"]["T01-T02"] = changed["pairs"].pop("T68-T69")
        try:
            audit(changed)
        except ValueError:
            continue
        raise AssertionError("invalid aggregate accepted")
    if len(sys.argv) == 2:
        opening(Path(sys.argv[1]), public, receipt)
        print("Private opening checks passed")
    else:
        require(len(sys.argv) == 1)
        print("Public structure and rejection controls passed")


if __name__ == "__main__":
    main()
