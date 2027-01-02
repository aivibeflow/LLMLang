"""Replay cumulative partial refunds and the exact scalar verification boundary."""

import argparse
from collections import Counter
import ctypes
from fractions import Fraction
from functools import cache
import gzip
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import runpy
import struct
import re
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
T05 = HERE.parent / "T05-T06-PROVIDER-REPLAY-01/run.py"
T09 = HERE.parent / "T09-IDEMPOTENT-COMPOSITION-01/run.py"
T15 = HERE.parent / "T15-PROMOTION-CHOICE-01/evidence.json"
T15_STREAM = T15.parent / "generated/reference.words.gz"
PRICE = runpy.run_path(str(T05))
JOURNAL = runpy.run_path(str(T09))
SCALAR = ROOT / "research/formal-verification/RT-33/SCALAR-BACKEND-CORRESPONDENCE-01/run.py"
BACKEND = runpy.run_path(str(SCALAR))
CAPTURE = SCALAR.with_name("capture-boogie.sh")
PIN = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
SIGNATURE = "(paid: I64, units: I64, returned: I64, credits: I64, q: I64) -> I64"
DOMAIN = ("0 <= paid <= 40000 and 1 <= units <= 20 and 0 <= returned <= units "
          "and 1 <= q <= 20 and 0 <= credits <= paid "
          "and units * credits <= paid * returned and paid * returned < units * (credits + 1)")
RULES = ("returned + q <= units or result == -1",
         "returned + q > units or (0 <= result and credits + result <= paid)",
         "returned + q > units or (units * (credits + result) <= paid * (returned + q) "
         "and paid * (returned + q) < units * (credits + result + 1))")
CALCULATIONS = {
    "reference": "paid * (returned + q) / units - credits",
    "per_call_rounding": "paid * q / units",
    "remaining_balance": "(paid - credits) * q / (units - returned)",
}
PRICES = (*range(51), 53, 99, 100, 101, 180, 366, 367, 1099, 1100, 1101, 39999, 40000)
EXACT_PROOFS = {"reference": "VERIFIED", "per_call_rounding": "REJECTED", "remaining_balance": "REJECTED"}
POINTS = ((0, 1, 0, 1), (0, 1, 1, 1), (1, 2, 1, 1), (3, 2, 1, 1), (6, 4, 1, 1),
          (1100, 3, 0, 1), (1100, 3, 1, 1), (1100, 3, 2, 1), (1100, 3, 2, 2), (40000, 20, 19, 1))


def digest(data):
    """Identify an immutable input or ordered result stream."""
    return sha256(data).hexdigest()


def entitlement(paid, returned, units):
    """Independently floor the customer's exact rational entitlement."""
    return int(Fraction(paid, units) * returned)


def source(variant):
    """Author the bounded scalar decision and one selected diagnostic mutation."""
    return f"{{ if returned + q > units {{ return -1; }} return {CALCULATIONS[variant]}; }}"


def author(client, variant, contracted):
    """Stage the exact implementation for either proof or a finite native witness."""
    package = "t16_" + variant + ("_contracted" if contracted else "")
    work = client.call("create_package", {"name": package, "language_version": PRICE["VERSION"]})
    declarations = PRICE["declaration"](package, "refund", SIGNATURE, source(variant), DOMAIN, RULES)
    if not contracted:
        declarations[0]["rules"] = []
    edit = PRICE["change"](client, work, package, [PRICE["edition"]("1"), *declarations])
    verification = client.call("verify_workspace", PRICE["scope"](edit))["report"]["report"]
    status = verification["status"]
    accepted = status in ("VERIFIED", "NO_OBLIGATIONS")
    published = client.call("commit_workspace", PRICE["scope"](edit), succeeds=accepted)
    observation = {"ids": edit["identities"], "verification": status, "publication": "accepted" if accepted else published["code"],
                   "checks": verification.get("checks", []), "unsupported": verification.get("unsupported", []),
                   "boogie_sha256": verification.get("boogie_source_sha256"), "diagnostic": verification.get("diagnostic", "")}
    return package, published, observation


def native(client, package, published, optimize):
    """Load the signed integer native return without adding host rounding."""
    built = client.call("build_package", {"snapshot_id": published["snapshot_id"], "target": "linux-x86_64",
                                          "artifact_kind": "c_shared", "optimize": optimize})
    entry = getattr(ctypes.CDLL(built["artifact"]), f"llmlang_c_{package}_refund")
    entry.argtypes = (ctypes.c_int64,) * 5
    entry.restype = ctypes.c_int64
    return entry


