"""Audit exact finite POB-033 observation obligations and the detached file receipt."""

import argparse
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import runpy
import subprocess


HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
BENCH = "research/formal-verification/PROOF-OBLIGATION-BENCHMARK"
GLOBALS = {"__builtins__": {}}
SCENARIOS = {
    "ordinary_success": ("reference", 1, 0, 0),
    "ordinary_failure": ("reference", 1, 1, 0),
    "missing_journal_admission": ("reference", 0, 1, 0),
    "ignore_undo_control": ("ignore_undo", 1, 1, 0),
    "return_only_control": ("return_only", 1, 1, 0),
    "before_prepare": ("reference", 1, 1, 1),
    "after_prepare": ("reference", 1, 1, 2),
    "after_tentative": ("reference", 1, 1, 3),
    "after_commit": ("reference", 1, 0, 4),
    "after_recovery_write": ("reference", 1, 1, 3),
}


def pin(checkout, relative):
    """Read a pinned file and compare the exact current bytes before use."""
    path = f"{BENCH}/{relative}"
    material = subprocess.check_output(["git", "-C", checkout, "show", PLAN["baseline"] + ":" + path], timeout=30)
    assert material == (checkout / path).read_bytes()
    return material


def helper(checkout, relative):
    """Load the existing restricted Boogie interpreter only after pin validation."""
    pin(checkout, relative)
    return runpy.run_path(str(checkout / BENCH / relative))


def admission(point):
    """List all allowed phase and branch pairs with a present journal."""
    available, old, failed, cut = point
    if available != 1 or old not in range(3):
        return False
    return cut in ((0, 1, 2, 3, 4) if failed == 0 else (0, 1, 2, 3, 5, 6)) if failed in (0, 1) else False


ACTIVE = {point for point in product((1,), range(3), range(2), range(7)) if admission(point)}
NATIVE = ACTIVE | set(product((0,), range(3), range(2), (0,)))


def projected(point, variant):
    """Build independent logical observation fields without executing LLMLang."""
    available, old, failed, cut = point
    if not available:
        return (0, 0, 0, old, old)
    if cut == 1:
        return (0, 0, 0, old, None)
    prior = old + (variant == "wrong_prior")
    incorrect_failure = bool(failed and cut == 0 and variant in ("ignore_undo", "return_only"))
    pending = cut in (2, 3, 5) or (incorrect_failure and variant == "return_only")
    incremented = (cut == 0 and (not failed or incorrect_failure)) or cut in (3, 4)
    state = old + incremented
    if variant == "wrong_prior" and (cut in (5, 6) or (cut == 0 and failed)):
        state = prior
    reply = None if cut else (old if incorrect_failure and variant == "return_only" else state)
    return (prior, 1, int(pending), state, reply)


def encode(fields):
    """Encode exact expected fields into the independent scalar carrier."""
    prior, prepared, pending, state, reply = fields
    return 256 * prior + 128 * prepared + 64 * pending + 16 * state + (4 * reply + 1 if reply is not None else 0)


def decode(packet):
    """Separate prior, flags, store and optional request reply in an observed packet."""
    prior, rest = divmod(packet, 256)
    prepared, rest = divmod(rest, 128)
    pending, rest = divmod(rest, 64)
    state, rest = divmod(rest, 16)
    reply, replied = divmod(rest, 4)
    assert replied in (0, 1) and (replied or reply == 0)
    return prior, prepared, pending, state, reply if replied else None


def exact_prior(point, packet):
    """Check O1 without constraining the fields that belong to O2."""
    prior, rest = divmod(packet, 256)
    prepared = rest // 128
    return (prior, prepared) == ((0, 0) if point[3] == 1 else (point[1], 1))


def procedure(wire, identifier):
    """Select one exact captured ordinary procedure and its terminating brace."""
    header, block = wire.split("procedure " + identifier + "(", 1)[1].split("\n{\n", 1)
    return header, block.split("\n}\n", 1)[0]


