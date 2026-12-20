"""Calibrate public T09 retry and conflict controls against compiled T08 domain operations."""

import argparse
from collections import Counter
from dataclasses import dataclass, field
import gzip
from hashlib import sha256
from itertools import combinations_with_replacement
import json
import os
from pathlib import Path
import platform
import runpy
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
T08 = HERE.parent / "T08-ORDER-COMPOSITION-01/run.py"
DOMAIN = runpy.run_path(str(T08))
STOCK, PRICE = DOMAIN["STOCK"], DOMAIN["PRICE"]
TOTALS = (1, 0)
RESERVE_FIRST, RESERVE_SECOND = (0, 1, 1, 1, 0), (0, 2, 1, 1, 0)
CANCEL_FIRST, MEMBER_CONFLICT = (1, 1, 0, 0, 0), (0, 1, 1, 1, 1)
EXAMPLE = ((1, RESERVE_FIRST), (2, RESERVE_SECOND), (3, CANCEL_FIRST), (2, RESERVE_SECOND),
           (4, RESERVE_SECOND), (1, MEMBER_CONFLICT), (1, RESERVE_FIRST))
VARIANTS = ("reference", "success_only", "overwrite", "failure_as_success", "retry_reevaluates")
EXPECTED = {"reference": (0, 1053), "success_only": (2041, 1408), "overwrite": (734, 1596),
            "failure_as_success": (2041, 1053), "retry_reevaluates": (1514, 2022)}


def digest(content):
    """Identify a tracked input or complete immutable observation stream."""
    return sha256(content).hexdigest()


def traces():
    """Generate all prefixes and place up to two earlier payloads before or after stock changes."""
    result = {EXAMPLE[:stop] for stop in range(1, len(EXAMPLE) + 1)}
    inserts = [(position, entry) for position in range(1, len(EXAMPLE) + 1)
               for entry in sorted(set(EXAMPLE[:position]))]
    for first, second in combinations_with_replacement(inserts, 2):
        p1, entry1 = first
        p2, entry2 = second
        result.add(EXAMPLE[:p1] + (entry1,) + EXAMPLE[p1:])
        result.add(EXAMPLE[:p1] + (entry1,) + EXAMPLE[p1:p2] + (entry2,) + EXAMPLE[p2:])
    return sorted(result)


def snapshot(reply, stock, orders, journal):
    """Retain every reply and state component that the public assignment exposes."""
    return {"reply": reply, "stock": stock, "orders": orders,
            "journal": tuple((key, payload, saved) for key, (payload, saved) in sorted(journal.items()))}


def expected_trace(events):
    """Reconstruct each prefix from its first immutable event per key."""
    output = []
    for stop in range(1, len(events) + 1):
        prefix = events[:stop]
        first_positions = {key: next(i for i, (seen, _) in enumerate(prefix) if seen == key) for key, _ in prefix}
        orders = (DOMAIN["EMPTY"], DOMAIN["EMPTY"])
        journal = {}
        for index in sorted(first_positions.values()):
            key, command = prefix[index]
            reply, orders = DOMAIN["step"](TOTALS, orders, command)
            journal[key] = command, reply
        last_key, last_payload = prefix[-1]
        stored_payload, stored_reply = journal[last_key]
        reply = stored_reply if stored_payload == last_payload else (8, 0)
        output.append(snapshot(reply, DOMAIN["derive_stock"](TOTALS, orders), orders, journal))
    return output


@dataclass
class Session:
    """Mutable host state submitted to the actual compiled T08 domain procedure."""

    stock: tuple = (1, 0, 0, 0, 0, 0)
    orders: tuple = (DOMAIN["EMPTY"], DOMAIN["EMPTY"])
    journal: dict = field(default_factory=dict)
    observations: list = field(default_factory=list)

    def prepare(self, key, command, variant):
        """Return the already determined reply or prepare a native command input row."""
        previous = self.journal.get(key)
        if previous is not None:
            original, reply = previous
            if command != original and variant != "overwrite":
                return (8, 0), None
            if command == original and variant != "retry_reevaluates":
                return reply, None
        line = ",".join(map(str, (*TOTALS, *self.stock, *self.orders[0], *self.orders[1], *command)))
        return None, line

    def accept(self, key, command, variant, row):
        """Apply one native domain result and, when applicable, record its first reply."""
        self.stock = row[2:8]
        self.orders = (row[8:13], row[13:18])
        reply = row[:2]
        error = reply[0] in (2, 3, 6, 7)
        if not (variant == "success_only" and error) and (key not in self.journal or variant == "overwrite"):
            saved = (1, 0) if variant == "failure_as_success" and error else reply
            self.journal[key] = command, saved
        return reply


