"""Build and observe the stock upstream one-node and two-node PC99 startup paths."""

import argparse
from hashlib import sha1, sha256
import json
from pathlib import Path
import platform
import re
import runpy
from shlex import join
import shutil
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
RT = HERE.parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
BUILD = RT / "SEL4-X64-BUILD-SCOPE-01"
GRUB = RT / "SEL4-X64-BOOT-QUALIFICATION-01"
BOCHS = RT / "SEL4-X64-BOCHS-BOOT-01"
XSAVE = RT / "SEL4-X64-XSAVE-BOOT-01"
PROBE = 0x40000A
MARKER = 0x4C4C4D4C50433939


def sha(data):
    """Identify exact material consumed by the run."""
    return sha256(data).hexdigest()


def check_source(source, tree, build):
    """Verify the existing extracted sources against the pinned regular Git blobs."""
    raw = tree.read_bytes()
    assert sha(raw) == build["TREE"]
    manifest = json.loads(raw)
    assert manifest["sha"] == PROTOCOL["upstream"] and not manifest["truncated"]
    files = {row["path"]: row["sha"] for row in manifest["tree"] if row["mode"] in ("100644", "100755")}
    actual = {path.relative_to(source).as_posix() for path in source.rglob("*")
              if path.is_file() and not path.is_symlink()
              and not ("__pycache__" in path.parts and path.suffix == ".pyc")}
    assert set(files) == actual
    for name, expected in files.items():
        data = (source / name).read_bytes()
        assert sha1(f"blob {len(data)}\0".encode() + data).hexdigest() == expected, name
    return {"tree_sha256": sha(raw), "regular_files": len(files)}


def compile_image(profile, count, root, source, tools, env, checked):
    """Build the stock kernel with only the selected maximum-node difference."""
    folder = root / ("build-" + profile)
    flags = [f"-D{name}={value}" for name, value in PROTOCOL["build_flags"].items()]
    flags += [f"-DKernelMaxNumNodes={count}", f"-DCMAKE_C_FLAGS=-ffile-prefix-map={root}=/pc99-smp-fixture"]
    run = checked["command"]
    run([tools["cmake"], "-S", source, "-B", folder, "-G", "Ninja",
         "-C", source / "configs/X64_verified.cmake", *flags], cwd=root, env=env)
    run([tools["ninja"], "-C", folder, "-j2", "kernel.elf"], cwd=root, env=env)
    config_bytes = (folder / "gen_config/kernel/gen_config.json").read_bytes()
    config = json.loads(config_bytes)
    cache = (folder / "CMakeCache.txt").read_text()
    assert re.search(rf"(?m)^KernelMaxNumNodes:STRING={count}$", cache)
    assert config["NUM_DOMAINS"] == "1" and config["MAX_NUM_NODES"] == str(count)
    assert config["ENABLE_SMP_SUPPORT"] == (count == 2)
    assert config["ARCH_X86_64"] and config["PLAT_PC99"] and config["SUPPORT_PCID"]
    assert config["PRINTING"] and not any(config[flag] for flag in ("KERNEL_MCS", "FASTPATH", "VTX", "IOMMU", "DEBUG_BUILD"))
    image = root / (profile + ".elf")
    shutil.copyfile(folder / "kernel.elf", image)
    shutil.rmtree(folder)
    return image, {"generated_config": config, "generated_config_sha256": sha(config_bytes),
                   "bytes": image.stat().st_size, "sha256": sha(image.read_bytes())}


