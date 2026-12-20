"""Boot the unchanged archived STM32 ELFs and decode their calibration/readback records."""

import argparse
from decimal import Decimal
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import re
import struct
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
RT = HERE.parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
RECEIPT = RT / "MCU-DMA-REPLAY-01/target-evidence.json"
FIELDS = ("dma_board_done", "dma_board_count", "dma_core_clock_hz", "dma_calibration_ticks",
          "dma_board_result", "buffers")


def sha(path):
    """Identify exact on-disk input bytes."""
    return sha256(path.read_bytes()).hexdigest()


def decode(words, lengths):
    """Decode the archived fixed-width C layout from monitor reads."""
    at = 0
    fields = {}
    for label, count in zip(FIELDS, lengths, strict=True):
        selected = words[at:at + count]
        fields[label] = selected[0] if count == 1 else struct.pack(f"<{count}I", *selected)
        at += count
    assert at == len(words)
    results = []
    width = len(fields["dma_board_result"]) // 2
    assert width == 108
    for index in range(2):
        record = fields["dma_board_result"][index * width:(index + 1) * width]
        status, early, handback, reuse, captured, start, end, pending, device_status = struct.unpack_from("<9I", record)
        results.append({"status": status, "early_reuse_refused": early, "handback": handback,
                        "post_reuse_allowed": reuse, "captured": captured,
                        "start_tick": start, "end_tick": end, "pending": pending, "device_status": device_status,
                        "readback_hex": record[36:].hex()})
    fields["dma_board_result"] = results
    fields["buffers"] = fields["buffers"].hex()
    return fields


def disposition(fields, case, profile):
    """Distinguish the calibration gate from completed transfer and other evidence."""
    done = fields["dma_board_done"]
    count = fields["dma_board_count"]
    clock = fields["dma_core_clock_hz"]
    ticks = fields["dma_calibration_ticks"]
    if done != 1:
        return "incomplete"
    if clock != PROTOCOL["profiles"][profile]["board_clock_hz"]:
        return "unexpected-clock"
    required = clock // 100
    first, second = fields["dma_board_result"]
    assert 1 <= count <= 2
    source = bytes.fromhex(case["payload_hex"])
    before = bytes.fromhex(case["guard_before_hex"])
    after = bytes.fromhex(case["guard_after_hex"])
    untouched = bytes.fromhex(case["destination_fill_hex"]) * case["length_bytes"]
    expected_start = source + before + untouched + after
    expected_complete = source + before + source + after
    if ticks < required:
        assert count == 1 and first["status"] == 2
        assert all(value == 0 for key, value in first.items() if key not in ("status", "readback_hex"))
        assert all(value == 0 for key, value in second.items() if key != "readback_hex")
        assert bytes.fromhex(first["readback_hex"]) == bytes.fromhex(second["readback_hex"]) == bytes(72)
        assert bytes.fromhex(fields["buffers"]) == expected_start
        return "prestart-refusal"
    if count == 2 and not (first["status"] or second["status"]):
        for slot, result in enumerate((first, second)):
            assert result["handback"] == 1 and result["post_reuse_allowed"] == 1 and result["captured"] == 32
            assert result["early_reuse_refused"] == slot and result["pending"] == 0
            assert bytes.fromhex(result["readback_hex"]) == expected_complete
        return "target-completion"
    return "other-postcalibration"


