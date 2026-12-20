"""Build and independently inspect the two pinned STM32 DMA board ELFs."""

import argparse
from hashlib import file_digest
import json
import os
from pathlib import Path
import re
import struct
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
BOARD_MANIFEST = HERE.parent / "MCU-TARGET-MANIFESTS-01" / "manifests.json"
PROFILES = {
    "f1": (["-mcpu=cortex-m3", "-mfloat-abi=soft"], "STM32F103xB", 0x5000200, "v7"),
    "f4": (["-mcpu=cortex-m4", "-mfloat-abi=hard", "-mfpu=fpv4-sp-d16"], "STM32F407xx", 0x5000400, "v7E-M"),
}
DATA_SYMBOLS = {"buffers": 72, "dma_board_result": 216, "dma_board_count": 4,
                "dma_board_done": 4, "dma_core_clock_hz": 4, "dma_calibration_ticks": 4}


def sha(path):
    """Hash artifacts without preserving workspace paths."""
    with path.open("rb") as source:
        return file_digest(source, "sha256").hexdigest()


def execute(argv, cwd=None):
    """Run bounded deterministic tools with a fixed diagnostic locale."""
    return subprocess.check_output(argv, cwd=cwd, env=os.environ | {"LC_ALL": "C"}, timeout=30, text=True)


def check_data_placement(symbols, low, high):
    """Require each full object to fit within the main DMA-accessible SRAM aperture."""
    for name, size in DATA_SYMBOLS.items():
        address, extent = symbols[name]
        if extent != size or address % 4 or not low <= address <= high - size:
            raise ValueError(f"{name} outside aligned DMA-capable main SRAM")


def inspectelf(elf, linkmap, args, profile, board, expect_ccm=False):
    """Cross-check exact ELF header and vector bytes, readelf symbols and map placement."""
    _, _, flags, arch = PROFILES[profile]
    symbols = {}
    for line in execute([args.readelf, "-sW", elf]).splitlines():
        match = re.fullmatch(r"\s*\d+: (\w+)\s+(\d+)\s+\S+\s+\S+\s+\S+\s+(\S+)\s+(\S+)", line)
        if match is None:
            continue
        address, extent, index, name = match.groups()
        assert index != "UND", name
        symbols[name] = int(address, 16), int(extent)
    vma, vector_offset = re.search(r"\.isr_vector\s+PROGBITS\s+(\w+)\s+(\w+)",
                                   execute([args.readelf, "-SW", elf])).groups()
    raw = elf.read_bytes()
    ident, kind, machine, _, entry, _, _, eflags = struct.unpack_from("<16sHHIIIII", raw)
    assert ident[:7] == b"\x7fELF\x01\x01\x01" and (kind, machine, eflags) == (2, 40, flags)
    stack, reset = struct.unpack_from("<II", raw, int(vector_offset, 16))
    assert int(vma, 16) == 0x08000000 and (stack, reset) == (int(board["memory"]["sram"][0], 16)
                                                           + board["memory"]["sram"][1], entry)
    assert entry == symbols["Reset_Handler"][0] and entry & 1
    attrs = execute([args.readelf, "-A", elf])
    assert f"Tag_CPU_arch: {arch}\n" in attrs
    assert ("Tag_ABI_VFP_args: VFP registers" in attrs) == (profile == "f4")
    assert "There is no dynamic section" in execute([args.readelf, "-dW", elf])
    for name in ["main", "SystemInit", "dma_run", "__aeabi_memclr4", "__aeabi_memcpy4"]:
        assert symbols[name][0] & 1 and symbols[name][1] > 0
    mapped = {}
    text_map = linkmap.read_text()
    for name in [".isr_vector", "Reset_Handler", *DATA_SYMBOLS]:
        (row,) = (line for line in text_map.splitlines() if line.strip().split()[-1:] == [name])
        address, _, bytes_hex, *_ = row.split()
        mapped[name] = [int(address, 16), int(bytes_hex, 16)]
        if name != ".isr_vector":
            assert mapped[name] == list(symbols[name])
    assert mapped[".isr_vector"][0] == 0x08000000
    low = int(board["memory"]["sram"][0], 16)
    try:
        check_data_placement(symbols, low, low + board["memory"]["sram"][1])
    except ValueError as error:
        if not expect_ccm or symbols["buffers"] != (0x10000000, 72):
            raise
        return {"address": symbols["buffers"][0], "size": 72, "diagnostic": str(error)}
    assert not expect_ccm, "control accepted an object in CCM"
    return {"elf_sha256": sha(elf), "map_sha256": sha(linkmap), "abi_flags": flags,
            "initial_stack": stack, "thumb_entry": entry, "cpu_arch": arch, "elf_map_agreement": mapped}


