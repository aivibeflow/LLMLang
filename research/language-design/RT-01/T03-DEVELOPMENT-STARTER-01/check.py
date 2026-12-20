"""Replay public T03 development cells against independent interval tables."""

import argparse
import ctypes
from hashlib import sha256
import json
from pathlib import Path
import platform
import re
import shutil
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
BASE = "research/language-design/RT-01/PRICING-PILOT-PREFLIGHT-01"
T01 = "agent-test-tasks/examples/T01-line-total.md"
AXES = {
    0: ((0, 999, 0), (1000, 40000, 100)),
    1: ((0, 999, 0), (1000, 45000, 100)),
    2: ((0, 999, 0), (1000, 2200, 100), (2201, 40000, 0)),
    3: ((0, 999, 0), (1000, 40000, 75)),
    4: ((0, 999, 0), (1000, 2499, 100), (2500, 40000, 200)),
}


class Event(ctypes.Structure):
    """Declared observation layout used by the compiled test fixture."""

    _fields_ = [(name, ctypes.c_int64) for name in ("calls", "gross", "quantity", "required")]

    def fields(self):
        """Return the exact recorded operands and required-contract label."""
        return tuple(getattr(self, name) for name, _ in self._fields_)


class Differences:
    """Retain witnesses and a digest over every ordered distinguishing row."""

    def __init__(self):
        self.count = 0
        self.first = None
        self.last = None
        self.digest = sha256()

    def note(self, row):
        """Record one disagreement with all observed values."""
        self.count += 1
        if self.first is None:
            self.first = row
        self.last = row
        self.digest.update(json.dumps(row, separators=(",", ":")).encode() + b"\n")

    def result(self):
        """Archive a compact, independently recheckable evidence projection."""
        return {"count": self.count, "first": self.first, "last": self.last,
                "ordered_rows_sha256": self.digest.hexdigest()}


def hash_file(path):
    """Identify the whole file used in this replay."""
    return sha256(path.read_bytes()).hexdigest()


def pinned(checkout, path):
    """Compare the current archived source with the preregistered Git blob."""
    raw = subprocess.check_output(["git", "-C", checkout, "show", PROTOCOL["source_revision"] + ":" + path])
    assert raw == (checkout / path).read_bytes(), path
    return raw


def ancestor_evidence(checkout):
    """Resolve the archived bodies, exact edge and independently qualified bases."""
    paths = (T01, PROTOCOL["task"], PROTOCOL["public_roster"], BASE + "/evidence.json", BASE + "/run.py")
    inputs = {path: pinned(checkout, path) for path in paths}
    ledger = json.loads(inputs[BASE + "/evidence.json"])
    assert ledger["runner_sha256"] == sha256(inputs[BASE + "/run.py"]).hexdigest()
    t01 = ledger["results"]["T01"][0]
    t03, unused, wrong = ledger["results"]["T03"]
    assert t01["case"] == t03["case"] == "reference"
    assert t01["status"] == t03["status"] == unused["status"] == "VERIFIED"
    assert t01["canonical_body"] == "{ return u * q; }"
    assert t01["quote_results_checked"] == t03["quote_results_checked"] == unused["quote_results_checked"] == 40020
    caller, helper, contract = t03["private_helper_pins"]
    expected_call = r'\{ let gross = u \* q; return gross - call\("([0-9a-f]{64})", "([0-9a-f]{64})", gross\); \}'
    assert t03["identities"]["quote"] == caller
    assert re.fullmatch(expected_call, t03["canonical_body"]).groups() == (helper, contract)
    assert t03["direct_helper_results_checked"] == 40001 and unused["independent_structure_refusal"] is True
    witness, = wrong["witnesses"]
    unit, quantity = (witness["arguments"][name] for name in ("u", "q"))
    expected = unit * quantity - int(unit * quantity >= 1000) * 100
    assert wrong["status"] == "REJECTED" and witness["status"] == "confirmed-source"
    assert witness["observed_outcome"] == {"value": unit * quantity, "error": None}
    assert expected == 900 and witness["observed_outcome"]["value"] == 1000
    return {"inputs_sha256": {name: sha256(data).hexdigest() for name, data in inputs.items()},
            "gross_only_body_sha256": sha256(t01["canonical_body"].encode()).hexdigest(),
            "gross_only_identity": t01["identities"]["quote"],
            "exact_caller_body_sha256": sha256(t03["canonical_body"].encode()).hexdigest(),
            "exact_pins": {"caller": caller, "helper": helper, "required_contract": contract},
            "confirmed_wrong_argument": {"u": unit, "q": quantity, "actual": 1000, "expected": expected}}


def table(axis, quantity):
    """Build a discrete oracle by filling independently specified inclusive intervals."""
    intervals = AXES.get(axis, ((0, 999, 0), (1000, 40000, 100 if quantity < 5 else 150)))
    values = [-1] * 45001
    for start, end, value in intervals:
        values[start:end + 1] = [value] * (end - start + 1)
    return values


