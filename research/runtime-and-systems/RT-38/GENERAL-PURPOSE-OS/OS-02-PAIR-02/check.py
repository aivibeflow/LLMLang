"""Offline development replay by default. Never starts a guest."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import sys

from replay import expected, require

HERE = Path(__file__).resolve().parent
ORIGINAL = HERE.parent / "OS-02-PAIR-01"
OFFLINE = HERE.parent / "OS-02-PAIR-OFFLINE-01"
sys.path[:0] = [str(ORIGINAL), str(OFFLINE)]
import diagnose
from audit import verify
from prepare import prepare


def check(lines, producer=diagnose.edits, trace=None):
    def replay(data):
        return verify([s.strip() for s in data.decode().splitlines() if s.strip()])

    source = b"".join(lines)
    baseline = replay(source)
    if trace:
        trace(baseline)
    records = []
    for (name, edits), actual in zip(expected(lines), producer(lines.copy()), strict=True):
        require(actual == (name, edits), ("incorrect mutation", name))
        data = b"".join(edits.get(i, raw) for i, raw in enumerate(lines))
        require(data != source, ("unchanged", name))
        try:
            replay(data)
        except ValueError as error:
            # The frozen ledger reports the first mismatched receipt. A parse
            # failure, or a rejection at an unrelated row, cannot count.
            detail, = error.args
            if name == "pressure":
                require(type(detail) is int and detail == 0, error)
            elif name == "summary":
                require(isinstance(detail, list) and any(
                    s.startswith("Test suite failed.") for s in detail), error)
            else:
                pos = sum(raw.startswith(b"PAIR ") for raw in lines[:min(edits)])
                require(isinstance(detail, tuple) and len(detail) == 3 and
                        detail[0] == pos + (name == "duplicate"), error)
            records.append(dict(edit=name, lines=[i + 1 for i in edits],
                                sha256=hashlib.sha256(data).hexdigest(), rejection=str(error)))
            if trace:
                trace(records[-1])
        else:
            raise RuntimeError(("accepted mutation", name))
    require(len(records) == len({r["sha256"] for r in records}) == 11, "control roster")
    return dict(serial_sha256=hashlib.sha256(source).hexdigest(), baseline=baseline,
                diagnostics=records)


def fresh(out, revision, bundle, tools):
    require(subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=HERE,
                                    text=True).strip() == revision, "revision mismatch")
    require(not subprocess.check_output(["git", "status", "--porcelain"], cwd=HERE),
            "dirty checkout")
    identity = json.loads((out / "identity.json").read_bytes())
    require(identity == dict(prepare(bundle, tools), revision=revision), "wrong subject")
    stop = json.loads((out / "stop.json").read_bytes())
    require(stop["reason"] == "marker" and stop["exit"] in (0, -15), "termination")
    data = (out / "serial.log").read_bytes()
    print(hashlib.sha256(data).hexdigest(), file=sys.stderr, flush=True)
    return check(data.splitlines(keepends=True),
                 trace=lambda row: print(json.dumps(row), file=sys.stderr, flush=True))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--fresh", nargs=4, metavar=("OUT", "REV", "BUNDLE", "TOOLS"))
    args = parser.parse_args()
    if args.fresh:
        out, revision, bundle, tools = args.fresh
        result = fresh(Path(out), revision, Path(bundle).resolve(), Path(tools).resolve())
        result.update(revision=revision, scope="fresh capture only")
    else:
        result = check(diagnose.load())
        archived = json.loads((OFFLINE / "development.json").read_bytes())
        for field in ("serial_sha256", "diagnostics"):
            require(result[field] == archived[field], field)
        result.update(scope="offline development only", registered="inconclusive")
    print(json.dumps(result, indent=2))