def linked(image, count):
    """Bind the AP, queue exchange and scheduling sites to linked instructions."""
    symbols = subprocess.check_output(["/usr/bin/nm", image], text=True)
    observed = {name: int(address, 16)
                for address, name in re.findall(r"(?m)^([0-9a-f]+) \w (\S+)$", symbols)}
    ap_subjects = ("boot_node", "clh_lock_init", "big_kernel_lock", "start_boot_aps")
    if count == 1:
        assert not set(ap_subjects) & set(observed)
        return {"absent_symbols": list(ap_subjects)}
    assert set(ap_subjects) <= set(observed)
    machine = subprocess.check_output(["/usr/bin/objdump", "-d", "--disassemble=boot_node", image], text=True)
    rows = []
    for instruction in machine.splitlines():
        found = re.match(r"^([0-9a-f]+):\s+((?:[0-9a-f]{2}\s)+)\s*(.*)$", instruction)
        if found and found[3]:
            rows.append({"address": int(found[1], 16), "bytes": "".join(found[2].split()), "asm": found[3]})
    exchange, = [row for row in rows if re.match(r"xchg\s+%rax,.*<big_kernel_lock\+0x[0-9a-f]+>", row["asm"])]
    schedule, = [row for row in rows if re.match(r"call\s+[0-9a-f]+ <schedule>$", row["asm"])]
    assert observed["boot_node"] == rows[0]["address"] < exchange["address"] < schedule["address"]
    assert int(re.search(r"call\s+([0-9a-f]+)", schedule["asm"])[1], 16) == observed["schedule"]
    assert any("pause" == row["asm"] for row in rows if exchange["address"] < row["address"] < schedule["address"])
    return {"symbols": {name: observed[name] for name in (*ap_subjects, "schedule", "activateThread")},
            "exchange": exchange, "schedule_call": schedule,
            "disassembled_ap": rows}


def observe(tools, root, iso, count, sites, bochs, helpers):
    """Observe the AP lifecycle and exact userspace marker on ordinary media."""
    cfg, rc = root / "pc99.bochsrc", root / "observe.rc"
    config = helpers["configuration"](tools["bios"], tools["vga"], iso, root)
    assert config.count("count=1,") == 1
    cfg.write_text(config.replace("count=1,", f"count={PROTOCOL['boot']['vcpus']},"))
    target = {}
    if count == 2:
        target = {"ap_entry": sites["symbols"]["boot_node"], "ap_clh_exchange": sites["exchange"]["address"],
                  "ap_schedule_call": sites["schedule_call"]["address"]}
    target["user_probe"] = PROBE
    commands = [f"lbreak {address:#x}" for address in target.values()] + ["c\nr\nsreg"] * len(target) + ["q", ""]
    rc.write_text("\n".join(commands))
    args = [str(tools["emulator"]), "-q", "-f", str(cfg), "-debugger", "-rc", str(rc)]
    env = {"LC_ALL": "C", "TZ": "UTC", "TERM": "xterm", "PATH": "/usr/bin:/bin",
           "BXSHARE": str(bochs / "usr/share/bochs"),
           "LTDL_LIBRARY_PATH": str(bochs / "usr/lib/x86_64-linux-gnu/bochs/plugins")}
    reply = subprocess.run([tools["pty"], "-q", "-e", "-f", "-c", join(args), "/dev/null"],
                           cwd=root, env=env, input="", text=True, capture_output=True,
                           timeout=PROTOCOL["boot"]["max_seconds_per_emulation"])
    assert reply.returncode == 0 and not reply.stderr, (reply.returncode, reply.stdout[-4500:], reply.stderr)
    pattern = r"(?m)^\(([01])\) Breakpoint ([1-4]), (0x[0-9a-f]+) in [^\n]+"
    stops = list(re.finditer(pattern, reply.stdout))
    assert len(stops) == len(target), reply.stdout[-4500:]
    names = list(target)
    rows = []
    for index, stop in enumerate(stops):
        cpu, number, address = int(stop[1]), int(stop[2]), int(stop[3], 16)
        name = names[number - 1]
        assert address == target[name] and cpu == (0 if name == "user_probe" else 1)
        section = reply.stdout[stop.end():stops[index + 1].start() if index + 1 < len(stops) else None]
        trace = re.search(rf"(?m)^\({cpu}\) \[(0x[0-9a-f]+)\] ([0-9a-f]+):([0-9a-f]+) .*?; ([0-9a-f]+)$", section)
        assert trace and int(trace[3], 16) == address, section
        row = {"name": name, "address": address, "cpu": cpu, "physical": int(trace[1], 16),
               "selector": int(trace[2], 16), "bytes": trace[4]}
        if name == "user_probe":
            r15 = int(re.search(r"(?m)^r15: ([0-9a-f_]+)$", section)[1].replace("_", ""), 16)
            assert row["selector"] & 3 == 3 and row["bytes"] == "f390" and r15 == MARKER
            row["r15"] = r15
        else:
            assert row["selector"] & 3 == 0
        rows.append(row)
    assert len({row["name"] for row in rows}) == len(target)
    assert [row["name"] for row in rows if row["cpu"] == 1] == [name for name in target if name != "user_probe"]
    if count == 2:
        for row in rows:
            if row["name"] in ("ap_clh_exchange", "ap_schedule_call"):
                assert row["bytes"] == sites[{"ap_clh_exchange": "exchange", "ap_schedule_call": "schedule_call"}[row["name"]]]["bytes"]

    serial = (root / "serial.log").read_text()
    assert "Loading pinned source boot fixture" in serial and "Loader returned" not in serial
    assert "not supported by the processor" not in serial and "Booting all finished, dropped to user space" in serial
    nodes = [{"node": int(node), "apic_id": int(apic)}
             for node, apic in re.findall(r"Starting node #(\d+) with APIC ID (\d+)", serial)]
    assert nodes == [{"node": core, "apic_id": core} for core in range(count)]
    emulator_log = (root / "bochs.log").read_text()
    assert "CPU0" in emulator_log and "CPU1" in emulator_log
    return {"configured_vcpus": PROTOCOL["boot"]["vcpus"], "stops": rows, "serial_nodes": nodes,
            "boot_finished": True, "untyped_region_notices": serial.count("Too many untyped regions for boot info")}


