"""Qualify only the archived LEASE-FD-01 stream. No allocator calls."""

import hashlib
import json
import subprocess
import sys
from copy import deepcopy
from pathlib import Path

from ledger import Rejection, verify

FILES = ("archive.json", "protocol.md", "ledger.py", "qualify.py")
ORIGINAL = ("protocol.md", "cases.json", "host.py", "check.py", "pin.py")
CONTROLS = {
    "omit": "count", "duplicate": "count", "order": "policy", "stale": "source",
    "credit": "credit", "alias": "alias", "contents": "contents", "close": "close",
    "result": "result", "cleanup": "cleanup", "missing-opened": "evidence-shape",
}


def digest(data):
    return hashlib.sha256(data).hexdigest()


def unique(pairs):
    if len(dict(pairs)) != len(pairs):
        raise ValueError("duplicate JSON field")
    return dict(pairs)


def git(*args):
    return subprocess.check_output(["git", *args])


def inputs(revision):
    if git("rev-parse", "HEAD").decode().strip() != revision:
        raise ValueError("use the published qualification SHA")
    hashes = {}
    for name in FILES:
        data = Path(name).read_bytes()
        if data != git("show", f"{revision}:./{name}"):
            raise ValueError(f"uncommitted qualification input {name}")
        hashes[name] = digest(data)
    manifest = json.loads(Path("archive.json").read_bytes(), object_pairs_hook=unique)
    archive = manifest["revision"]
    registration = manifest["registration"]
    git("merge-base", "--is-ancestor", registration, archive)
    git("merge-base", "--is-ancestor", archive, revision)
    files = {}
    for name, expected in manifest["sha256"].items():
        path = "../LEASE-FD-01/" + name
        data = Path(path).read_bytes()
        if digest(data) != expected or data != git("show", f"{archive}:{path}"):
            raise ValueError(f"changed archive file {name}")
        if name in ORIGINAL and data != git("show", f"{registration}:{path}"):
            raise ValueError(f"changed original input {name}")
        files[name] = data
    receipt = json.loads(files["receipt.json"], object_pairs_hook=unique)
    if [run["exit"] for run in receipt["runs"]] != [0, 1]:
        raise ValueError("unexpected original exit codes")
    for run in receipt["runs"]:
        for name, expected in run["sha256"].items():
            if digest(files[name]) != expected:
                raise ValueError(f"old receipt mismatch {name}")
    source = {
        "revision": registration,
        "python": "3.12.16 (main, Dec  8 2026, 22:30:23) [Clang 23.1.3 ]",
        "sha256": {name: digest(files[name]) for name in ORIGINAL},
    }
    bound = dict(revision=revision, hashes=hashes, archive=archive,
                 raw=digest(files["raw.jsonl"]), python=sys.version)
    rows = [json.loads(line, object_pairs_hook=unique) for line in files["raw.jsonl"].splitlines()]
    trace = json.loads(files["cases.json"], object_pairs_hook=unique)["trace"]
    return bound, rows, source, trace


def change(rows, name):
    sample = deepcopy(rows)
    first = sample[0]
    steps = first["steps"]
    if name == "omit":
        sample.pop()
    elif name == "duplicate":
        sample.append(deepcopy(first))
    elif name == "order":
        sample[0], sample[1] = sample[1], sample[0]
    elif name == "stale":
        first["source"]["sha256"]["cases.json"] = "0" * 64
    elif name == "credit":
        steps[3][4]["free"]["root"] += 1
    elif name == "alias":
        steps[2][4]["live"]["A1/lease"][2] += 1
    elif name == "contents":
        steps[3][4]["live"]["A1/lease"][4] = "0" * 64
    elif name == "close":
        steps[0][3]["closed"][1] = 0
    elif name == "result":
        steps[5][2] = "created"
    elif name == "cleanup":
        sample[2]["cleanup"].clear()
    elif name == "missing-opened":
        del steps[4][3]["opened"]
    else:
        raise ValueError(name)
    return sample


def canonical_hash(value):
    return digest(json.dumps(value, sort_keys=True, separators=(",", ":")).encode())


def emit(**record):
    print(json.dumps(record, sort_keys=True), flush=True)


def main(revision):
    bound, rows, source, trace = inputs(revision)
    emit(kind="inputs", **bound)
    summaries = verify(rows, source, trace)
    for number, (row, summary) in enumerate(zip(rows, summaries, strict=True), 1):
        emit(kind="original", index=number, sha256=canonical_hash(row), **summary)
    passed = 0
    for name, expected in CONTROLS.items():
        sample = change(rows, name)
        sample_hash = canonical_hash(sample)
        if sample_hash == canonical_hash(rows):
            raise ValueError(f"unchanged sample {name}")
        emit(kind="start", name=name, sha256=sample_hash)
        try:
            verify(sample, source, trace)
        except Rejection as error:
            actual = str(error)
        else:
            actual = "accepted"
        emit(kind="control", name=name, expected=expected, actual=actual,
             sha256=sample_hash, passed=actual == expected)
        passed += int(actual == expected)
    success = len(summaries) == 8 and passed == len(CONTROLS) == 11
    emit(kind="summary", originals=len(summaries), matched=passed, qualified=success)
    return 0 if success else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1]))
