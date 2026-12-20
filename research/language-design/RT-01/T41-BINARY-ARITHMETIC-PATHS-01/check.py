"""Bind archived T41 source and ELF and replay reached bytes without a disassembler."""

import argparse
from collections import Counter
from gzip import decompress
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import re

from elf import target_entries
from x64 import MASK64, execute, partition


HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
RT = "research/language-design/RT-01"
SOURCE_CASE = f"{RT}/T41-CHECKED-ARRAY-SUM-01"
TRACE = f"{RT}/T41-NATIVE-READ-ORDER-01"
ARITH = f"{RT}/T41-LOADED-ARITHMETIC-01"
FIELDS = ("tag", "total", "index")
LOW, HIGH = -(1 << 63), (1 << 63) - 1
JUMP_PCS = {"index": (3, 35, 49, 54, 59, 96), "tag": (3, 35, 49, 54, 59, 95), "total": (3, 35, 49, 54, 59, 95)}
EXPECTED_BRANCHES = {
    "index": [("e", 99), ("ns", 51), ("l", 98), ("o", 102), ("e", 99), ("ne", 32)],
    "tag": [("e", 98), ("ns", 51), ("l", 97), ("o", 101), ("e", 98), ("ne", 32)],
    "total": [("e", 97), ("ns", 51), ("l", 97), ("o", 100), ("e", 99), ("ne", 32)],
}
SET_PCS = {"index": (72, 85), "tag": (68, 81), "total": (68, 81)}
SET_REGS = {"index": (9, 10), "tag": (10, 11), "total": (9, 10)}


def digest(raw):
    return sha256(raw).hexdigest()


def archived_inputs():
    """Load the original per-file identities without relying on a surviving PR ref."""
    evidence = (HERE / "evidence.json").read_bytes()
    if digest(evidence) != "f61d54427ba018889ddbeda469f2822fa993de50109f20612a4f0f7a2a942faa":
        raise ValueError("unexpected archived T41 receipt")
    original = json.loads(evidence)
    if original["baseline"] != PLAN["baseline"]:
        raise ValueError("T41 baseline mismatch")
    return original["prior_inputs"]


PINNED = archived_inputs()


def read_pinned(checkout, relative):
    """Require the exact reviewed input at its original repository location."""
    path = checkout / relative
    if relative not in PINNED or path.resolve() != path or not path.is_file():
        raise ValueError(f"unregistered or redirected T41 input: {relative}")
    raw = path.read_bytes()
    if digest(raw) != PINNED[relative]:
        raise ValueError(f"T41 input digest mismatch: {relative}")
    return raw


def bind_source(template, source, native):
    table = source["variants"]["reference"]["subject"]
    body = template["canonicalBody"].strip().replace("@PACKAGE@", "t41_reference")
    assert digest(body.encode()) == table["body_sha256"]
    assert native["subject"] == table["implementation"]
    signature, outcome_hash = table["signature"]["function_signature_content"].split(" -> ")
    assert signature == "(values: CConstPtr<I64>, n: U64)"
    enum = json.loads(outcome_hash)["constant_hash"]
    expected = body.replace("constant::t41_reference::Outcome", "Constant_" + enum)
    assert re.sub(r"\s+", "", expected) == re.sub(r"\s+", "", table["canonical_body"])
    assumption = table["premise"]
    assert (assumption["primitive"], assumption["status"], table["verification"]) == (
        "unsafe_source", "ASSUMED", "ASSUMPTIONS_RECORDED",
    )
    calls = assumption["calls"]
    assert len(calls) == 3 and all(row["callee_impl_hash"] == table["implementation"] for row in calls)
    assert len({row["caller_impl_hash"] for row in calls}) == 3
    return table


def oracle(values):
    partial = 0
    read_order = []
    for index, value in enumerate(values):
        read_order.append(index)
        partial += value
        if partial < LOW or HIGH < partial:
            return {"tag": 1, "total": 0, "index": index}, read_order
    return {"tag": 0, "total": partial, "index": 0}, read_order


def read_trace(data, historical):
    assert digest(decompress(data)) == historical["stream_sha256"]
    records = [json.loads(row) for row in decompress(data).splitlines()]
    assert records and len({(entry["field"], tuple(entry["input"])) for entry in records}) == len(records)
    return records


