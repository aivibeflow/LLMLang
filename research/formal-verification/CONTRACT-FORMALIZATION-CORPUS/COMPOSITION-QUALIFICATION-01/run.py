"""Check the CF-007 financial frame and CF-008 sequence ownership controls."""

import argparse
from collections import Counter
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import platform
import re
import subprocess

HERE = Path(__file__).resolve().parent
CORPUS = HERE.parent


def bank_oracle(state, amount, approved):
    """Derive observable outcomes directly from the source requirements."""
    a, b, r, c = state
    charge = min(50, -(-amount // 100))
    if a < amount + charge:
        return False, state, ("fee", "reserve")
    if not approved:
        return False, state, ("fee", "reserve", "risk", "refund")
    return True, (a - amount - charge, b + amount, r, c + charge), ("fee", "reserve", "risk", "settle")


def bank_model(state, amount, approved, variant):
    """Compose the scoped abstract callee guarantees and inject one selected defect."""
    a, b, r, c = state
    charge = min(50, (amount + 99) // 100)
    if variant == "fee_floor":
        charge = min(50, amount // 100)
    held = amount + charge
    trace = ["fee", "reserve"]
    if a < held:
        return False, state, tuple(trace)
    interim = a - held, b, r + held, c
    assert min(interim) >= 0 and sum(interim) == sum(state) and interim[2] >= held
    if variant != "skip_risk":
        trace.append("risk")
    if not approved and variant != "skip_risk":
        trace.append("refund")
        refund = amount if variant == "omit_fee_refund" else held
        outcome = interim[0] + refund, interim[1], interim[2] - refund, interim[3]
        return False, outcome, tuple(trace)
    trace.append("settle")
    final = interim[0], interim[1] + amount, interim[2] - held, interim[3] + charge
    return True, final, tuple(trace)


def bank_cases():
    """Vary fees and admission at exact crossing points, with an independent oracle."""
    counts = {}
    witnesses = {}
    amounts = (1, 99, 100, 101, 999, 3000, 4999, 5000, 5001)
    for variant in ("reference", "omit_fee_refund", "skip_risk", "fee_floor"):
        count = Counter()
        for amount, reserved, receiver, treasury, funded, approved in product(
                amounts, (0, 7), (0, 2), (0, 5), (-1, 0, 1), (False, True)):
            exact_fee = min(50, -(-amount // 100))
            state = (amount + exact_fee + funded, receiver, reserved, treasury)
            expected = bank_oracle(state, amount, approved)
            seen = bank_model(state, amount, approved, variant)
            count["cases"] += 1
            count["wrong_exact_behavior"] += seen != expected
            count["wrong_conservation"] += sum(seen[1]) != sum(state)
            count["wrong_reserve_restoration"] += seen[1][2] != reserved
            if seen != expected and variant not in witnesses:
                witnesses[variant] = {"state": state, "amount": amount, "risk": approved,
                                      "observed": seen, "expected": expected}
        assert count["wrong_exact_behavior"] == 0 if variant == "reference" else count["wrong_exact_behavior"] > 0
        counts[variant] = count
    expected = bank_oracle((10000, 2000, 7, 0), 3000, False)
    mutant = bank_model((10000, 2000, 7, 0), 3000, False, "omit_fee_refund")
    assert expected[1] == (10000, 2000, 7, 0)
    assert mutant[1] == (9970, 2000, 37, 0) and sum(mutant[1]) == sum(expected[1])
    return {"counts": counts, "first_witnesses": witnesses, "published_mutant_witness": mutant}


def pipe_cases():
    """Enumerate abstract accepted-prefix and failure-suffix states at small sizes."""
    counts = Counter()
    witnesses = {}
    for length in range(6):
        for items in product((0, 1), repeat=length):
            payload = bytes(items)
            for consumed in range(length + 1):
                for written in range(consumed + 1):
                    history = payload[:consumed]
                    accepted = payload[:written]
                    pending = payload[written:consumed]
                    assert history == accepted + pending
                    counts["boundary_states"] += 1
                    # Read only at an empty pending boundary.
                    if not pending:
                        for size in range(1, min(2, length - consumed) + 1):
                            data = payload[consumed:consumed + size]
                            assert history + data == accepted + data == payload[:consumed + size]
                            counts["legal_reads"] += 1
                    for k in range(1, len(pending) + 1):
                        expected = payload[:written + k], payload[written + k:consumed]
                        result = accepted + pending[:k], pending[k:]
                        counts["legal_writes"] += 1
                        assert result == expected and b"".join(result) == history
                        counts["short_return_mismatches"] += int(k < len(pending))
                        if k < len(pending):
                            witnesses.setdefault("short_return", {
                                "consumed": history.hex(), "pending": pending.hex(), "accepted_count": k,
                                "reported_by_mutant": written + len(pending), "required_written": written + k,
                                "required_suffix": expected[1].hex(),
                            })
                        altered = accepted + pending[:k][::-1]
                        counts["reversed_write_mismatches"] += int(altered != expected[0])
                        if altered != expected[0]:
                            assert len(altered) == len(expected[0])
                            witnesses.setdefault("reverse_write", {"expected": expected[0].hex(),
                                                                    "mutant": altered.hex()})
                    if pending:
                        counts["no_progress_or_failure_without_effect"] += 1
                        assert accepted + pending == history
    assert set(witnesses) == {"short_return", "reverse_write"}
    return {"counts": counts, "first_witnesses": witnesses}


def main():
    """Recheck Lean terms, pin original requirements and emit scoped observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lean", required=True, type=lambda path: Path(path).resolve(strict=True))
    args = parser.parse_args()
    theory = HERE / "Composition.lean"
    version = subprocess.check_output([args.lean, "--version"], text=True).strip()
    assert "611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9" in version
    raw = subprocess.check_output([args.lean, "-DwarningAsError=true", theory], text=True, timeout=60)
    audit = {}
    for line in raw.splitlines():
        match = re.fullmatch(r"'([^']+)' depends on axioms: \[(.*)\]", line)
        assert match, line
        name, premises = match.groups()
        used = set(premises.split(", "))
        assert used <= {"propext", "Quot.sound", "Classical.choice"}, name
        audit[name] = sorted(used)
    assert len(audit) == 12
    case_paths = (CORPUS / "cases/CF-007-compositional-bank-transfer.md",
                  CORPUS / "cases/CF-008-linux-pipe-transfer.md")
    print(json.dumps({
        "python": platform.python_version(), "lean": version, "axioms": audit,
        "inputs_sha256": {path.name: sha256(path.read_bytes()).hexdigest()
                          for path in (theory, Path(__file__).resolve(), *case_paths)},
        "bank": bank_cases(), "pipe": pipe_cases(),
    }, indent=2))


if __name__ == "__main__":
    main()
