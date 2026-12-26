"""Independently cross-check the exact linked calibration gates and raw board words."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess

HERE = Path(__file__).resolve().parent
DMA = HERE.parent / "MCU-DMA-REPLAY-01"
CALIBRATION = {
    "f1": {"branch": 0x080003dc, "failure": 0x0800043e, "dma_clock_enable_store": 0x080003f0},
    "f4": {"branch": 0x08000464, "failure": 0x080004cc, "dma_clock_enable_store": 0x08000478},
}


def check_gate(disassembler, firmware, expected):
    """Read the calibration failure branch and return path from the linked artifact."""
    text = subprocess.check_output([disassembler, "-d", "--disassemble-symbols=begin", firmware], text=True)
    code = {}
    for line in text.splitlines():
        match = re.match(r"^\s*([0-9a-f]+):\s+((?:[0-9a-f]{4}\s)+)\s+(.*)$", line)
        if match:
            code[int(match[1], 16)] = {"halfwords": match[2].split(),
                                       "instruction": match[3].split("@", 1)[0].strip()}
    branch, failure, store = (expected[field] for field in ("branch", "failure", "dma_clock_enable_store"))
    condition = code[branch]["instruction"]
    assert re.match(rf"blo\s+0x{failure:x}\b", condition)
    assert re.match(r"movs\s+r2, #0x2$", code[failure]["instruction"])
    assert re.match(r"mov\s+r0, r2$", code[failure + 2]["instruction"])
    assert re.match(r"bx\s+lr$", code[failure + 4]["instruction"])
    assert re.match(r"str\s+r2, \[r3\]$", code[store]["instruction"])
    assert branch < store < failure
    return {field: {"address": address, **code[address]} for field, address in expected.items()}


def independent_words(row, case):
    """Check the raw little-endian board arrays without using the replay's decode logic."""
    words = row["raw_words"]
    assert len(words) == 76
    done, checks, core_hz, calibration = words[:4]
    expected_ticks = case["calibration"]["pulse_ticks"]
    expected_hz = expected_ticks * 100
    original = bytes((73 * i + 41) % 256 for i in range(32))
    raw_buffer = b"".join(word.to_bytes(4, "little") for word in words[-18:])
    assert len(raw_buffer) == 72
    thresholds = {"core_hz": core_hz, "calibration_ticks": calibration,
                  "required_ticks": expected_ticks, "done": done, "cases_reported": checks}
    if done == 1 and core_hz == expected_hz and calibration < expected_ticks:
        assert checks == 1 and words[4] == 2 and not any(words[5:58])
        assert raw_buffer == original + bytes([0xd3]) * 4 + bytes([0xcc]) * 32 + bytes([0x5a]) * 4
        assert row["disposition"] == "prestart-refusal"
        return thresholds | {"captured_bytes": 0, "readout_kind": "calibration-refusal-before-DMA"}
    return thresholds | {"readout_kind": row["disposition"]}


def main():
    """Join pinned board hypotheses, exact ELF instructions and direct readout bytes."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("artifacts", type=Path)
    parser.add_argument("llvm_objdump", type=Path)
    parser.add_argument("--evidence", type=Path, default=HERE / "evidence.json")
    parser.add_argument("--static-only", action="store_true")
    args = parser.parse_args()
    expected = json.loads((DMA / "target-evidence.json").read_text())["arm"]
    cases = json.loads((DMA / "cases.json").read_text())["profiles"]
    observations = None if args.static_only else json.loads(args.evidence.read_text())["profiles"]
    results = {}
    for profile, gate in CALIBRATION.items():
        firmware = args.artifacts / profile / "dma.elf"
        assert sha256(firmware.read_bytes()).hexdigest() == expected[profile]["elf_sha256"]
        results[profile] = {"elf_sha256": expected[profile]["elf_sha256"],
                            "linked_guard": check_gate(args.llvm_objdump, firmware, gate)}
        if observations is not None:
            assert observations[profile]["elf_sha256"] == expected[profile]["elf_sha256"]
            results[profile]["raw_readouts"] = [independent_words(row, cases[profile])
                                                  for row in observations[profile]["checkpoints"]]
    print(json.dumps({"llvm_objdump_sha256": sha256(args.llvm_objdump.read_bytes()).hexdigest(),
                      "profiles": results}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