def run_profile(renode, original, work, profile, row, case):
    """Run unmodified firmware with ordinary emulated devices, then read result memory."""
    path = renode.parent / "platforms/cpus" / PROTOCOL["profiles"][profile]["model"]
    original_lines = path.read_text().splitlines()
    assert sha(path) == PROTOCOL["model_sha256"][profile]
    assert sum(line.lstrip().startswith("ApplySVD ") for line in original_lines) == 1
    local_platform = work / path.name
    local_platform.write_text("\n".join(line for line in original_lines if not line.lstrip().startswith("ApplySVD ")) + "\n")

    assert sha(original) == row["elf_sha256"] == PROTOCOL["exact_elf_sha256"][profile]
    lengths = [row["elf_map_agreement"][field][1] // 4 for field in FIELDS]
    assert lengths == [1, 1, 1, 1, 54, 18]
    addresses = []
    for field, extent in zip(FIELDS, lengths, strict=True):
        start, total = row["elf_map_agreement"][field]
        assert total == 4 * extent and start % 4 == 0
        addresses.extend(start + offset for offset in range(0, total, 4))
    assert len(addresses) == len(set(addresses))
    reads = [f"sysbus ReadDoubleWord {address:#x}" for address in addresses]

    commands = ["mach create", f"machine LoadPlatformDescription @{local_platform}",
                f"sysbus LoadELF @{original}", "cpu PerformanceInMips 10",
                'emulation RunFor "0.01"', "logLevel 2 sysbus"]
    prior = Decimal("0.01")
    checkpoints = PROTOCOL["bounded_virtual_seconds"]
    for checkpoint in checkpoints:
        now = Decimal(str(checkpoint))
        commands.extend([f'emulation RunFor "{now - prior}"', *reads])
        prior = now
    script = work / f"{profile}.resc"
    script.write_text("\n".join([*commands, "quit", ""]))
    env = {**os.environ, "XDG_CONFIG_HOME": str(work), "XDG_CACHE_HOME": str(work), "LC_ALL": "C"}
    run = subprocess.run([renode, "--console", "--disable-xwt", "--plain", script], cwd=work,
                         env=env, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=55)
    assert run.returncode == 0, (run.returncode, run.stdout[-3500:], run.stderr[-3500:])
    samples = [int(word, 16) for word in re.findall(r"(?m)^0x([0-9a-fA-F]{8})\s*$", run.stdout)]
    stride = len(addresses)
    assert len(samples) == stride * len(checkpoints), (len(samples), run.stdout[-2500:], run.stderr)
    observed = []
    for i, checkpoint in enumerate(checkpoints):
        words = samples[i * stride:(i + 1) * stride]
        fields = decode(words, lengths)
        observed.append({"virtual_seconds": checkpoint, "raw_words": words, "fields": fields,
                         "disposition": disposition(fields, case, profile)})
    diagnostics = {}
    for line in (run.stdout + "\n" + run.stderr).splitlines():
        match = re.search(r"sysbus: (?:\[cpu[^\]]*\] )?((?:Read|Write)\w*? (?:from|to) non existing peripheral at 0x[0-9A-Fa-f]+)", line)
        if match:
            name = match[1].lower()
            diagnostics[name] = diagnostics.get(name, 0) + 1
    assert sha(original) == row["elf_sha256"]
    return {"elf_sha256": row["elf_sha256"], "model_sha256": sha(path),
            "symbol_words": dict(zip(FIELDS, lengths)), "read_addresses": addresses,
            "checkpoints": observed, "diagnostic_counts_before_0_01_seconds": diagnostics}


def main():
    """Check all archived input pins and preserve exact words from both ordinary boots."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("renode", "artifacts", "scratch"):
        parser.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    args = parser.parse_args()
    assert sha(args.renode) == PROTOCOL["renode_sha256"]
    for name, expected in PROTOCOL["inputs"].items():
        assert sha(RT / name) == expected, name
    targets = json.loads(RECEIPT.read_text())["arm"]
    cases = json.loads((RT / "MCU-DMA-REPLAY-01/cases.json").read_text())
    with TemporaryDirectory(prefix="rt37-same-elf-", dir=args.scratch) as scratch:
        work = Path(scratch)
        observations = {profile: run_profile(args.renode, args.artifacts / profile / "dma.elf", work,
                                             profile, row, cases)
                        for profile, row in targets.items()}
    version = subprocess.check_output([args.renode, "--version"], text=True, timeout=10).splitlines()[0]
    print(json.dumps({"id": PROTOCOL["id"], "baseline": PROTOCOL["baseline"], "profiles": observations,
                      "emulator": version, "emulator_sha256": sha(args.renode), "python": platform.python_version(),
                      "protocol_sha256": sha(HERE / "protocol.json"), "checker_sha256": sha(Path(__file__)),
                      "inputs_sha256": PROTOCOL["inputs"]}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
