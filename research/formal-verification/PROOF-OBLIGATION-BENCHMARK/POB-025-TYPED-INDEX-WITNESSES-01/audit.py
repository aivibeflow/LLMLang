"""Audit exact POB-025 source slots, byte values and the actual sequence guard."""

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
PRIOR = "research/formal-verification/RT-33/SMT-FIRST-BYTE-COMBINATION-01/audit.py"
DIRECT = ("direct_reference", "direct_alternative", "direct_shifted")
ALPHABET = (0, 128, 255)


def read(path):
    material = path.read_bytes()
    return json.loads(decompress(material) if path.suffix == ".gz" else material)


def load_helper(checkout):
    path = checkout / PRIOR
    exact = subprocess.check_output(["git", "-C", checkout, "show", f"{BASE}:{PRIOR}"])
    assert exact == path.read_bytes()
    return runpy.run_path(str(path))


def count_reads(raw):
    """Reconstruct exact physical indices and observed bytes directly from native returns."""
    proof = raw["direct_proofs"]
    for row in proof.values():
        report = row["report"]["report"]
        assert report["status"] == "UNSUPPORTED" and row["gate"] == "VerificationFailed"
        assert {item["kind"] for item in report["unsupported"]} == {"body_conformance", "public_refinement"}
        assert not row["assertions"]
    raw = raw["direct_native"]
    assert raw["native_check_status"] == "NO_OBLIGATIONS"
    by_group = {}
    for mode, receipt in raw["modes"].items():
        assert receipt["status"] == "unchecked"
        by_group[mode] = {}
        for column, name in enumerate(DIRECT):
            expected = raw["expected"][name]
            observations = receipt["actual"]
            assert len(observations) == len(expected) == 220
            counts = {"corpus": Counter(), "varied": Counter()}
            for index, row in enumerate(expected):
                data, wanted = row["input"]
                result = observations[index][column]
                tally = counts[row["group"]]
                tally["inputs"] += 1
                assert result == row["returned"]
                if not 0 <= wanted < len(data):
                    assert not row["admitted"] and result == -1 and row["selected"] is None
                    tally["outside"] += 1
                    continue
                tally["admitted"] += 1
                expected_index = wanted + int(name == "direct_shifted")
                if expected_index >= len(data):
                    assert result == -2 and row["selected"] is None
                    tally["guarded_miss"] += 1
                    continue
                selected, byte = divmod(result, 256)
                assert selected == expected_index == row["selected"]
                assert byte == data[selected] == row["observed_byte"]
                assert data[wanted] == row["expected_byte"]
                tally["selected"] += 1
                tally["wrong_address"] += selected != wanted
                tally["wrong_byte"] += byte != data[wanted]
                tally["same_byte_different_address"] += byte == data[wanted] and selected != wanted
            by_group[mode][name] = {group: dict(totals) for group, totals in counts.items()}
    assert by_group["O0"] == by_group["O3"]
    return by_group


def check_scan(label, row, audit):
    """Separate boundedness of the shifted read from its wrong selected element."""
    wire = row["assertions"]
    domain, violation = audit["decoded_assertions"](wire)
    assert violation[0] == "or"
    shifted = label == "scan_shifted"
    address = ["+", "cursor", "1"] if shifted else "cursor"
    safe = ["not", ["and", ["<=", "0", address], ["<", address, "len"]]]
    bound_goal, = [conjunct for conjunct in violation[1:] if conjunct[-1] == safe]
    assert ["<", "cursor", "len"] in bound_goal
    if shifted:
        assert ["<", address, "len"] in bound_goal
        assert "(select bytes (+ cursor 1))" in wire and "(store indices calls (+ cursor 1))" in wire
    else:
        assert "(select bytes cursor)" in wire and "(store indices calls cursor)" in wire
    result = []
    for length in range(4):
        for tape in product(ALPHABET, repeat=length):
            for needle in ALPHABET:
                for cursor in range(length + 1):
                    if needle in tape[:cursor]:
                        break
                    byte, array = audit["Byte"], audit["Array"]
                    environment = {"len": length, "cursor": cursor, "calls": cursor, "max_usize": 2**64 - 1,
                                   "bytes": array(byte(0), {i: byte(item) for i, item in enumerate(tape)}),
                                   "needle": byte(needle), "yielded": array(False, {}),
                                   "indices": array(-1, {i: i for i in range(cursor)})}
                    requested = cursor if cursor < length else None
                    selected = cursor + int(shifted)
                    selected = selected if selected < length else None
                    ref_byte = tape[requested] if requested is not None else None
                    actual_byte = tape[selected] if selected is not None else None
                    assert audit["interpret"](domain, environment)
                    assert not audit["interpret"](bound_goal, environment)
                    rejected = audit["interpret"](violation, environment)
                    assert rejected == (shifted and requested is not None), (tape, needle, cursor, rejected)
                    result.append({"bytes": tape, "needle": needle, "cursor": cursor, "expected_index": requested,
                                   "selected_index": selected, "expected_byte": ref_byte, "observed_byte": actual_byte,
                                   "bound_violation": False, "query_violation": rejected})
    return result


