"""Rebuild pinned PC99 kernels and distinguish loader, CPU and userspace boot dispositions."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import platform
import re
import runpy
import shutil
import socket
import struct
import subprocess
from tempfile import TemporaryDirectory
from time import monotonic, sleep

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "3d92834d2f0a9d4a75472a490c7999851c0e265f"
PRIOR = HERE.parent / "SEL4-X64-BUILD-SCOPE-01"
PADDED_BYTES = 12 * 1024**2
MARKER = 0x4C4C4D4C50433939
PROBE_RIP = (0x40000A, 0x40000C)
JUMP = "Jumping to kernel"
CPU_CASES = [
    ("missing-fsgsbase", "Nehalem", "fsgsbase instructions not supported by the processor"),
    ("missing-huge-page", "Nehalem,+fsgsbase", "Huge page not supported by the processor"),
    ("missing-pcid", "Nehalem,+fsgsbase,+pdpe1gb", "PCIDs not supported by the processor"),
    ("requested-pcid", "Nehalem,+fsgsbase,+pdpe1gb,+pcid", "PCIDs not supported by the processor"),
]
DIAGNOSTIC_FLAGS = [
    "-DKernelFastpath=OFF", "-DKernelSupportPCID=OFF",
    "-DKernelVerificationBuild=OFF", "-DKernelPrinting=ON", "-DKernelNumDomains=1", "-DKernelIOMMU=OFF",
]


def sha(data):
    """Identify exact kernel, module and runtime tool bytes."""
    return sha256(data).hexdigest()


def exact(path):
    """Read predecessor material at the immutable comparison commit."""
    data = subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    assert data == path.read_bytes()
    return data


def command(args, *, cwd, env):
    """Run a bounded local setup or build command and retain actionable failures."""
    result = subprocess.run(args, cwd=cwd, env=env, capture_output=True, timeout=90)
    assert result.returncode == 0, (args[0], result.stdout[-3000:], result.stderr[-3000:])
    return result.stdout


def load_image(raw):
    """Fingerprint load bytes and headers while excluding only ELF section-table metadata."""
    header = struct.unpack_from("<16sHHIQQQIHHHHHH", raw)
    assert header[0][:7] == b"\x7fELF\x02\x01\x01" and (header[5], header[9], header[10]) == (64, 56, 3)
    normalized = bytearray(raw)
    normalized[40:48] = bytes(8)
    normalized[58:64] = bytes(6)
    segments = []
    for index in range(3):
        start = 64 + index * 56
        kind, flags, offset, vaddr, paddr, length, memory, alignment = struct.unpack_from("<II6Q", raw, start)
        assert kind == 1 and length <= memory and offset + length <= len(raw)
        segments.append({"flags": flags, "offset": offset, "virtual": vaddr, "physical": paddr,
                         "file_bytes": length, "memory_bytes": memory, "alignment": alignment,
                         "loaded_bytes_sha256": sha(normalized[offset:offset + length])})
    return {"entry": header[4], "segments": segments}


def build_diagnostic(root, source, commands, env):
    """Build a distinct printed, single-domain control with PCID and fastpath disabled."""
    directory = root / "diagnostic-build"
    flags = [*DIAGNOSTIC_FLAGS, f"-DCMAKE_C_FLAGS=-ffile-prefix-map={root}=/pc99-fixture"]
    command([commands["cmake"], "-S", source, "-B", directory, "-G", "Ninja",
             "-C", source / "configs/X64_verified.cmake", *flags], cwd=root, env=env)
    command([commands["ninja"], "-C", directory, "-j2", "kernel.elf"], cwd=root, env=env)
    raw = (directory / "kernel.elf").read_bytes()
    output = root / "diagnostic.elf"
    output.write_bytes(raw)
    config = (directory / "gen_config/kernel/gen_config.json").read_bytes()
    selected = {name: json.loads(config)[name] for name in (
        "FASTPATH", "SUPPORT_PCID", "VERIFICATION_BUILD", "PRINTING", "NUM_DOMAINS",
        "MAX_NUM_NODES", "IOMMU", "VTX", "ARCH_X86_64", "PLAT_PC99")}
    assert selected == {"FASTPATH": False, "SUPPORT_PCID": False, "VERIFICATION_BUILD": False,
                        "PRINTING": True, "NUM_DOMAINS": "1", "MAX_NUM_NODES": "1",
                        "IOMMU": False, "VTX": False, "ARCH_X86_64": True, "PLAT_PC99": True}
    shutil.rmtree(directory)
    return output, {"flags": [*DIAGNOSTIC_FLAGS, "-DCMAKE_C_FLAGS=-ffile-prefix-map=<build-root>=/pc99-fixture"],
                    "generated_config_sha256": sha(config), "config": selected, "load_image": load_image(raw)}


def make_iso(grub, tools, root, kernel, padded, load_module=True):
    """Package unmodified kernel bytes and verify both boot inputs by independent extraction."""
    stage = root / "iso-tree"
    boot = stage / "boot"
    (boot / "grub").mkdir(parents=True, exist_ok=True)
    shutil.copyfile(kernel, boot / "kernel.elf")
    env = {"LC_ALL": "C", "PATH": "/usr/bin:/bin", "TZ": "UTC",
           "LD_LIBRARY_PATH": str(grub / "usr/lib/x86_64-linux-gnu")}
    command([tools["as"], "--64", HERE / "probe.S", "-o", "probe.o"], cwd=root, env=env)
    command([tools["ld"], "-m", "elf_x86_64", "--build-id=none", "-T", HERE / "probe.ld",
             "-o", boot / "probe.elf", "probe.o"], cwd=root, env=env)
    compact = (boot / "probe.elf").read_bytes()
    if padded:
        with (boot / "probe.elf").open("r+b") as file:
            file.truncate(PADDED_BYTES)
    probe = (boot / "probe.elf").read_bytes()
    assert probe.startswith(compact) and not any(probe[len(compact):])
    config = (HERE / "early.cfg").read_bytes()
    if not load_module:
        directive = b"module2 /boot/probe.elf\n"
        assert config.count(directive) == 1
        config = config.replace(directive, b"")
    early_config = root / "early.cfg"
    early_config.write_bytes(config)
    command([tools["grub-mkimage"], "-O", "i386-pc-eltorito", "-d", grub / "usr/lib/grub/i386-pc",
             "-p", "/boot/grub", "-o", boot / "grub/core.img", "-c", early_config, "biosdisk",
             "iso9660", "multiboot2", "serial", "terminal", "echo", "boot"], cwd=root, env=env)
    iso = root / "pc99.iso"
    command([tools["genisoimage"], "-quiet", "-b", "boot/grub/core.img", "-no-emul-boot",
             "-boot-load-size", "4", "-boot-info-table", "-r", "-o", iso, stage], cwd=root, env=env)
    for name, expected in (("kernel.elf", kernel.read_bytes()), ("probe.elf", probe)):
        extracted = command([tools["isoinfo"], "-R", "-i", iso, "-x", f"/boot/{name}"], cwd=root, env=env)
        assert extracted == expected
    return iso, {"kernel_sha256": sha(kernel.read_bytes()), "probe_sha256": sha(probe),
                 "probe_bytes": len(probe), "unchanged_compact_probe_sha256": sha(compact),
                 "load_module": load_module, "loader_script_sha256": sha(config)}


def qmp(reader, connection, name, arguments=None):
    """Read one emulator response by explicit command identity, ignoring event messages."""
    request = {"execute": name, "id": name}
    if arguments is not None:
        request["arguments"] = arguments
    connection.sendall((json.dumps(request) + "\n").encode())
    while True:
        line = reader.readline()
        assert line, f"emulator disconnected during {name}"
        response = json.loads(line)
        if response.get("id") == name:
            assert "return" in response, response
            return response["return"]


def vm_base(tools, deps, cpu):
    """Choose the fixed single-core emulated PC with networking and display disabled."""
    return [tools["qemu"], "-L", deps / "usr/share/qemu", "-bios", tools["bios"],
            "-machine", "pc,accel=tcg", "-cpu", cpu, "-m", "256M", "-smp", "1",
            "-display", "none", "-vga", "none", "-monitor", "none", "-nic", "none", "-no-reboot"]


def see_guest(tools, deps, root, iso, cpu, marker, *, user=False):
    """Wait for a specific serial milestone and, when requested, sample the user registers."""
    serial, channel = (root / name for name in ("serial.log", "monitor.sock"))
    serial.unlink(missing_ok=True)
    channel.unlink(missing_ok=True)
    args = vm_base(tools, deps, cpu) + [
        "-serial", f"file:{serial}", "-qmp", f"unix:{channel},server=on,wait=off", "-boot", "d", "-cdrom", iso]
    env = {"LC_ALL": "C", "PATH": "/usr/bin:/bin",
           "LD_LIBRARY_PATH": str(deps / "usr/lib/x86_64-linux-gnu")}
    snapshot = None
    with subprocess.Popen(args, cwd=root, env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as vm:
        try:
            deadline = monotonic() + 12
            while monotonic() < deadline:
                if serial.exists() and marker in serial.read_text():
                    break
                assert vm.poll() is None, cpu
                sleep(0.05)
            else:
                raise AssertionError((cpu, marker, serial.read_text()))
            with socket.socket(socket.AF_UNIX) as connection:
                connection.settimeout(3)
                connection.connect(str(channel))
                with connection.makefile("rb") as reader:
                    hello = json.loads(reader.readline())
                    assert hello["QMP"]["version"]["qemu"] == {"major": 10, "minor": 0, "micro": 13}
                    qmp(reader, connection, "qmp_capabilities")
                    if user:
                        while monotonic() < deadline:
                            snapshot = qmp(reader, connection, "human-monitor-command", {"command-line": "info registers"})
                            state = registers(snapshot)
                            if state["cpl"] == 3 and state["rip"] in PROBE_RIP and state["r15"] == MARKER:
                                break
                            sleep(0.05)
                        else:
                            raise AssertionError(snapshot)
                    qmp(reader, connection, "quit")
            stdout, stderr = vm.communicate(timeout=5)
            assert not stdout and vm.returncode == 0, (cpu, stdout, stderr)
        finally:
            if vm.poll() is None:
                vm.kill()
                vm.communicate(timeout=5)
    raw = serial.read_bytes().decode()
    clean = re.sub(r"\x1b\[[0-9;]*[A-Za-z]", "", raw.replace("\r", "").replace("\x00", ""))
    assert JUMP in clean and "Loader returned" not in clean
    return clean, stderr.decode(), snapshot


def registers(snapshot):
    """Decode the relevant x86 CPU state reported by the emulator monitor."""
    names = ("RIP", "R15", "CPL", "CR0", "CR3", "CR4", "EFER")
    return {name.lower(): int(re.search(rf"\b{name}=([0-9a-f]+)", snapshot)[1], 16) for name in names}


def exact_boot(tools, deps, root, grub, kernel):
    """Record a direct ELF refusal and four ordered kernel CPU-feature refusals."""
    env = {"LC_ALL": "C", "PATH": "/usr/bin:/bin",
           "LD_LIBRARY_PATH": str(deps / "usr/lib/x86_64-linux-gnu")}
    direct = subprocess.run(vm_base(tools, deps, "Nehalem") + ["-serial", "none", "-kernel", kernel],
                            cwd=root, env=env, capture_output=True, text=True, timeout=15)
    assert direct.returncode == 1 and "Cannot load x86-64 image, give a 32bit one." in direct.stderr
    data = {"direct_loader": direct.stderr.strip()}
    iso, media = make_iso(grub, tools, root, kernel, False)
    cases = {}
    for name, cpu, expected in CPU_CASES:
        output, stderr, _ = see_guest(tools, deps, root, iso, cpu, expected)
        assert [message for message in output.splitlines() if message.endswith("processor")] == [expected]
        if name == "requested-pcid":
            assert "TCG doesn't support requested feature: CPUID.01H:ECX.pcid [bit 17]" in stderr
        else:
            assert not stderr
        cases[name] = {"cpu": cpu, "serial": output.splitlines(), "qemu_stderr": stderr}
    return data | {"grub_media": media, "cpu_controls": cases}


def diagnostic_boot(tools, deps, root, grub, kernel):
    """Exercise compact and padded module placement and verify a genuine ring-three endpoint."""
    iso, missing = make_iso(grub, tools, root, kernel, False, load_module=False)
    bad, stderr, _ = see_guest(tools, deps, root, iso, "max", "Expect at least one boot module")
    assert not stderr and "dropped to user space" not in bad
    iso, padded = make_iso(grub, tools, root, kernel, True)
    no_xsave, stderr, _ = see_guest(tools, deps, root, iso, "Nehalem,+fsgsbase,+pdpe1gb", "XSAVE not supported")
    assert not stderr and "dropped to user space" not in no_xsave
    good, stderr, snapshot = see_guest(tools, deps, root, iso, "max", "Booting all finished, dropped to user space", user=True)
    assert not stderr
    state = registers(snapshot)
    assert state["cpl"] == 3 and state["r15"] == MARKER and state["rip"] in PROBE_RIP
    assert state["cr0"] & (1 << 31) and state["cr3"] != 0 and state["cr4"] & (1 << 5)
    assert not state["cr4"] & (1 << 17) and state["efer"] & (1 << 10)
    assert "Kernel init: Too many untyped regions for boot info" in good
    serial = {label: body.splitlines() for label, body in (
        ("missing_boot_module", bad), ("padded_module_without_xsave", no_xsave),
        ("padded_module_enters_user", good))}
    relevant = {label: [line for line in lines if any(token in line for token in (
        "module #0:", "Kernel loaded to:", "Expect at least one boot module", "XSAVE not supported",
        "v_entry=", "dropped to user space", "Too many untyped regions"))] for label, lines in serial.items()}
    assert missing["kernel_sha256"] == padded["kernel_sha256"] == sha(kernel.read_bytes())
    elf_digest = padded.pop("kernel_sha256")
    missing.pop("kernel_sha256")
    return {"missing_module_media": missing, "padded_media": padded, "serial_milestones": relevant,
            "ring3_state": {key: value for key, value in state.items() if key != "rip"},
            "observed_rip_in_probe_loop": True, "probe_loop_addresses": PROBE_RIP}, {
                "serial": serial, "qmp_registers": snapshot, "sampled_rip": state["rip"],
                "diagnostic_elf_sha256": elf_digest}


def main():
    """Run the two previously pinned images and independent diagnostic boot controls."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("archive", "tree", "build_tools", "grub_tools", "qemu_tools", "qemu_dependencies"):
        parser.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    parser.add_argument("--raw", type=Path, required=True)
    args = parser.parse_args()
    predecessor, predecessor_receipt = (exact(PRIOR / name) for name in ("check.py", "evidence.json"))
    base = runpy.run_path(str(PRIOR / "check.py"))
    old = json.loads(predecessor_receipt)
    build_tools, build_env, versions = base["tools"](args.build_tools)
    assert versions == old["tools"]
    tools = {name: args.grub_tools / "usr/bin" / name for name in ("grub-mkimage", "genisoimage", "isoinfo")}
    tools.update({"as": Path("/usr/bin/as"), "ld": Path("/usr/bin/ld"),
                  "qemu": args.qemu_tools / "usr/bin/qemu-system-x86_64",
                  "bios": args.qemu_tools / "usr/share/seabios/bios-256k.bin"})
    with TemporaryDirectory(prefix="pc99-", dir="/tmp") as scratch:
        root = Path(scratch)
        source, files = base["checked_source"](args.archive, args.tree, root)
        exact_results = {}
        for profile in ("upstream-default", "fastpath-disabled"):
            record = base["build"](source, profile, root, build_tools, build_env)
            assert record == old["profiles"][profile]
            built = root / f"build-{profile}"
            kernel = root / f"{profile}.elf"
            shutil.copyfile(built / "kernel.elf", kernel)
            shutil.rmtree(built)
            exact_results[profile] = exact_boot(tools, args.qemu_dependencies, root, args.grub_tools, kernel)
        diagnostic, diagnostic_build = build_diagnostic(root, source, build_tools, build_env)
        diagnostic_result, raw = diagnostic_boot(tools, args.qemu_dependencies, root, args.grub_tools, diagnostic)
    args.raw.write_text(json.dumps(raw, indent=2, sort_keys=True) + "\n")
    print(json.dumps({"pin": PIN, "python": platform.python_version(), "verified_source_files": files,
                      "build_runner_sha256": sha(predecessor), "build_receipt_sha256": sha(predecessor_receipt),
                      "tools_sha256": {key: sha(path.read_bytes()) for key, path in tools.items()},
                      "fixture_sha256": {name: sha((HERE / name).read_bytes())
                                         for name in ("early.cfg", "probe.S", "probe.ld")},
                      "kvm_device_available": Path("/dev/kvm").is_char_device(),
                      "exact_pc99": exact_results,
                      "diagnostic_build": diagnostic_build, "diagnostic_boot": diagnostic_result,
                      "proof_sessions_replayed": 0}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