def main():
    """Pin reused input artifacts and produce scoped evidence for both stock images."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("source", "tree", "build_tools", "grub_tools", "bochs_tools", "scratch"):
        parser.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    args = parser.parse_args()
    for name, expected in PROTOCOL["inputs"].items():
        assert sha((RT / name).read_bytes()) == expected, name
    helpers = runpy.run_path(str(BUILD / "check.py"))
    boot = runpy.run_path(str(BOCHS / "check.py"))
    previous_boot = json.loads((BOCHS / "evidence.json").read_bytes())
    source = check_source(args.source, args.tree, helpers)
    commands, env, build_tools = helpers["tools"](args.build_tools)
    assert build_tools == json.loads((BUILD / "evidence.json").read_bytes())["tools"]
    tools = {name: args.grub_tools / "usr/bin" / name for name in ("grub-mkimage", "genisoimage", "isoinfo")}
    tools.update({name: Path("/usr/bin") / name for name in ("as", "ld", "nm", "objdump")})
    tools.update(emulator=args.bochs_tools / "usr/bin/bochs-bin", pty=Path("/usr/bin/script"),
                 bios=args.bochs_tools / "usr/share/bochs/BIOS-bochs-latest",
                 vga=args.bochs_tools / "usr/share/vgabios/vgabios.bin")
    tool_bytes = {path.name: sha(path.read_bytes()) for path in (
        *tools.values(), *(args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins").glob("libbx_*.so.0.0.0"))}
    assert all(previous_boot["tool_artifacts"][name] == value for name, value in tool_bytes.items()
               if name not in ("nm", "objdump"))
    grub = runpy.run_path(str(GRUB / "check.py"))
    sparse = runpy.run_path(str(XSAVE / "check.py"))["sparse_media"]
    results = {}
    with TemporaryDirectory(prefix="rt38-smp-", dir=args.scratch) as directory:
        root = Path(directory)
        env["PYTHONPYCACHEPREFIX"] = str(root / "empty-python-cache")
        for profile, cores in PROTOCOL["variant"].items():
            kernel, built = compile_image(profile, cores, root, args.source, commands, env, grub)
            sites = linked(kernel, cores)
            with TemporaryDirectory(prefix="rt38-smp-media-", dir=root) as media_dir:
                media = Path(media_dir)
                iso, inputs = sparse(grub, tools, args, media, kernel)
                assert inputs["kernel_sha256"] == built["sha256"]
                observed = observe(tools, media, iso, cores, sites, args.bochs_tools, boot)
            results[profile] = {"build": built, "linked": sites, "media": inputs, "observation": observed}
    configs = [results[name]["build"]["generated_config"] for name in ("control", "smp")]
    delta = {key: [configs[0][key], configs[1][key]] for key in configs[0] if configs[0][key] != configs[1][key]}
    assert delta == {"MAX_NUM_NODES": ["1", "2"], "ENABLE_SMP_SUPPORT": [False, True]}, delta
    print(json.dumps({"experiment": PROTOCOL["id"], "baseline": PROTOCOL["baseline"], "source": source,
                      "python": platform.python_version(), "configs_delta": delta, "build_tools": build_tools,
                      "protocol_sha256": sha((HERE / "protocol.json").read_bytes()), "tools_sha256": tool_bytes,
                      "check_sha256": sha(Path(__file__).read_bytes()), "results": results}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
