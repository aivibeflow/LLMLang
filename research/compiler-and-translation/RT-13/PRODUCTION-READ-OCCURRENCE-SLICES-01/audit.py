"""Recompute the extracted call ledgers and bind them to retained IR and ELF identities."""
import argparse
import gzip
from hashlib import sha256
from itertools import product
import json
from pathlib import Path

from interpreters import llvm_blocks, llvm_run, x86_run, x86_slots

HERE = Path(__file__).resolve().parent
TYPES = ("preserving", "node_only", "value_key")


def schedule(case, label):
    before, after, mode = case
    initial = [["reset", before], ["read", 0]]
    writes = {0: [], 1: [["write", after]], 2: [["write", after], ["write", before]]}[mode]
    second = [["read", 0]] if label == "preserving" or (label == "value_key" and mode == 1 and before != after) else []
    return initial + writes + second + [["finish", 0]]


def without_sites(calls):
    return [[call["operation"], call["arg"]] for call in calls]


def audit(evidence, llvm):
    receipt = json.loads(evidence.read_text())
    ir = gzip.decompress(llvm.read_bytes())
    assert receipt["llvm"] == {"bytes": len(ir), "sha256": sha256(ir).hexdigest()}
    original, instrumented = (receipt["modes"][name] for name in ("link_only", "with_ir"))
    assert not original["compiler"]["add_ir"] and instrumented["compiler"]["add_ir"]
    assert original["compiler"]["args"] == instrumented["compiler"]["args"]
    assert original["slices"] == instrumented["slices"]
    assert original["provider_symbols"] == instrumented["provider_symbols"]
    assert original["relevant_relocations"] == instrumented["relevant_relocations"]
    assert original["native"] == instrumented["native"]
    slots, prefix = x86_slots(instrumented)
    cases = list(product(range(3), repeat=3))
    extracted, outcomes = {}, {}
    for name in TYPES:
        slice_ = instrumented["slices"][name]
        assert slice_["symbol"] == instrumented["binding"][name]["c_export"]
        blocks = llvm_blocks(ir.decode(), slice_["symbol"])
        assert [tuple(row["input"]) for row in instrumented["native"][name]] == cases
        rows = []
        for case, native in zip(cases, instrumented["native"][name]):
            llvm_word, llvm_calls, llvm_events = llvm_run(blocks, case, prefix)
            x86_word, x86_calls, x86_events = x86_run(slice_, case, slots)
            assert without_sites(llvm_calls) == without_sites(x86_calls) == schedule(case, name)
            assert llvm_word == x86_word == native["packed"]
            assert llvm_events == x86_events == native["observation"]["effects"]
            rows.append({"input": case, "packed": native["packed"], "llvm_calls": llvm_calls, "x86_calls": x86_calls})
        extracted[name] = rows
        reference = instrumented["native"]["preserving"]
        scalar = effects = 0
        for left, right in zip(reference, instrumented["native"][name]):
            a, b = left["observation"], right["observation"]
            scalar += (a["returned"], a["cell"]) != (b["returned"], b["cell"])
            effects += a["effects"] != b["effects"]
        outcomes[name] = {"scalar_mismatches": scalar, "ordered_observation_mismatches": effects}
    assert outcomes == {
        "preserving": {"scalar_mismatches": 0, "ordered_observation_mismatches": 0},
        "node_only": {"scalar_mismatches": 6, "ordered_observation_mismatches": 27},
        "value_key": {"scalar_mismatches": 0, "ordered_observation_mismatches": 21},
    }
    return {"linked_cases_per_export": len(cases), "tool_pins": receipt["tools"],
            "generated_rust": receipt["generated_rust"], "graph": receipt["graph"],
            "providers": receipt["providers"], "source_export_addresses": {
                name: instrumented["slices"][name]["address"] for name in TYPES},
            "outcomes": outcomes, "cases": extracted}


def to_lean(data, template):
    rows = []
    for label in TYPES:
        for row in data["cases"][label]:
            before, after, mode = row["input"]
            spec = f"⟨.{label.replace('_', '')}, {before}, {after}, {mode}⟩"
            llvm = ", ".join(f"(.{op}, {arg})" for op, arg in without_sites(row["llvm_calls"]))
            artifact = ", ".join(f"(.{op}, {arg})" for op, arg in without_sites(row["x86_calls"]))
            rows.append(f"  ({spec}, [{llvm}], [{artifact}])")
    assert template.count("-- EXTRACTED DATA --") == 1
    return template.replace("-- EXTRACTED DATA --", ",\n".join(rows))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("evidence", type=Path)
    parser.add_argument("llvm", type=Path)
    parser.add_argument("--second", type=Path, nargs=2)
    parser.add_argument("--lean-output", type=Path)
    parser.add_argument("--ledger", type=Path)
    args = parser.parse_args()
    audited = audit(args.evidence, args.llvm)
    if args.second:
        assert audit(*args.second) == audited
    if args.ledger:
        args.ledger.write_text(json.dumps(audited, sort_keys=True, indent=2) + "\n")
    if args.lean_output:
        args.lean_output.write_text(to_lean(audited, (HERE / "Schedule.lean.in").read_text()))
    print(json.dumps(audited["outcomes"], sort_keys=True))


if __name__ == "__main__":
    main()