def replay_backend(proof, entries, directory, output, boogie, z3, variant):
    """Bind exact generated body statements to independent inputs and result assertions."""
    original = (directory / (proof["boogie_sha256"] + ".bpl")).read_bytes()
    assert digest(original) == proof["boogie_sha256"]
    check, = proof["checks"]
    claim = check["body_procedure"]
    common, tail = original.decode().split(f"procedure {claim}(", 1)
    header, executable = tail.split("\n{\n", 1)
    executable, _ = executable.split("\n}\n", 1)
    signature, *clauses = header.splitlines()
    premises = [line.strip().removeprefix("requires ") for line in clauses if line.strip().startswith("requires ")]
    variables = re.match(r"(?:  var [a-z_0-9]+: int;\n)*", executable)
    assert variables is not None and premises
    inserted = "".join(f"  assert {clause}\n" for clause in premises)
    statements = executable[:variables.end()] + inserted + executable[variables.end():]
    chunks = [common]
    rows = []
    for index, (paid, units, returned, q) in enumerate(POINTS):
        before = entitlement(paid, returned, units)
        expected = -1 if returned + q > units else entitlement(paid, returned + q, units) - before
        args = (paid, units, returned, before, q)
        actual = entries[0](*args)
        assert actual == entries[1](*args)
        joined = " && ".join(f"arg_{n} == {value}" for n, value in enumerate(args))
        for offset, value in enumerate((expected, actual)):
            chunks.append(f"procedure replay_{2 * index + offset:02d}({signature}\n  requires {joined};\n"
                          f"  ensures result_error == 0 && result_value == {value};\n{{\n{statements}\n}}\n")
        rows.append({"args": args, "oracle": expected, "native": actual})
    probes = "\n".join(chunks)
    verdicts = BACKEND["run_boogie"](boogie, z3, directory, f"{variant}-ground", probes)
    assert verdicts[1::2] == ["verified"] * len(rows)
    assert verdicts[::2] == ["verified" if row["oracle"] == row["native"] else "counterexample" for row in rows]
    for row, oracle_result, native_result in zip(rows, verdicts[::2], verdicts[1::2], strict=True):
        row.update(oracle_result=oracle_result, native_result=native_result)
    if output:
        (output / f"{variant}.bpl").write_bytes(original)
        (output / f"{variant}-ground.bpl").write_text(probes)
    return rows


@cache
def partitions(units):
    """Enumerate every ordered positive composition of the given small quantity."""
    if units == 0:
        return ((),)
    return tuple((first, *tail) for first in range(1, units + 1) for tail in partitions(units - first))


def compare(entry):
    """Compare native credits at every prefix of each complete ordered partition."""
    rows, mismatch_counts = [], Counter()
    witness = None
    for units in range(1, 10):
        for paid in PRICES:
            limits = [entitlement(paid, quantity, units) for quantity in range(units + 1)]
            for plan in partitions(units):
                returned, credits = 0, 0
                observed, expected = [], []
                for quantity in plan:
                    observed.append(entry(paid, units, returned, credits, quantity))
                    expected.append(limits[returned + quantity] - limits[returned])
                    credits += observed[-1]
                    returned += quantity
                if observed != expected:
                    mismatch_counts["partitions"] += 1
                    mismatch_counts["steps"] += sum(left != right for left, right in zip(observed, expected, strict=True))
                    if witness is None:
                        witness = {"paid": paid, "units": units, "partition": plan, "expected": expected, "observed": observed}
                assert returned == units and 0 <= credits <= 2 * paid
                rows.append(json.dumps((units, paid, plan, observed), separators=(",", ":")))
    stream = ("\n".join(rows) + "\n").encode()
    return stream, {"partitions": len(rows), "steps": len(PRICES) * sum(len(plan) for u in range(1, 10) for plan in partitions(u)),
                    "sha256": digest(stream), "mismatches": mismatch_counts, "first": witness}


def prior_prices():
    """Recover exact native T15 choices for nonmember orders without promotion flags."""
    prior = json.loads(T15.read_bytes())
    raw = gzip.decompress(T15_STREAM.read_bytes())
    assert digest(raw) == prior["outcomes"]["reference"]["sha256"]
    return {gross: struct.unpack_from(">BH", raw, 24 * gross) for gross in (0, 400, 800, 1200)}