def raw_entry(artifact, archived):
    entries = target_entries(artifact, [f"llmlang_c_{field}" for field in FIELDS])
    selected = {}
    for field in FIELDS:
        actual = entries[f"llmlang_c_{field}"]
        code, entry = actual.pop("data"), actual["virtual_address"]
        expected = archived[field]
        assert entry == expected["entry"] and digest(code) == expected["entry_sha256"]
        listing = {int(key)-entry: value for key, value in expected["instructions"].items()}
        steps = partition(code)
        for pc, item in steps.items():
            assert bytes.fromhex(listing[pc]["bytes"]) == code[pc:item.ends]
        assert [pc for pc, item in steps.items() if item.operation == "jump"] == list(JUMP_PCS[field])
        assert [steps[pc].operands for pc in JUMP_PCS[field]] == EXPECTED_BRANCHES[field]
        assert [pc for pc, item in steps.items() if item.operation == "set"] == list(SET_PCS[field])
        selected[field] = {"elf": actual, "code": code, "steps": steps, "sha256": digest(code)}
    return selected


def public_result(field, result):
    if field == "total" and result["status"] == "return" and result["payload"] > HIGH:
        return result | {"payload": result["payload"] - (MASK64 + 1)}
    return result


def compare_calls(entries, records):
    counts = Counter()
    pcs = Counter()
    tails = Counter()
    load_counts = Counter()
    result = []
    for row in records:
        field, inputs = row["field"], row["input"]
        actual = public_result(field, execute(entries[field]["steps"], inputs))
        expected_payload, expected_reads = oracle(inputs)
        assert expected_reads == row["read_indices"] and expected_payload[field] == row["payload"], row
        expected = {key: row[key] for key in ("instructions", "payload", "read_indices")} | {"status": "return"}
        assert actual == expected, (field, inputs, actual, expected)
        counts[field] += 1
        pcs[field] += len(actual["instructions"])
        tails[field] += len(inputs) - len(actual["read_indices"])
        load_counts[field] += len(actual["read_indices"])
        result.append({"field": field, "input": inputs, **actual})
    return {"cases": dict(counts), "instructions": dict(pcs), "skipped_suffix": dict(tails), "load_counts": dict(load_counts),
            "stream_sha256": digest(json.dumps(result, separators=(",", ":"), sort_keys=True).encode())}


def detached(entries):
    code = entries["total"]["code"]
    controls = {
        "inclusive_lower": (49, 0x7c, 0x7e, (LOW,)),
        "inclusive_upper": (83, 0x9f, 0x9d, (HIGH-1, 1)),
        "early_finish_same_value": (59, 0x74, 0x75, (0, 0)),
    }
    results = {}
    for label, (offset, old, new, inputs) in controls.items():
        assert code[offset] == old
        candidate = code[:offset] + bytes((new,)) + code[offset+1:]
        original = public_result("total", execute(entries["total"]["steps"], inputs))
        changed = public_result("total", execute(partition(candidate), inputs))
        expected_words, expected_reads = oracle(inputs)
        assert original["payload"] == expected_words["total"] and original["read_indices"] == expected_reads
        same_value = original["payload"] == changed["payload"]
        same_reads = original["read_indices"] == changed["read_indices"]
        assert (same_value, same_reads) == ((True, False) if label == "early_finish_same_value" else (False, True))
        results[label] = {"byte_offset": offset, "old": old, "new": new, "inputs": inputs, "base": original,
                          "modeled_variant": changed, "scalar_accepts": same_value, "effect_accepts": same_value and same_reads}
    return results