def execute(binary, cases, variant):
    """Batch each history position without exposing future commands to its current transition."""
    sessions = [Session() for _ in cases]
    native_calls = 0
    for index in range(max(map(len, cases))):
        work = []
        for case, session in zip(cases, sessions, strict=True):
            if index >= len(case):
                continue
            key, command = case[index]
            reply, line = session.prepare(key, command, variant)
            if line is not None:
                work.append((session, key, command, line))
            else:
                session.observations.append(snapshot(reply, session.stock, session.orders, session.journal))
        if work:
            native_calls += len(work)
            batch = "\n".join(entry[3] for entry in work) + "\n"
            result = subprocess.run([binary, "reference"], input=batch, text=True, capture_output=True,
                                    check=True, timeout=45)
            assert not result.stderr
            for (session, key, command, _), answer in zip(work, result.stdout.splitlines(), strict=True):
                values = tuple(map(int, answer.split(",")))
                assert len(values) == 18
                reply = session.accept(key, command, variant, values)
                session.observations.append(snapshot(reply, session.stock, session.orders, session.journal))
    return [session.observations for session in sessions], native_calls


def compare(cases, expected, observations, calls):
    """Check replies, stock, orders and exact journal entries after every submission."""
    differing = Counter()
    mismatch_count = 0
    witness = None
    for trace, original, actual in zip(cases, expected, observations, strict=True):
        for index, (want, found) in enumerate(zip(original, actual, strict=True), 1):
            fields = [key for key in want if want[key] != found[key]]
            if fields:
                mismatch_count += 1
                differing.update(fields)
                if witness is None:
                    witness = {"prefix": trace[:index], "expected": want, "actual": found}
    raw = ("\n".join(json.dumps(history, sort_keys=True, separators=(",", ":")) for history in observations) + "\n").encode()
    return {"mismatch_count": mismatch_count, "fields": differing, "first_mismatch": witness,
            "submissions": sum(map(len, cases)), "native_calls": calls, "observation_sha256": digest(raw)}, raw


def main():
    """Run the exact native domain at both optimization settings under the four journal faults."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda path: Path(path).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    if args.generated:
        args.generated.mkdir()
    cases = traces()
    assert len(cases) == 265 and sum(map(len, cases)) == 2329
    expected = [expected_trace(case) for case in cases]
    example = expected[cases.index(EXAMPLE)]
    assert [row["reply"] for row in example] == [(1, 606), (3, 0), (4, 0), (3, 0), (1, 606), (8, 0), (1, 606)]
    rustc = os.environ.get("RUSTC", "rustc")
    runs, streams = {}, {}
    with TemporaryDirectory(prefix="llmlang-t09-") as directory:
        work = Path(directory)
        try:
            with STOCK["server"](args.server, work / "catalog") as client:
                authored = STOCK["author"](client, "reference", False)
                native_stock = client.call("commit_workspace", STOCK["scope"](authored))
                _, price_pin = PRICE["provider"](client, "base")
                caller = PRICE["consumer"](client, "checkout", "1", price_pin)
                PRICE["check_call"](PRICE["observe"](client, caller), caller["identities"]["function"], price_pin)
                checkout = PRICE["commit"](client, caller, "1")
                archive = json.loads((T08.parent / "evidence.json").read_bytes())
                assert authored["identities"] == archive["stock_ids"] and price_pin == archive["pricing_ids"]
                assert caller["identities"] == archive["checkout_ids"]
                for optimize in (False, True):
                    binary = DOMAIN["build"](client, native_stock, checkout, optimize, work, rustc)
                    for variant in VARIANTS:
                        outcomes, calls = execute(binary, cases, variant)
                        observed, raw = compare(cases, expected, outcomes, calls)
                        assert (observed["mismatch_count"], calls) == EXPECTED[variant]
                        if not optimize:
                            runs[variant] = observed
                            streams[variant] = raw
                        else:
                            assert raw == streams[variant] and observed == runs[variant]
        finally:
            STOCK["shutdown_suite_daemons"]()
    if args.generated:
        fixtures = json.dumps(cases, separators=(",", ":")).encode() + b"\n"
        (args.generated / "inputs.json.gz").write_bytes(gzip.compress(fixtures, mtime=0))
        for variant, stream in streams.items():
            (args.generated / f"{variant}.ndjson.gz").write_bytes(gzip.compress(stream, mtime=0))
    print(json.dumps({"server_revision": STOCK["PIN"], "server_sha256": digest(args.server.read_bytes()),
                      "python": platform.python_version(), "rustc": subprocess.check_output([rustc, "--version"], text=True).strip(),
                      "traces": len(cases), "submissions_per_variant_and_optimization": sum(map(len, cases)),
                      "example": example, "optimizations": ["O0", "O3"], "native_stock": authored["identities"],
                      "checkout": caller["identities"], "variants": runs,
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), T08, T08.parent / "drive.rs", T08.parent / "evidence.json",
                          ROOT / "agent-test-tasks/examples/T09-idempotent-commands.md")},
                     }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
