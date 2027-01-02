"""Research-only bounded obligation generation and admission for one countdown grammar."""

from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import re

HERE = Path(__file__).resolve().parent
FIXTURE = json.loads((HERE / "fixtures.json").read_bytes())
LOOP = FIXTURE["loop"]
ROLES = tuple(FIXTURE["prototype"]["requiredRoles"])
SHAPE = re.compile(r"\{ let mut remaining: U8 = n; while remaining > 0u8 \{ remaining = "
                   r"remaining( - 1u8)?; \} (remaining|1u8) \}")
DOMAIN = range(256)


def identity(source, rank, role):
    payload = ["countdown-admission-research/v1", FIXTURE["languageVersion"], LOOP["signature"],
               LOOP["functionalRules"], source, rank, role]
    return sha256(json.dumps(payload, separators=(",", ":")).encode()).hexdigest()


def generate(source, rank):
    """Derive four universal finite checks from the recognized exact source."""
    syntax = SHAPE.fullmatch(source)
    if not syntax or rank not in FIXTURE["prototype"]["ranks"]:
        raise ValueError("source or rank outside the research grammar")
    decrement = int(syntax[1] is not None)
    final = 0 if syntax[2] == "remaining" else 1

    def measure(state):
        return state if rank == "remaining" else 255 - state

    obligations = {
        "guard_progress": (state for state in DOMAIN if state and state - decrement not in DOMAIN),
        "rank_nonnegative": (state for state in DOMAIN if measure(state) < 0),
        "rank_decrease": (state for state in DOMAIN if state and measure(state - decrement) >= measure(state)),
        "functional_exit": (state for state in DOMAIN if not state and final != 0),
    }
    rows = []
    for role, unproved in obligations.items():
        witness = next(unproved, None)
        rows.append({"role": role, "identity": identity(source, rank, role), "witness": witness,
                     "status": "verified" if witness is None else "refuted"})
    return rows


def admit(source, rank, receipts):
    required = generate(source, rank)
    if Counter(row["identity"] for row in receipts) != Counter(row["identity"] for row in required):
        return "refused_inventory"
    if {row["identity"]: row for row in receipts} != {row["identity"]: row for row in required}:
        return "refused_evidence"
    if any(row["status"] != "verified" for row in required):
        return "refused_obligation"
    return "admitted"


def main():
    bodies = {name: LOOP["bodies"][name]["canonicalBody"] for name in FIXTURE["prototype"]["source"]}
    reference = bodies["reference"]
    rank, changed_rank = FIXTURE["prototype"]["ranks"]
    controls = {}
    for label, body, measure in (("reference", reference, rank), ("inverse", reference, changed_rank),
                                 ("stutter", bodies["stutter"], rank), ("wrong_exit", bodies["wrong_exit"], rank)):
        rows = generate(body, measure)
        assert tuple(row["role"] for row in rows) == ROLES
        controls[label] = {"rows": rows, "status": admit(body, measure, rows)}
    rows = controls["reference"]["rows"]
    for label, source, measure, supplied in (
        ("omit", reference, rank, rows[:-1]),
        ("duplicate", reference, rank, [*rows, rows[0]]),
        ("stale_rank", reference, changed_rank, rows),
        ("stale_body", bodies["stutter"], rank, rows),
        ("changed_verdict", reference, rank, [rows[0] | {"status": "refuted"}, *rows[1:]]),
    ):
        controls[label] = {"status": admit(source, measure, supplied)}
    print(json.dumps(controls, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