def inspect_proof(wire, proof, target, variant, label, reader, execute):
    """Recompute actual body behavior on every input and check the exact claim truth table."""
    selected, = [check for check in proof["checks"] if proof["checks_to_subject"][check["function"]] == {
        "implementation_hash": target["implementation"], "provided_contract_hash": target["contract"],
        "required_or_public_contract_hash": target["contract"],
    }]
    positive = label == "accepted"
    assert selected["body"] == ("verified" if positive else "error") and selected["refinement"] == "verified"
    saved = {record["obligation"]["kind"]: record for record in proof["runs"]
             if record["obligation"]["caller_impl_hash"] == target["implementation"]}
    assert {role: entry["status"] for role, entry in saved.items()} == {
        "body_conformance": "VERIFIED" if positive else "REJECTED", "public_refinement": "VERIFIED",
    }
    assert saved["public_refinement"]["obligation"]["public_contract_hash"] == target["contract"]
    header, body = procedure(wire, selected["body_procedure"])
    public, refinement = procedure(wire, selected["refinement_procedure"])
    guards = [line.strip()[9:-1] for line in header.splitlines() if line.strip().startswith("requires ")]
    assert guards == [line.strip()[9:-1] for line in public.splitlines() if line.strip().startswith("requires ")]
    goal, = [line.strip()[8:-1] for line in header.splitlines()
             if line.strip().startswith("ensures ") and "result_error == 0" in line]
    assert refinement.count(goal) == 2
    conditions = [reader["formula"](guard) for guard in guards]
    claim = reader["formula"](goal)
    instructions = reader["statements"](body)
    full = label != "wrong_prior_o1" and (not positive or variant == "reference")
    ledger = []
    for point in product(range(-1, 3), range(-1, 4), range(-1, 3), range(-1, 8)):
        env = {f"arg_{index}": value for index, value in enumerate(point)}
        assert all(eval(guard, GLOBALS, env) for guard in conditions) == (point in ACTIVE)
        if point not in ACTIVE:
            continue
        wanted = encode(projected(point, "reference"))
        for packet in range(-1, 1025):
            ok = exact_prior(point, packet) and (not full or packet == wanted)
            assert bool(eval(claim, GLOBALS, dict(env, result_value=packet, result_error=0))) == ok
            assert not eval(claim, GLOBALS, dict(env, result_value=packet, result_error=1))
        actual, error = execute(instructions, point)
        assert error == 0 and decode(actual) == projected(point, variant)
        ledger.append({"input": point, "observed": decode(actual), "O1": exact_prior(point, actual),
                       "O2": actual == wanted})
    assert len(ledger) == 33
    counts = {claim: sum(not row[claim] for row in ledger) for claim in ("O1", "O2")}
    assert counts["O1"] == (27 if variant == "wrong_prior" else 0)
    assert counts["O2"] == (0 if variant == "reference" else 27 if variant == "wrong_prior" else 3)
    return {"body": selected["body"], "refinement": selected["refinement"], "counts": counts, "ledger": ledger}


def observed(raw):
    """Decode actual native results and compare both evidence scopes independently."""
    by_mode = {}
    for mode, record in raw["native"].items():
        assert record["status"] == "unchecked"
        result = {}
        for variant, rows in record["rows"].items():
            values = {tuple(row[:-1]): decode(row[-1]) for row in rows}
            assert len(rows) == len(values) == 39 and values.keys() == NATIVE
            assert all(data == projected(point, variant) for point, data in values.items())
            result[variant] = values
        by_mode[mode] = result
    assert by_mode["O0"] == by_mode["O3"]
    return by_mode["O0"]


def file_view(view, value, prior):
    """Recompute canonical detached byte identities and compare store and undo presence."""
    state = {"value": value}
    undo = {"prior": prior, "tentative": prior + 1} if prior is not None else None
    objects = {"state.json": state}
    if undo is not None:
        objects["undo.json"] = undo
    digests = {name: sha256((json.dumps(row, sort_keys=True, separators=(",", ":")) + "\n").encode()).hexdigest()
               for name, row in objects.items()}
    assert view == {"state": state, "undo": undo, "file_sha256": digests}


