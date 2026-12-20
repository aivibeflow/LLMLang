"""Recompute the POB-035 finite contract and actual submitted Boogie behavior."""

import argparse
from collections import Counter
from gzip import decompress
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import runpy
import subprocess

HERE = Path(__file__).resolve().parent
BASE = json.loads((HERE / "protocol.json").read_bytes())["baseline"]
BENCH = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK"
VARIANTS = ("reference", "alternative", "mutation", "reversed_proposal")
HISTORIES = ("EeDd", "EDed", "EDde", "DEed", "DEde", "DdEe")
GLOBALS = {"__builtins__": {}}


def read(path):
    data = path.read_bytes()
    return json.loads(decompress(data) if path.suffix == ".gz" else data)


def helper(checkout, name):
    relative = f"{BENCH}/{name}"
    local = checkout / relative
    source = subprocess.check_output(["git", "-C", checkout, "show", f"{BASE}:{relative}"])
    assert source == local.read_bytes()
    return runpy.run_path(str(local))


def decode(registry):
    """Enumerate interval orders from endpoints, independently of the runner's FIFO simulation."""
    atomic, enq_inv, enq_ret, deq_inv, deq_ret = registry
    positions = enq_inv, enq_ret, deq_inv, deq_ret
    assert tuple(sorted(positions)) == (0, 1, 2, 3) and enq_inv < enq_ret and deq_inv < deq_ret
    placed = dict(zip(positions, "EeDd", strict=True))
    order = "".join(placed[index] for index in range(4))
    if enq_ret < deq_inv:
        return atomic, order, {"ED": 1}
    if deq_ret < enq_inv:
        return atomic, order, {"DE": None}
    return atomic, order, {"ED": 1, "DE": None}


def interpretation(code, legal):
    """Decode the order and reply fields and evaluate the original two claims separately."""
    assert code in range(4)
    chosen = ("DE", "ED")[code >> 1]
    value = 1 if code & 1 else None
    return {"o1": chosen in legal, "o2": value in legal.values(),
            "proposal_explains_reply": chosen in legal and legal[chosen] == value}


def check_native(rows):
    """Count only atomic histories in the contract denominator."""
    confirmed = {}
    for row in rows:
        atomic, history, allowed = decode(row["input"])
        assert row["history"] == history and bool(atomic) == row["admitted"] and allowed == row["legal"]
        observed = row["tag"]
        assert interpretation(observed, allowed) == {key: row[key] for key in interpretation(observed, allowed)}
        assert row["proposal"] == ("ED" if observed >= 2 else "DE")
        assert row["reply"] == (1 if observed % 2 else None)
        assert tuple(row["input"]) not in confirmed
        confirmed[tuple(row["input"])] = observed
    assert len(rows) == 12
    assert {(row["admitted"], row["history"]) for row in rows} == set(product((False, True), HISTORIES))
    return confirmed