def observe(library):
    """Check exact values, starter history, and observed call structure."""
    library.direct_rule.argtypes = (ctypes.c_int, ctypes.c_int64, ctypes.c_int64)
    library.starter_quote.argtypes = (ctypes.c_int, ctypes.c_int64, ctypes.c_int64, ctypes.POINTER(Event))
    library.edited_quote.argtypes = (ctypes.c_int, ctypes.c_int, ctypes.c_int64, ctypes.c_int64, ctypes.POINTER(Event))
    for function in (library.direct_rule, library.starter_quote, library.edited_quote):
        function.restype = ctypes.c_int64
    event = Event()
    pointer = ctypes.byref(event)
    units = range(2001)
    quantities = range(1, 21)
    nominal = table(0, 1)
    labels = ("reference", "missing_change", "inline", "stale_required", "unit_operand", "fixed_quantity")
    rows = {}
    for axis in range(1, 6):
        quantity_domain = quantities if axis == 5 else (1,)
        direct_diff = Differences()
        direct_count = 0
        for quantity in quantity_domain:
            expected = table(axis, quantity)
            for gross, target in enumerate(expected):
                if target == -1:
                    continue
                reference = library.direct_rule(axis, gross, quantity)
                unchanged = library.direct_rule(0, gross, quantity)
                assert reference == target and unchanged == nominal[gross]
                direct_count += 1
                if unchanged != target:
                    direct_diff.note([gross, quantity, unchanged, target])
        assert direct_diff.count > 0
        for starter, starter_name in enumerate(PROTOCOL["starting_conditions"]):
            value_diff = {label: Differences() for label in labels}
            structure_diff = {label: Differences() for label in labels}
            maximum_gross = 0
            for q in quantities:
                expected = table(axis, q)
                for u in units:
                    gross = u * q
                    maximum_gross = max(maximum_gross, gross)
                    previous = library.starter_quote(starter, u, q, pointer)
                    assert previous == (gross if starter == 0 else gross - nominal[gross])
                    assert event.fields() == ((0, 0, 0, 0) if starter == 0 else (1, gross, 0, 100))
                    desired = gross - expected[gross]
                    want_edge = (1, gross, q if axis == 5 else 0, 100 + axis)
                    for mode, label in enumerate(labels):
                        current = library.edited_quote(axis, mode, u, q, pointer)
                        actual_edge = event.fields()
                        if current != desired:
                            value_diff[label].note([u, q, current, desired])
                        if actual_edge != want_edge:
                            structure_diff[label].note([u, q, list(actual_edge), list(want_edge)])

            admitted_quotes = len(units) * len(quantities)
            assert maximum_gross == 40000
            assert value_diff["reference"].count == structure_diff["reference"].count == 0
            for label in ("inline", "stale_required"):
                assert value_diff[label].count == 0 and structure_diff[label].count == admitted_quotes
            assert structure_diff["unit_operand"].count == 2000 * 19
            assert value_diff["unit_operand"].count > 0
            assert (value_diff["missing_change"].count > 0) == (axis != 1)
            assert structure_diff["fixed_quantity"].count == (len(units) * 19 if axis == 5 else 0)
            assert (value_diff["fixed_quantity"].count > 0) == (axis == 5)
            rows[f"{axis}:{starter_name}"] = {
                "quote_rows_per_arm": admitted_quotes, "max_public_gross": maximum_gross,
                "reference_direct_inputs": direct_count, "direct_nominal_differences": direct_diff.result(),
                "value_differences": {name: value.result() for name, value in value_diff.items()},
                "structure_differences": {name: value.result() for name, value in structure_diff.items()},
            }
    return rows


def main():
    """Build the bounded Linux C fixture and archive pinned independently checked outputs."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    args = parser.parse_args()
    archived = ancestor_evidence(args.checkout.resolve())
    gcc = Path(shutil.which("gcc"))
    linker = Path(shutil.which("ld")).resolve()
    version = subprocess.check_output([gcc, "--version"], text=True).splitlines()[0]
    assert version.casefold() == PROTOCOL["tools"]["compiler"].casefold()
    assert hash_file(gcc) == PROTOCOL["tools"]["gcc_sha256"]
    assert hash_file(linker) == PROTOCOL["tools"]["ld_sha256"]
    source = HERE / "fixture.c"
    options = ("-std=c17", "-Wall", "-Wextra", "-Werror", "-O2", "-fPIC", "-shared")
    with TemporaryDirectory(prefix="llmlang-t03-cells-") as scratch:
        artifact = Path(scratch) / "fixture.so"
        subprocess.run([gcc, *options, source, "-o", artifact], check=True)
        assert artifact.stat().st_size < PROTOCOL["scratch_budget_mib"] * 1024 * 1024
        evidence = {"artifact_sha256": hash_file(artifact), "artifact_bytes": artifact.stat().st_size,
                    "compiler": version, "compile_options": options, "source_sha256": hash_file(source),
                    "linker_sha256": hash_file(linker), "python": platform.python_version(),
                    "runner_sha256": hash_file(Path(__file__)), "protocol_sha256": hash_file(HERE / "protocol.json"),
                    "source_revision": PROTOCOL["source_revision"], "archive": archived,
                    "cells": observe(ctypes.CDLL(str(artifact)))}
    print(json.dumps(evidence, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