def lean_fixture(entries):
    rows = []
    sets = []
    for field in FIELDS:
        code = entries[field]["code"]
        for pc in JUMP_PCS[field]:
            (_, target) = entries[field]["steps"][pc].operands
            kind = {0x70: ".o", 0x74: ".e", 0x75: ".ne", 0x79: ".ns", 0x7c: ".l"}[code[pc]]
            rows.append(f"  ({pc}, {code[pc]}, {code[pc+1]}, {kind}, {target})")
        for pc, dest in zip(SET_PCS[field], SET_REGS[field], strict=True):
            rex, escape, condition, mode = code[pc:pc+4]
            assert entries[field]["steps"][pc].operands == (dest, "g")
            sets.append(f"  ({rex}, {escape}, {condition}, {mode}, {dest})")
    return ("import BinaryFlags\n\nopen T41Binary\n\n"
            "def captured : List (Nat × Nat × Nat × Cond × Nat) := [\n" + ",\n".join(rows) + "\n]\n\n"
            "theorem captured_exact : captured.all (fun (pc, op, byte, kind, target) =>\n"
            "  decodeBranch pc op byte == some (kind, target)) = true := by decide\n\n"
            "def capturedSets : List (Nat × Nat × Nat × Nat × Nat) := [\n" + ",\n".join(sets) + "\n]\n\n"
            "theorem set_bytes_exact : capturedSets.all (fun (rex, escape, cond, mode, dest) =>\n"
            "  decodeSetGreater rex escape cond mode == some dest) = true := by decide\n\n"
            "theorem changed_set_not_admitted : decodeSetGreater 65 15 157 194 = none := by decide\n\n"
            "#print axioms captured_exact\n#print axioms set_bytes_exact\n#print axioms changed_set_not_admitted\n")


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("checkout", type=lambda value: Path(value).resolve(strict=True))
    cli.add_argument("lean_output", type=lambda value: Path(value).resolve())
    args = cli.parse_args()
    names = [f"{SOURCE_CASE}/evidence.json", f"{SOURCE_CASE}/sum.body.json",
             f"{TRACE}/evidence.json", f"{TRACE}/artifact-comparison.json", f"{TRACE}/generated/entries.json",
             f"{TRACE}/generated/trace.jsonl.gz", *(f"{TRACE}/generated/ordered_sum-{seed}.elf.gz" for seed in (37, 91)),
             f"{ARITH}/composition.json", f"{ARITH}/Composition.lean", f"{ARITH}/Guards.lean", f"{SOURCE_CASE}/Prefix.lean"]
    if set(names) != PINNED.keys():
        raise ValueError("incomplete T41 input roster")
    frozen = {name: read_pinned(args.checkout, name) for name in names}
    prior = json.loads(frozen[f"{TRACE}/evidence.json"])
    source_archive = json.loads(frozen[f"{SOURCE_CASE}/evidence.json"])
    source = bind_source(json.loads(frozen[f"{SOURCE_CASE}/sum.body.json"]), source_archive, prior)
    records = read_trace(frozen[f"{TRACE}/generated/trace.jsonl.gz"], prior)
    all_inputs = {tuple(row["input"]) for row in records}
    regular = {point for length in range(4) for point in product(source_archive["alphabet"], repeat=length)}
    assert regular <= all_inputs
    assert all({tuple(row["input"]) for row in records if row["field"] == field} == all_inputs for field in FIELDS)
    assert len(all_inputs) == prior["counts"]["Sum"] + prior["counts"]["Overflow"]
    archived = json.loads(frozen[f"{TRACE}/generated/entries.json"])
    expected_artifacts = json.loads(frozen[f"{TRACE}/artifact-comparison.json"])["artifact_sha256"]
    results = {}
    for seed, expected in zip((37, 91), expected_artifacts, strict=True):
        elf = decompress(frozen[f"{TRACE}/generated/ordered_sum-{seed}.elf.gz"])
        assert digest(elf) == expected
        entries = raw_entry(elf, archived)
        observations = compare_calls(entries, records)
        results[seed] = {"whole_elf_sha256": expected, "observations": observations,
                         "entries": {key: data["elf"] | {"code_sha256": data["sha256"],
                                                        "modeled_bytes": max(data["steps"])+1}
                                     for key, data in entries.items()},
                         "controls": detached(entries)}
        generated = lean_fixture(entries)
        if seed == 37:
            args.lean_output.write_text(generated)
        else:
            assert args.lean_output.read_text() == generated
    assert results[37]["observations"] == results[91]["observations"]
    counts = prior["counts"]
    assert sum(results[37]["observations"]["cases"].values()) == counts["calls"]
    assert sum(results[37]["observations"]["instructions"].values()) == counts["steps"]
    assert sum(results[37]["observations"]["skipped_suffix"].values()) == counts["unvisited_elements_after_failure"]
    assert sum(results[37]["observations"]["load_counts"].values()) == counts["loads"]
    files = {name: digest((HERE / name).read_bytes()) for name in ("check.py", "x64.py", "elf.py", "protocol.json")}
    print(json.dumps({"baseline": PLAN["baseline"], "source": source, "prior_inputs": {key: digest(data) for key, data in frozen.items()},
                      "files": files, "inputs": {"full": len(all_inputs), "exhaustive_short": len(regular),
                                                  "directed": len(all_inputs - regular)}, "comparison": results, "lean_fixture_sha256": digest(generated.encode())}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
