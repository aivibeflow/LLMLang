"""Join the full parsed resource corpus to one executable exact publication boundary."""

import argparse
from collections import Counter
from dataclasses import asdict
from hashlib import sha256
from importlib.util import module_from_spec, spec_from_file_location
import json
from pathlib import Path
import platform
import sqlite3
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PARSED = ROOT / "research/language-design/RT-03/PARSED-RESOURCE-PROFILES-01"
GATE = HERE.parent / "PROFILE-PUBLICATION-AUDIT-01"
ROUTES = {"C1": "pure", "C2": "linear_owner", "C3": "actor", "C4": "handler"}


def module(name, directory):
    """Load an earlier experiment by exact file name without sharing its module identity."""
    source = spec_from_file_location(name, directory / "run.py")
    loaded = module_from_spec(source)
    source.loader.exec_module(loaded)
    return loaded


def evaluate(resource, gate, program, static, source_id, corpus, root):
    """Independently check live trace reconstruction and all eight catalog scenarios."""
    archive = root / "archive"
    archive.mkdir()
    gate.git(archive, "init", "-q", "--bare", "--object-format=sha1")
    records = []
    counts = Counter()
    shape = Counter()
    with sqlite3.connect(root / "selection.sqlite") as db:
        assert db.execute("PRAGMA journal_mode=WAL").fetchone() == ("wal",)
        db.executescript(gate.SCHEMA)
        for row in corpus["records"]:
            item = resource.REF["Input"](
                row["balance"], tuple(resource.REF["Job"](*values) for values in row["jobs"]),
                row["target"], frozenset(row["grants"]),
            )
            subject = gate.digest({k: v for k, v in row.items() if k != "ordered_trace_digests"})
            routes = {}
            for route, profile in ROUTES.items():
                observed = {}
                for order, expected in zip(corpus["orders"], row["ordered_trace_digests"], strict=True):
                    key = "".join(order)
                    if route != "C3" and key != gate.FIXED:
                        continue
                    result, journal, remainder, settlements = resource.enact(program, item, order, row["depths"], profile)
                    resource.reference_control(item, order, result, journal, static["branches"], row["depths"], settlements)
                    assert remainder == ([3, 2, 1, 0] if route == "C3" else [])
                    view = resource.REF["encode_result"](result)
                    assert resource.digest([view, journal]) == expected
                    observed[key] = [*view, journal, [asdict(value) for value in settlements]]
                routes[route] = json.loads(gate.encode(observed))
            first = routes["C1"][gate.FIXED]
            assert all(model[gate.FIXED] == first for model in routes.values())
            actor = routes["C3"]
            full_distinct = len({gate.digest(trace) for trace in actor.values()})
            scalar_distinct = len({trace[0] for trace in actor.values()})
            shape[full_distinct, scalar_distinct] += 1
            result = {"subject": subject, "all_schedules": gate.digest(actor), "fixed": gate.digest(first), "profiles": {}}
            for route, observations in routes.items():
                timeline = gate.timeline(db, archive, route, subject, observations, source_id)
                for action, disposition in timeline["outcomes"].items():
                    counts[route, action, disposition] += 1
                result["profiles"][route] = timeline["publication_history"]
            records.append(result)
        assert db.execute("SELECT count(*) FROM history").fetchone() == (len(records) * len(ROUTES) * 2,)
    gate.git(archive, "fsck", "--no-progress", "--full")
    return {
        "cases": len(records), "joint_checks": sum(counts.values()),
        "policy_counts": {" / ".join(key): value for key, value in sorted(counts.items())},
        "actor_full_and_scalar_distinctness": {f"{a}/{b}": count for (a, b), count in sorted(shape.items())},
        "record_digest": gate.digest(records),
    }


def main():
    """Replay a fixed corpus with exact source and local publication input receipts."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--scratch", default="/tmp", type=Path)
    args = parser.parse_args()
    sys.path.insert(0, str(PARSED))
    parser_route = module("resource_replay", PARSED)
    publication = module("publication_replay", GATE)
    source = PARSED / "workload.py"
    evidence = PARSED / "evidence.json"
    corpus = json.loads(evidence.read_text())
    program, static = parser_route.read(source.read_text())
    assert json.loads(publication.encode(static)) == corpus["static"]
    files = {str(path.relative_to(ROOT)): sha256(path.read_bytes()).hexdigest() for path in (
        Path(__file__), source, evidence, PARSED / "parser.py", PARSED / "run.py", parser_route.PREVIOUS, GATE / "run.py",
    )}
    assert all(files[path] == digest for path, digest in corpus["source_sha256"].items())
    with TemporaryDirectory(dir=args.scratch, prefix="llmlang-parsed-publication-") as scratch:
        compared = evaluate(parser_route, publication, program, static, publication.digest(files), corpus, Path(scratch))
    assert compared["cases"] == 768 and compared["joint_checks"] == 24576
    print(json.dumps({
        "sources": files, "python": platform.python_version(), "sqlite": sqlite3.sqlite_version,
        "git": publication.resource.git("--version"), **compared,
    }, indent=2))


if __name__ == "__main__":
    main()
