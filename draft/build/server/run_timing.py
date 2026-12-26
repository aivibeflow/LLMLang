"""Append wall-clock timing records for LLMLang integration runs."""

import argparse
from collections import Counter, defaultdict
from contextlib import contextmanager
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import mkstemp
from time import monotonic_ns


JOURNAL = "LLMLANG_TIMING_JOURNAL"


@contextmanager
def run(suite):
    directory = Path(os.environ.get(
        "LLMLANG_TIMING_DIR", Path(__file__).parent / "target" / "timings",
    )).resolve()
    directory.mkdir(parents=True, exist_ok=True)
    label = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ")
    descriptor, filename = mkstemp(prefix=f"{suite}-{label}-", suffix=".jsonl", dir=directory)
    os.close(descriptor)
    path = Path(filename)
    previous = os.environ.get(JOURNAL)
    os.environ[JOURNAL] = filename
    print(f"Timing report: {path}", file=sys.stderr, flush=True)
    write(filename, {"category": "start", "step": suite, "schema": 1})
    completed = False
    try:
        with step("suite", suite):
            yield
        completed = True
    finally:
        if previous is None:
            del os.environ[JOURNAL]
        else:
            os.environ[JOURNAL] = previous
        try:
            summarize(path)
        except Exception as error:
            if completed:
                raise
            # Preserve the failed command's exit status as the primary error.
            print(f"Cannot summarize timing report: {error}", file=sys.stderr)


@contextmanager
def step(category, name):
    journal = os.environ.get(JOURNAL)
    if journal is None:
        yield
        return
    start = monotonic_ns()
    status = "failed"
    try:
        yield
        status = "passed"
    finally:
        write(journal, {
            "category": category, "step": name, "start_ns": start,
            "elapsed_ns": monotonic_ns() - start, "status": status,
        })


def write(journal, record):
    try:
        with open(journal, "ab", buffering=0) as stream:
            stream.write((json.dumps(record, separators=(",", ":")) + "\n").encode())
    except OSError as error:
        print(f"Cannot save timing record: {error}", file=sys.stderr)


def scenario(function, *args):
    with step("scenario", function.__name__):
        return function(*args)


def summarize(path):
    rows = []
    with path.open("rb") as journal:
        for number, line in enumerate(journal, 1):
            try:
                if not line.endswith(b"\n"):
                    raise ValueError("unterminated timing record")
                row = json.loads(line)
                if not isinstance(row, dict) or "category" not in row:
                    raise ValueError("expected a timing record with a category")
            except ValueError as error:
                raise ValueError(f"{path}:{number}: {error}") from error
            rows.append(row)
    suite = next((row for row in rows if row["category"] == "suite"), None)
    if suite is None:
        raise ValueError(f"{path}: missing suite timing record")
    start = suite["start_ns"]
    end = start + suite["elapsed_ns"]
    order = (
        "solver", "compiler", "process", "backend-detail", "generator",
        "mcp-stage", "mcp", "command", "scenario",
    )
    priority = {category: index for index, category in enumerate(order)}
    events = defaultdict(Counter)
    totals = defaultdict(lambda: {"count": 0, "elapsed_ns": 0})
    for row in rows:
        category = row["category"]
        if category not in priority:
            continue
        key = (priority[category], f"{category}/{row['step']}")
        totals[key[1]]["count"] += 1
        totals[key[1]]["elapsed_ns"] += row["elapsed_ns"]
        left = max(start, row["start_ns"])
        right = min(end, row["start_ns"] + row["elapsed_ns"])
        if right > left:
            events[left][key] += 1
            events[right][key] -= 1
    events[end]
    active = Counter()
    exclusive = Counter()
    previous = start
    for timestamp, changes in sorted(events.items()):
        bucket = min(active, default=(len(order), "other"))[1]
        exclusive[bucket] += timestamp - previous
        active.update(changes)
        active = +active
        previous = timestamp
    write(path, {
        "category": "summary", "step": suite["step"], "status": suite["status"],
        "elapsed_ns": suite["elapsed_ns"], "steps": dict(totals),
        "exclusive_ns": dict(exclusive),
    })


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("name")
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    command = args.command
    if command[:1] == ["--"]:
        command = command[1:]
    if not command:
        parser.error("a command is required")
    with run(args.name), step("command", args.name):
        status = subprocess.call(command)
        if status:
            raise SystemExit(status if status > 0 else 128 - status)


if __name__ == "__main__":
    main()
