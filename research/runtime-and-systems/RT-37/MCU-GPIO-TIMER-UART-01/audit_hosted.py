"""Check fresh Cortex-M records and scope the retained ESP32 observation."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import platform
import re

HERE = Path(__file__).resolve().parent
BASELINE = "a11b2835622dd619b0d11ae0bb140dd793632d5d"


def read(path):
    return json.loads(path.read_bytes())


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def check_generic(table, timer):
    """Apply an independent finite transition table to the generic pilot traces."""
    values = []
    state = 250
    for sample, valid in table:
        if valid != 1 or not 0 <= sample <= 99:
            state = 0
        else:
            adjustment = (-9, 0, 13)[(sample >= 20) + (sample >= 80)]
            state = sorted((0, 255, state + adjustment))[1]
        values.append(state)
    checked = {}
    for name, row in timer["images"].items():
        matches = re.fullmatch(r"B((?: [0-9a-f]{2}/[0-9a-f]{2})+)#([0-9a-f]{2})!", row["trace"])
        pairs = [tuple(int(hexadecimal, 16) for hexadecimal in pair.split("/"))
                 for pair in matches[1].split()]
        for (duty, pins), expected in zip(pairs, values, strict=True):
            assert duty == expected
            assert (pins & 1) == 1 and bool(pins & 2) == (expected > 0)
            assert pins & ~3 == 0
        count = int(matches[2], 16)
        assert count == (len(values) if name.endswith("-interrupt") else 0)
        checked[name] = count
    controls = timer["controls"]
    assert controls["wrong_systick_vector"] == "BVX"
    assert controls["write_unmasked_gpio"] == "BG02X"
    assert controls["acknowledge_forced_pending"] == timer["images"]["llvm-interrupt"]["trace"]
    same_output, extra = controls["leave_forced_pending"].rsplit("#", 1)
    assert same_output == controls["acknowledge_forced_pending"].rsplit("#", 1)[0]
    assert int(extra.removesuffix("!"), 16) == len(values) + 1
    return {"duties": values, "irq_counts": checked, "io_steps": len(values) * len(checked),
            "negative_controls": controls}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("timer", "stm32", "renode", "source-pins", "qemu", "renode-bin"):
        parser.add_argument(f"--{name}", required=True, type=Path)
    args = parser.parse_args()
    archived = {
        "timer": HERE.parent / "cortex-m3-timer" / "results.json",
        "stm32": HERE / "stm32-evidence.json", "renode": HERE / "arm-emulator-evidence.json",
    }
    for name, reference in archived.items():
        assert getattr(args, name).read_bytes() == reference.read_bytes(), name
    fresh_arm = read(args.renode)
    archive_esp = read(HERE / "esp-evidence.json")
    pattern = "011001"  # GPIO state for successive ticks 1–6 in the common pilot.
    lines = [f"P:{i}:{level}" for i, level in enumerate(pattern, 1)]
    assert all(profile["trace"] == lines and profile["gpio_level"] == 1
               for profile in fresh_arm["profiles"].values())
    for row in read(args.stm32).values():
        assert row["missing_archive_member_refused"] and row["foreign_object_refused"]
    assert archive_esp["esp32_uart"] == lines and archive_esp["gpio34_output_trace"] == []
    assert archive_esp["gpio34_output"] == "ESP_ERR_INVALID_ARG"
    table = read(HERE.parent / "cortex-m3-closure" / "inputs.json")
    print(json.dumps({
        "schema": "llmlang-rt37-hosted-mcu-replay/1", "baseline": BASELINE,
        "host": {"python": platform.python_version(), "machine": platform.machine(), "kernel": platform.release()},
        "source_sha256": {name: digest(HERE / name) for name in ("fetch_arm.py", "audit_hosted.py")},
        "fresh_replays": {name: digest(path) for name, path in archived.items()},
        "vendor_sources": read(args.source_pins),
        "emulators": {"qemu_sha256": digest(args.qemu), "renode_sha256": digest(args.renode_bin),
                      "qemu": read(args.timer)["tools"]["qemu"], "renode": fresh_arm["emulator"]},
        "generic_cortex_m3": check_generic(table, read(args.timer)),
        "stm32": {"link_controls": 4, "gpio_and_uart_steps": len(lines) * len(fresh_arm["profiles"])},
        "esp32_archive_only": {"digest": digest(HERE / "esp-evidence.json"), "trace": lines,
                               "invalid_gpio_status": archive_esp["gpio34_output"]},
    }, indent=2))


if __name__ == "__main__":
    main()