def check_boogie(record, body, guards, matcher, variant, roles, observed):
    """Read the submitted body and public refinement, then evaluate all return tags."""
    report = record["report"]
    selected, = report["checks"]
    identities = report["identities"][selected["function"]]
    assert identities["implementation_hash"] == record["subject"]["implementation"]
    assert identities["provided_contract_hash"] == identities["required_or_public_contract_hash"] == record["subject"]["contract"]
    original, logic = body.split(f'procedure {selected["body_procedure"]}(', 1)[1].split("\n{\n", 1)
    public, refinement = body.split(f'procedure {selected["refinement_procedure"]}(', 1)[1].split("\n{\n", 1)
    refinement = refinement.split("\n}\n", 1)[0]
    requirements = [line.strip()[9:-1] for line in original.splitlines() if line.strip().startswith("requires ")]
    guarantee, = [line.strip()[8:-1] for line in original.splitlines() if "ensures " in line and "result_error == 0" in line]
    assert requirements == [line.strip()[9:-1] for line in public.splitlines() if line.strip().startswith("requires ")]
    assert refinement.count(guarantee) == 2
    assert f'assert {{:msg "provider strengthens public preconditions"}} {requirements[-1]};' in refinement
    preconditions = [guards["formula"](text) for text in requirements]
    condition = guards["formula"](guarantee)
    code = guards["statements"](logic.split("\n}\n", 1)[0])
    admitted = {values for values in observed if values[0] == 1}
    failures = []
    for values in product(range(-1, 3), *([range(-1, 5)] * 4)):
        variables = {f"arg_{index}": value for index, value in enumerate(values)}
        assert all(eval(query, GLOBALS, variables) for query in preconditions) == (values in admitted)
    for values, native_value in observed.items():
        outcome, error = matcher(code, values)
        assert error == 0 and outcome == native_value, (variant, roles, values, outcome, native_value)
        if values not in admitted:
            continue
        _, history, orders = decode(values)
        variables = {f"arg_{index}": value for index, value in enumerate(values)}
        for tag, error in product(range(-1, 5), (0, 1)):
            expect = error == 0 and tag in range(4) and all(interpretation(tag, orders)[role] for role in roles)
            assert eval(condition, GLOBALS, dict(variables, result_value=tag, result_error=error)) == expect
        if not all(interpretation(outcome, orders)[role] for role in roles):
            failures.append(history)
    assert record["gate"] == ("VerificationFailed" if failures else "published")
    return sorted(failures)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for label in ("checkout", "first", "second", "wires"):
        parser.add_argument(label, type=Path)
    args = parser.parse_args()
    ledgers = [read(path) for path in (args.first, args.second)]
    wires = read(args.wires)
    assert set(wires) == set(ledgers[0]["wires"])
    for name, wire in wires.items():
        assert sha256(wire.encode()).hexdigest() + ".bpl" == name
    guards = helper(args.checkout, "POB015-DEFINED-DIVISION-01/check.py")
    execute = helper(args.checkout, "POB-037-COMMIT-MARKER/audit.py")["execute"]
    report = {"native": {}, "proof": {}, "profile_differences": [], "candidate_order_reply_disagreements": {}}
    artifact_ids = []
    for ledger in ledgers:
        assert ledger["plain_native"]["verification_status"] == "NO_OBLIGATIONS"
        modes = ledger["plain_native"]["modes"]
        archive = {}
        for mode, evidence in modes.items():
            assert evidence["verification_status"] == "unchecked"
            archive[(mode, "elf_sha256")] = evidence.pop("elf_sha256")
        artifact_ids.append(archive)
    assert ledgers[0] == ledgers[1]
    records = ledgers[0]
    for variant in VARIANTS:
        observed = check_native(records["plain_native"]["modes"]["O0"]["rows"][variant])
        assert observed == check_native(records["plain_native"]["modes"]["O3"]["rows"][variant])
        assert observed == check_native(records["expected"][variant])
        report["native"][variant] = {"admitted": 6, "outside_assumption": 6}
        report["proof"][variant] = {}
        for label, proof in records["proofs"][variant].items():
            wire = wires[proof["report"]["boogie_source_sha256"] + ".bpl"]
            rejected = check_boogie(proof, wire, guards, execute, variant, label.split("_"), observed)
            report["proof"][variant][label] = {"gate": proof["gate"], "failed_histories": rejected}
        report["candidate_order_reply_disagreements"][variant] = [
            row["history"] for row in records["expected"][variant]
            if row["admitted"] and row["o1"] and row["o2"] and not row["proposal_explains_reply"]
        ]
    report["profile_differences"] = [
        row["history"] for row, peer in zip(records["expected"]["reference"], records["expected"]["alternative"], strict=True)
        if row["admitted"] and row["tag"] != peer["tag"]
    ]
    report["authoring_verdicts"] = dict(Counter(row["gate"] for records in report["proof"].values() for row in records.values()))
    report["elf_digest_agreement"] = {mode: artifact_ids[0][mode, "elf_sha256"] == artifact_ids[1][mode, "elf_sha256"]
                                      for mode in ("O0", "O3")}
    print(json.dumps(report, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