def journal_controls(entry, prices, fault="none"):
    """Check refund counters after each real T09 retry decision and fresh native calculation."""
    tag, amount = prices[1200]
    assert (tag, amount) == (2, 100)
    shipment = (3, 1200 - amount, "Base", amount)
    session = JOURNAL["Session"]()
    stock_before = (1, 0, 3)
    snapshots = {1: (True, 1), 2: (False, 2), 3: (True, 2)}
    returned, credits = 0, 0
    trace = ((1, 1, 1, (1, 366), (1, 366)), (2, 1, 1, (1, 367), (2, 733)),
             (1, 1, 1, (1, 366), (2, 733)), (1, 1, 2, (8, 0), (2, 733)),
             (3, 1, 2, (4, 0), (2, 733)), (4, 4, 1, (5, 0), (2, 733)),
             (5, 2, 20, (6, 0), (2, 733)), (6, 3, 20, (7, 0), (2, 733)),
             (7, 1, 1, (1, 367), (3, 1100)), (3, 1, 2, (4, 0), (3, 1100)))
    observations, failures = [], []
    for step, (key, order, q, expected_reply, expected_state) in enumerate(trace, 1):
        payload = (16, order, q)
        reply, _ = session.prepare(key, payload, "reference")
        if reply is None:
            if order not in snapshots:
                reply = (5, 0)
            elif not snapshots[order][0]:
                reply = (6, 0)
            elif snapshots[order][1] > 1:
                reply = (7, 0)
            else:
                units, paid, _, _ = shipment
                delta = entry(paid, units, returned, credits, q)
                if delta >= 0 and fault == "reprice_remainder":
                    before, after = 400 * (units - returned), 400 * (units - returned - q)
                    delta = (before - prices[before][1]) - (after - prices[after][1])
                reply = (4, 0) if delta == -1 else (1, delta)
                if delta >= 0:
                    returned, credits = returned + q, credits + delta
            session.journal[key] = payload, reply
        elif fault == "duplicate_credit" and reply[0] == 1:
            returned, credits = returned + q, credits + reply[1]
        independent = (0 <= returned <= shipment[0] and credits == entitlement(shipment[1], returned, shipment[0]))
        if reply != expected_reply or (returned, credits) != expected_state or not independent:
            failures.append(step)
        observations.append({"key": key, "payload": payload, "reply": reply, "refund_state": (returned, credits),
                             "source_shipment": shipment, "stock": stock_before, "entitlement_holds": independent})
        if failures:
            break
    return {"trace": observations, "first_divergence": failures[0] if failures else None}


def zero_control(entry):
    """Keep successful zero credits distinguishable from no mutation and reject replay consumption."""
    session = JOURNAL["Session"]()
    quantity = 0
    transitions = []
    for key in (1, 1, 2, 3, 4):
        payload = (16, 1, 1)
        reply, _ = session.prepare(key, payload, "reference")
        if reply is None:
            delta = entry(0, 3, quantity, 0, 1)
            reply = (4, 0) if delta == -1 else (1, delta)
            quantity += delta != -1
            session.journal[key] = (payload, reply)
        transitions.append((key, reply, quantity))
    assert transitions == [(1, (1, 0), 1), (1, (1, 0), 1), (2, (1, 0), 2), (3, (1, 0), 3), (4, (4, 0), 3)]
    return transitions


def main():
    """Run the proof preview, native partition matrix and stateful replay controls."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda name: Path(name).resolve(strict=True))
    parser.add_argument("--boogie", type=Path, default=os.getenv("BOOGIE"), required="BOOGIE" not in os.environ)
    parser.add_argument("--z3", type=Path, default=os.getenv("Z3"), required="Z3" not in os.environ)
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    outcomes, streams = {}, {}
    prices = prior_prices()
    if args.generated:
        args.generated.mkdir()
    with TemporaryDirectory(prefix="llmlang-t16-") as folder:
        directory = Path(folder)
        try:
            env = {"BOOGIE": str(CAPTURE), "LLMLANG_REAL_BOOGIE": str(args.boogie), "Z3": str(args.z3),
                   "LLMLANG_BPL_CAPTURE": folder}
            with patch.dict(os.environ, env), PRICE["server"](args.server, directory / "state") as client:
                for variant in CALCULATIONS:
                    package, pub, proved = author(client, variant, True)
                    assert proved["verification"] == EXACT_PROOFS[variant]
                    finite = proved
                    if variant != "reference":
                        package, pub, finite = author(client, variant, False)
                        assert finite["verification"] == "NO_OBLIGATIONS"
                    entries = tuple(native(client, package, pub, optimize) for optimize in (False, True))
                    ground = replay_backend(proved, entries, directory, args.generated, args.boogie, args.z3, variant)
                    raw, result = compare(entries[0])
                    assert (raw, result) == compare(entries[1])
                    assert bool(result["mismatches"]) == (variant != "reference")
                    if variant == "reference":
                        reference, optimized = ({fault: journal_controls(entry, prices, fault) for fault in (
                            "none", "duplicate_credit", "reprice_remainder")} | {"zero": zero_control(entry)} for entry in entries)
                        assert reference == optimized
                        histories = reference
                        assert histories["none"]["first_divergence"] is None
                        assert histories["duplicate_credit"]["first_divergence"] == 3
                        assert histories["reprice_remainder"]["first_divergence"] == 1
                    streams[variant] = raw
                    outcomes[variant] = result | {"proof": proved, "native_subject_ids": finite["ids"],
                                                  "native_subject_verification": finite["verification"], "ground": ground}
        finally:
            PRICE["shutdown_suite_daemons"]()
    if args.generated:
        for name, data in streams.items():
            (args.generated / f"{name}.jsonl.gz").write_bytes(gzip.compress(data, mtime=0))
    print(json.dumps({"server_revision": PIN, "server_sha256": digest(args.server.read_bytes()), "python": platform.python_version(),
                      "prices": PRICES, "outcomes": outcomes, "histories": histories,
                      "sources_sha256": {str(path.relative_to(ROOT)): digest(path.read_bytes()) for path in (
                          Path(__file__), T05, T09, T15, T15_STREAM, SCALAR, CAPTURE,
                          ROOT / "agent-test-tasks/examples/T16-partial-refunds.md")}},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