def history_join(checkout, raw, native):
    """Observe exact legacy process states without pretending to rerun or prove the filesystem."""
    path = PLAN["historical_evidence"]
    receipt = pin(checkout, path)
    old_run = json.loads(receipt)
    root = Path(path).parent
    assert raw["sources"][BENCH + "/" + path] == sha256(receipt).hexdigest()
    for filename, key in (("journal.py", "journal_worker_sha256"), ("protocol.json", "protocol_sha256")):
        assert old_run[key] == raw["sources"][f"{BENCH}/{root}/{filename}"] == sha256(pin(checkout, root / filename)).hexdigest()
    assert old_run["historical"]["case_sha256"] == sha256(pin(checkout, PLAN["case"])).hexdigest()
    assert old_run["observed_maintained_proof_routing_cases"] == 0
    observed_rows = old_run["local"]["observations"]
    assert {(row["old"], row["scenario"]) for row in observed_rows} == set(product(range(3), SCENARIOS))
    assert len(observed_rows) == 30
    matched = []
    for row in observed_rows:
        old, scenario = row["old"], row["scenario"]
        variant, available, failed, cut = SCENARIOS[scenario]
        prior, prepared, pending, store, reply = native[variant][(available, old, failed, cut)]
        file_view(row["initial_files"], old, None)
        file_view(row["after_update"], store, prior if pending else None)
        status = row["update"]["reply"]
        assert (None if status is None else status["returned_value"]) == reply
        if row["after_stopped_recovery"]:
            assert scenario == "after_recovery_write"
            p, _, still_pending, restored, _ = native["reference"][(1, old, 1, 5)]
            assert still_pending
            file_view(row["after_stopped_recovery"], restored, p)
        else:
            assert scenario != "after_recovery_write"
        terminal = native["reference"][(1, old, 1, 6)][3] if pending else store
        assert len(row["recoveries"]) == 2
        for recovery in row["recoveries"]:
            file_view(recovery["files"], terminal, None)
            assert recovery["process"]["reply"]["returned_value"] == terminal
        matched.append({"scenario": scenario, "input": [available, old, failed, cut], "variant": variant,
                        "after_update": [store, prior if pending else None, reply], "after_recovery": terminal,
                        "used_recovery_checkpoint": bool(pending)})
    return {"receipt_sha256": sha256(receipt).hexdigest(), "matched": matched,
            "pending_histories": sum(row["used_recovery_checkpoint"] for row in matched),
            "historical_receipt": path}


def audit(args):
    """Join all three evidence layers and retain exact confirmed-source discriminators."""
    raw = json.loads(args.receipt.read_bytes())
    reader = helper(args.checkout, "POB015-DEFINED-DIVISION-01/check.py")
    execute = helper(args.checkout, "POB-037-COMMIT-MARKER/audit.py")["execute"]
    proved = {}
    for label, unit in raw["proof"].items():
        proof = unit["evidence"]
        wire = (args.wire / (label + ".bpl")).read_bytes()
        assert sha256(wire).hexdigest() == proof["wire_sha256"]
        positive = label == "accepted"
        assert unit["gate"] == ("published" if positive else "VerificationFailed")
        assert proof["status"] == ("VERIFIED" if positive else "REJECTED")
        outputs = {variant: inspect_proof(wire.decode(), proof, target, variant, label, reader, execute)
                   for variant, target in unit["expected_scope"].items()}
        witness = None
        if positive:
            assert not proof["failures"]
        else:
            failure, = proof["failures"]
            variant, = outputs
            reported = failure["evidence"]
            point = tuple(reported["arguments"][name] for name in ("available", "old", "failed", "cut"))
            packet = reported["observed_outcome"]["value"]
            assert point in ACTIVE and reported["status"] == "confirmed-source"
            assert reported["observed_outcome"]["error"] is None and decode(packet) == projected(point, variant)
            assert (not exact_prior(point, packet) if variant == "wrong_prior"
                    else point[2:] == (1, 0) and exact_prior(point, packet) and decode(packet) != projected(point, "reference"))
            witness = {"input": point, "observed": decode(packet), "expected": projected(point, "reference")}
        proved[label] = {"subjects": outputs, "witness": witness}
    for name in ("ignore_undo", "return_only"):
        strong = raw["proof"][name + "_full"]["expected_scope"][name]
        weak = raw["proof"]["accepted"]["expected_scope"][name]
        assert strong["canonicalBody"] == weak["canonicalBody"] and strong["contract"] != weak["contract"]
    native = observed(raw)
    return {"proof": proved, "native_variants": len(native), "native_inputs_per_variant_per_mode": 39,
            "archived_join": history_join(args.checkout, raw, native)}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for argument in ("checkout", "receipt", "wire"):
        parser.add_argument(argument, type=Path)
    print(json.dumps(audit(parser.parse_args()), indent=2, sort_keys=True))