def build_arm(args, name, board, source_pins, vendor):
    """Compile with pinned device sources and check a negative linked placement."""
    stage = args.out / name
    stage.mkdir()
    sdk = args.sources / f"stm32-{name}"
    device = sdk / "device"
    common = sdk / "common/Drivers/CMSIS/Include"
    revision = execute(["git", "-C", device, "rev-parse", "HEAD"]).strip()
    assert revision == board["gitlinks"]["cmsis_device"]
    assert not execute(["git", "-C", device, "status", "--porcelain"]).strip()
    startup, layout = (args.sources / f"{name}-{item}" for item in ("startup.s", "layout.ld"))
    archived_vendor = {}
    for path in (startup, layout):
        expected = source_pins[path.name]["sha256"]
        assert sha(path) == expected
        archived_vendor[path.name] = expected
    for path, pin in vendor.items():
        if not path.startswith(f"{name}/"):
            continue
        header = Path(path).name
        root = common if header.startswith(("core_", "cmsis_", "mpu_")) else device / "Include"
        assert sha(root / header) == pin["sha256"]
    system = device / f"Source/Templates/system_stm32{name}xx.c"
    archived_vendor[system.name] = sha(system)
    archival_layout = layout.read_text()
    text = archival_layout
    if name == "f4":
        (line,) = (line for line in text.splitlines() if line.startswith("_estack ="))
        assert text.count(line) == text.count("SECTIONS") == 1
        text = text.replace(line, "").replace("SECTIONS", line + "\n\nSECTIONS").replace(" (READONLY)", "")
    (stage / "layout.ld").write_text(text)
    cpu, tag, _, _ = PROFILES[name]
    common_flags = ["--target=arm-none-eabi", *cpu, "-mthumb"]
    c_flags = ["-D" + tag, "-std=c11", "-Os", "-g", "-fdebug-compilation-dir=.",
               f"-ffile-prefix-map={ROOT}=llmlang-source", f"-ffile-prefix-map={args.sources}=vendor-mcu",
               "-ffreestanding", "-fno-builtin", "-ffunction-sections", "-fdata-sections",
               "-Wall", "-Wextra", "-Werror", "-I", common, "-I", device / "Include"]
    objects = []
    for source in (startup, system, HERE / "arm_eabi.c", HERE / "dma_case.c", HERE / "stm32.c"):
        obj = source.stem + ".o"
        options = [] if source == startup else c_flags
        execute([args.clang, *common_flags, *options, "-c", source, "-o", obj], cwd=stage)
        objects.append(obj)
    def link(layout_name, base):
        """Emit one ELF and map using stable local inputs."""
        execute([args.lld, "-T", layout_name, "--gc-sections", "--no-undefined", "--build-id=none",
                 f"--Map={base}.map", *sorted(objects), "-o", f"{base}.elf"], cwd=stage)
        return stage / f"{base}.elf", stage / f"{base}.map"

    result = inspectelf(*link("layout.ld", "dma"), args, name, board)
    if name == "f4":
        assert text.count("*(.ccmram*)") == 1
        (stage / "control.ld").write_text(text.replace("*(.ccmram*)", "*(.ccmram*)\n    *(.bss.buffers)"))
        result["ccm_placement_negative"] = inspectelf(*link("control.ld", "control"), args, name, board, True)
    return result | {"device_commit": revision, "vendor_inputs_sha256": archived_vendor,
                     "effective_layout_sha256": sha(stage / "layout.ld")}


def xtensa_probe(args, sdk):
    """Compile only the SDK-independent common coordinator for the exact Xtensa target."""
    version = execute([args.xtensa, "--version"]).splitlines()[0]
    assert "esp-14.2.0_20251107" in version
    macros = execute([args.xtensa, "-mlongcalls", "-mabi=windowed", "-dM", "-E", "-x", "c", "/dev/null"])
    assert "#define __XTENSA_WINDOWED_ABI__ 1" in macros
    obj = args.out / "esp-coordinator.o"
    execute([args.xtensa, "-mlongcalls", "-mabi=windowed", "-std=c11", "-Os",
             "-ffreestanding", "-fno-builtin", "-c", HERE / "dma_case.c", "-o", obj])
    ident, kind, machine = struct.unpack_from("<16sHH", obj.read_bytes())
    assert ident[:7] == b"\x7fELF\x01\x01\x01" and (kind, machine) == (1, 94)
    return {"compiler": version, "compiler_sha256": sha(args.xtensa), "elf_type": "relocatable",
            "coordinator_object_sha256": sha(obj), "abi": "Xtensa windowed",
            "required_sdk_revision": sdk["sdk_revision"], "application_compiled": False}


def main():
    """Emit a stable receipt and leave the actual target ELFs and maps in the output directory."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("sources", "clang", "lld", "xtensa", "readelf"):
        parser.add_argument(name, type=lambda raw: Path(raw).absolute())
    parser.add_argument("out", type=lambda raw: Path(raw).resolve())
    args = parser.parse_args()
    args.out.mkdir()
    protocol = HERE / "target-build-protocol.json"
    revision = json.loads(protocol.read_bytes())["baseline"]
    archived = execute(["git", "show", f"{revision}:{BOARD_MANIFEST.relative_to(ROOT)}"], cwd=ROOT)
    assert archived.encode() == BOARD_MANIFEST.read_bytes()
    board = json.loads(archived)
    vendor = json.loads((HERE / "vendor-pins.json").read_bytes())
    result = {name: build_arm(args, name, board["profiles"][name], board["sources"], vendor) for name in PROFILES}
    files = ["stm32.c", "dma_case.c", "dma_case.h", "arm_eabi.c", "build-targets.py", "vendor-pins.json"]
    print(json.dumps({"protocol_sha256": sha(protocol), "source_baseline": revision,
                      "inputs_sha256": {name: sha(HERE / name) for name in files},
                      "tools": {name: [execute([getattr(args, name), "--version"]).splitlines()[0],
                                       sha(getattr(args, name))] for name in ("clang", "lld", "readelf")},
                      "arm": result, "esp": xtensa_probe(args, board["profiles"]["esp"]),
                      "board_runs": "unmeasured"}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