def typed_witness(z3, scan):
    """Query the exact previous wire with a fully defined small byte witness."""
    pin = "\n(assert (= len 2))\n(assert (= cursor 0))\n(assert (= calls 0))\n"
    pin += "(assert (= needle #xff))\n(assert (= (select bytes 0) #x00))\n(assert (= (select bytes 1) #xff))\n"
    witnessed = {}
    for name, row in scan.items():
        wanted = "sat" if name == "scan_shifted" else "unsat"
        query = "(set-option :produce-models true)\n" + row["assertions"] + pin + "(check-sat)\n"
        if wanted == "sat":
            query += "(get-value ((select bytes cursor) (select bytes (+ cursor 1))))\n"
        query += "(exit)\n"
        checked = subprocess.run([z3, "-in", "-smt2"], input=query, text=True, capture_output=True, timeout=12)
        assert checked.returncode == 0 and not checked.stderr and checked.stdout.splitlines()[0] == wanted
        if wanted == "sat":
            assert "((select bytes cursor) #x00)" in checked.stdout
            assert "((select bytes (+ cursor 1)) #xff)" in checked.stdout
        witnessed[name] = {"assertions_sha256": sha256(row["assertions"].encode()).hexdigest(), "extra": pin,
                           "stdout": checked.stdout, "exit": checked.returncode}
    return witnessed


def replay(z3, row, expected):
    """Replay the full exact violation assertion stream as submitted."""
    query = row["assertions"] + "\n(check-sat)\n(exit)\n"
    solver = subprocess.run([z3, "-in", "-smt2"], input=query, text=True, capture_output=True, timeout=12)
    assert solver.returncode == 0 and not solver.stderr and solver.stdout.strip() == expected
    return expected


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "first", "second", "z3"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    first, second = read(args.first), read(args.second)
    assert sha256(args.z3.read_bytes()).hexdigest() == first["tools"]["z3"]
    identity = {}
    for mode, row in first["direct_native"]["modes"].items():
        corresponding = second["direct_native"]["modes"][mode]
        identity[mode] = {key: row.pop(key) == corresponding.pop(key)
                          for key in ("library_sha256", "observer_sha256")}
    assert first == second
    helper = load_helper(args.checkout)
    scans = {}
    for label, row in first["scan"].items():
        reference = label == "scan_reference"
        assert row["status"] == ("VERIFIED" if reference else "UNKNOWN")
        assert row["gate"] == ("published" if reference else "VerificationFailed")
        rows = check_scan(label, row, helper)
        counts = {"head_states": len(rows),
                  "selected": sum(case["selected_index"] is not None for case in rows),
                  "wrong_slot_while_in_bounds": sum(case["selected_index"] not in (None, case["expected_index"]) for case in rows),
                  "wrong_byte_while_in_bounds": sum(case["observed_byte"] not in (None, case["expected_byte"]) for case in rows),
                  "skipped_expected_read": sum(case["expected_index"] is not None and case["selected_index"] is None for case in rows),
                  "query_violations": sum(case["query_violation"] for case in rows),
                  "bound_violations": sum(case["bound_violation"] for case in rows)}
        scans[label] = {"counts": counts, "exact_smt_replay": replay(args.z3, row, "unsat" if reference else "sat"),
                        "rows": rows}
    print(json.dumps({"script_sha256": sha256(Path(__file__).read_bytes()).hexdigest(),
                      "native_identity_agreement": identity, "direct": count_reads(first), "scan": scans,
                      "separate_bounded_solver_witness": typed_witness(args.z3, first["scan"])},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
