"""Replay the shared DMA coordinator and check pinned board interface inputs."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import platform
import subprocess
from tempfile import TemporaryDirectory
from urllib.request import urlopen

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PROFILES = HERE.parent / "MCU-TARGET-MANIFESTS-01" / "manifests.json"
MODES = ("complete", "short", "guard-change", "timeout", "device-error", "source-change", "start-error")


def digest(data):
    """Identify exact research inputs and source fixtures."""
    return sha256(data).hexdigest()


def checked_sources(directory, pins):
    """Fetch the pinned tiny interface closure one file at a time and verify its bytes."""
    locations = {}
    for name, pin in pins.items():
        path = directory / name
        if not path.exists():
            path.parent.mkdir(parents=True, exist_ok=True)
            with urlopen(pin["url"], timeout=15) as response:
                raw = response.read(1_500_001)
            if len(raw) > 1_500_000 or digest(raw) != pin["sha256"]:
                raise ValueError(f"vendor source mismatch: {name}")
            path.write_bytes(raw)
        raw = path.read_bytes()
        if digest(raw) != pin["sha256"] or not all(marker.encode() in raw for marker in pin["markers"]):
            raise ValueError(f"vendor source mismatch: {name}")
        locations[name] = digest(raw)
    return locations


def oracle(mode, control, units, fixture):
    """Derive the expected host status and byte image from literal independent inputs."""
    source = bytes.fromhex(fixture["payload_hex"])
    destination = source
    before = bytes.fromhex(fixture["guard_before_hex"])
    after = bytes.fromhex(fixture["guard_after_hex"])
    reaps = int(mode != "start-error")
    if mode == "short":
        destination = destination[:-1] + bytes.fromhex(fixture["destination_fill_hex"])
    if mode == "guard-change":
        after = b"\x00" + after[1:]
    if mode == "source-change":
        source = source[:3] + bytes((source[3] ^ 0x80,)) + source[4:]
    status = {"complete": 0, "short": 3, "guard-change": 3, "timeout": 1,
              "device-error": 2, "source-change": 3, "start-error": 2}[mode]
    handback = status in (0, 3)
    return {"status": status, "reuse_refused": int(control and reaps), "handback": int(handback),
            "post_reuse_allowed": int(handback), "captured": len(source) if handback else 0,
            "starts": 1, "reaps": reaps, "pending": 0 if handback else units,
            "hex": (source + before + destination + after).hex() if handback else "-"}


def replay(executable, fixture):
    """Compare every hosted adapter trace with the independent oracle."""
    rows = []
    for name, profile in fixture["profiles"].items():
        units = profile["transfer_count"]
        assert units * {"word": 32, "bit": 1}[profile["unit"]] == 8 * fixture["length_bytes"]
        for index, mode in enumerate(MODES):
            for control in (0, 1):
                expected = oracle(mode, control, units, fixture)
                output = subprocess.check_output(
                    [str(executable), profile["unit"], str(units), str(index), str(control)], text=True, timeout=2
                ).split()
                actual = dict(zip(expected.keys(), [*map(int, output[:-1]), output[-1]], strict=True))
                assert actual == expected, (name, mode, control, actual, expected)
                rows.append({"profile": name, "scenario": mode, "premature_reuse_requested": bool(control), **actual})
    return rows


def main():
    """Bind the fixtures, check STM32 source syntax and produce a deterministic receipt."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source_cache", type=lambda path: Path(path).resolve())
    parser.add_argument("--cc", default="gcc")
    args = parser.parse_args()
    protocol_raw = (HERE / "protocol.json").read_bytes()
    protocol = json.loads(protocol_raw)
    archived = subprocess.check_output(
        ["git", "show", f"{protocol['baseline']}:{PROFILES.relative_to(ROOT)}"], cwd=ROOT
    )
    assert archived == PROFILES.read_bytes()
    fixture = json.loads((HERE / "cases.json").read_bytes())
    profiles = json.loads(archived)["profiles"]
    assert set(fixture["profiles"]) == set(profiles)
    for group, values in fixture["profiles"].items():
        assert values["board"] == profiles[group]["board"]
        if group != "esp":
            address, length = profiles[group]["memory"]["sram"]
            assert list(map(lambda raw: int(raw, 16), values["range"])) == [int(address, 16), int(address, 16) + length]

    pins = json.loads((HERE / "vendor-pins.json").read_bytes())
    sources = checked_sources(args.source_cache, pins)
    stm_flags = ["-std=c11", "-fsyntax-only", "-ffreestanding", "-Werror", "-Wno-int-to-pointer-cast"]
    for family, part in (("f1", "STM32F103xB"), ("f4", "STM32F407xx")):
        subprocess.run([args.cc, *stm_flags, f"-D{part}", "-I", str(args.source_cache / family),
                        str(HERE / "stm32.c")], check=True, timeout=15)
    subprocess.run(["sh", "-n", str(HERE / "build-stm32.sh")], check=True, timeout=5)
    with TemporaryDirectory(prefix="host-", dir=args.source_cache) as scratch:
        binary = Path(scratch) / "host-check"
        subprocess.run([args.cc, "-std=c11", "-O2", "-Wall", "-Wextra", "-Werror", "-pedantic",
                        str(HERE / "dma_case.c"), str(HERE / "host.c"), "-o", str(binary)],
                       check=True, timeout=15)
        rows = replay(binary, fixture)
    files = ("check.py", "cases.json", "vendor-pins.json", "build-stm32.sh", "dma_case.h", "dma_case.c",
             "host.c", "stm32.c", "esp/CMakeLists.txt", "esp/main/CMakeLists.txt", "esp/main/esp32.c",
             "esp/sdkconfig.defaults")
    print(json.dumps({
        "id": protocol["id"], "baseline": protocol["baseline"], "protocol_sha256": digest(protocol_raw),
        "board_manifest_sha256": digest(archived), "inputs_sha256": {
            name: digest((HERE / name).read_bytes()) for name in files
        }, "vendor_sources_sha256": sources, "python": platform.python_version(),
        "host_compiler": subprocess.check_output([args.cc, "--version"], text=True).splitlines()[0],
        "source_syntax": ["f1", "f4"], "host_target": platform.machine(),
        "hardware_status": "unmeasured", "host_observations": rows,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
