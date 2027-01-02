"""Rebuild the archived combined PC99 configuration and observe bounded stock startup."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import runpy
import shutil
import subprocess
from tempfile import TemporaryDirectory

import pexpect
import ptyprocess

HERE = Path(__file__).resolve().parent
RT = HERE.parent
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
BUILD = RT / "SEL4-X64-BUILD-SCOPE-01"
GRUB = RT / "SEL4-X64-BOOT-QUALIFICATION-01"
BOCHS = RT / "SEL4-X64-BOCHS-BOOT-01"
XSAVE = RT / "SEL4-X64-XSAVE-BOOT-01"
PREVIOUS = RT / "X64-PROFILE-COMPOSITION-AUDIT-01/evidence.json"
VT = ("vtx_init", "vtd_init_num_iopts", "vtd_init")
COMMON = ("boot_node", "init_cpu", "halt", "start_boot_aps", "apic_send_startup_ipi")


def sha(raw):
    """Identify the exact consumed bytes."""
    return sha256(raw).hexdigest()


def run(*args, **kwargs):
    """Capture a build or inspection tool's complete result."""
    return subprocess.run(args, capture_output=True, text=True, check=True, timeout=90, **kwargs)


def linked(kernel, build, readelf):
    """Check the ELF's public symbols against file-backed instructions and a second header view."""
    body = kernel.read_bytes()
    view = run(readelf, "-W", "-l", kernel).stdout
    entry, loads = build["elf_segments"](body, view)
    symbols = run("/usr/bin/nm", kernel).stdout
    symbols = {name: int(address, 16)
               for address, name in re.findall(r"(?m)^([0-9a-f]+) [tT] (\S+)$", symbols)}

    def at(address):
        """Extract bytes beginning at a unique address within the ELF file mapping."""
        load, = [row for row in loads if row["virtual"] <= address < row["virtual"] + row["file_bytes"]]
        offset = load["offset"] + address - load["virtual"]
        return {"virtual": address, "physical": load["physical"] + address - load["virtual"],
                "bytes": body[offset:offset + 16].hex()}

    sites = {name: at(symbols[name]) for name in (*COMMON, *VT) if name in symbols}
    assert set(COMMON) <= sites.keys()
    if "vtx_init" in sites:
        text = run("/usr/bin/objdump", "-d", "--disassemble=vtx_init", kernel).stdout
        matches = re.findall(r"(?m)^\s*([0-9a-f]+):\s+f3 0f c7 (?:[0-9a-f]{2}\s+)+vmxon\s", text)
        assert len(matches) == 1, [line for line in text.splitlines() if "vmxon" in line]
        address, = matches
        sites["vmxon"] = at(int(address, 16))
        assert sites["vmxon"]["bytes"].startswith("f30fc7")
    if "vtd_init" in sites:
        text = run("/usr/bin/objdump", "-d", "--disassemble=vtd_init", kernel).stdout
        zero = re.search(r"(?m)^\s*([0-9a-f]+):\s+8b 0d .*<x86KSnumDrhu>\n\s*[0-9a-f]+:\s+85 c9\s+test\s+%ecx,%ecx\n\s*[0-9a-f]+:\s+0f 84 (?:[0-9a-f]{2} ){3}[0-9a-f]{2}\s+je\s+([0-9a-f]+)", text)
        assert zero, text[:1600]
        sites["vtd_zero_units"] = at(int(zero[2], 16))
        assert at(int(zero[1], 16))["bytes"].startswith("8b0d")
    return {"entry": at(entry), "segments": loads, "sites": sites}


def compile_image(case, source, folder, commands, env, build):
    """Realize the archived requested options through a fresh upstream CMake/Ninja build."""
    flags = [f"-D{name}={value}" for name, value in case["requested"].items()]
    run(commands["cmake"], "-S", source, "-B", folder, "-G", "Ninja", "-C",
        source / "configs/X64_verified.cmake", *flags, env=env, cwd=folder.parent)
    config = (folder / "gen_config/kernel/gen_config.json").read_bytes()
    header = (folder / "gen_config/kernel/gen_config.h").read_bytes()
    values = json.loads(config)
    assert sha(config) == case["config_sha256"]
    assert {key: values[key] for key in case["realized"]} == case["realized"]
    for name in ("ENABLE_SMP_SUPPORT", "VTX", "IOMMU", "X86_64_VTX_64BIT_GUESTS", "FASTPATH"):
        assert bool(re.search(rb"(?m)^#define CONFIG_" + name.encode() + rb"\s+1$", header)) == values[name], name
    compiled = run(commands["ninja"], "-C", folder, "-j2", "kernel.elf", env=env, cwd=folder.parent)
    kernel = folder / "kernel.elf"
    mapped = linked(kernel, build, commands["readelf"])
    assert all((name in mapped["sites"]) == values["VTX"] for name in ("vtx_init", "vmxon"))
    assert all((name in mapped["sites"]) == values["IOMMU"] for name in VT[1:])
    return kernel, {"requested": case["requested"], "configuration": values, "configuration_sha256": sha(config),
                    "header_sha256": sha(header), "elf_sha256": sha(kernel.read_bytes()),
                    "elf_size": kernel.stat().st_size, "linked": mapped,
                    "warnings": [r.replace(str(folder), "<BUILD>") for r in compiled.stderr.splitlines()]}



def debugger(tools, args, work, iso, linked):
    """Drive read-only breakpoints, record every stop and bound continued stock execution."""
    config_fn = runpy.run_path(str(BOCHS / "check.py"))["configuration"]
    cfg = work / "pc99.bochsrc"
    configuration = config_fn(tools["bios"], tools["vga"], iso, work)
    assert configuration.count("count=1,") == 1
    cfg.write_text(configuration.replace("count=1,", "count=2,"))
    env = {"LC_ALL": "C", "TZ": "UTC", "TERM": "xterm", "PATH": "/usr/bin:/bin",
           "BXSHARE": str(args.bochs_tools / "usr/share/bochs"),
           "LTDL_LIBRARY_PATH": str(args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins")}
    prompt = r"<bochs:\d+> "
    raw = []
    targets = {
        "entry": linked["entry"]["physical"],
        **{name: facts["virtual"] for name, facts in linked["sites"].items()},
        "user_probe": 0x40000A,
    }
    if args.coarse:
        for name in ("vtd_zero_units", "start_boot_aps", "apic_send_startup_ipi"):
            targets.pop(name, None)
    events = []
    with pexpect.spawn(str(tools["emulator"]), ["-q", "-f", str(cfg), "-debugger"],
                       cwd=work, env=env, timeout=PROTOCOL["boot"]["max_seconds_per_run"], encoding="utf-8",
                       codec_errors="replace", echo=False) as session:
        def command(text):
            """Send a debugger read or execution directive and preserve the complete reply."""
            session.sendline(text)
            event = session.expect([prompt, pexpect.EOF, pexpect.TIMEOUT])
            response = session.before.replace("\r", "")
            raw.append({"command": text, "response": response})
            (work / "debugger-progress.json").write_text(json.dumps(raw))
            return event, response

        assert session.expect([prompt, pexpect.EOF, pexpect.TIMEOUT]) == 0, session.before[-2000:]
        for name, address in targets.items():
            mode = "pbreak" if name == "entry" else "lbreak"
            event, response = command(f"{mode} {address:#x}")
            assert event == 0 and "error" not in response.lower(), response
        for _ in range(20):
            event, output = command("c")
            stop = re.search(r"(?m)^\(([01])\) Breakpoint (\d+), (0x[0-9a-f]+) in ", output)
            if stop is None:
                terminal = ["bounded-debugger-stop", "emulator-exit", "observer-timeout"][event]
                if event == 2:
                    session.sendintr()
                    outcome = session.expect([prompt, pexpect.EOF, pexpect.TIMEOUT], timeout=5)
                    raw.append({"command": "interrupt-observer", "response": session.before.replace("\r", "")})
                    if outcome == 0:
                        for read in ("r", "creg", "sreg"):
                            command(read)
                        command("q")
                if event == 0:
                    command("q")
                break
            cpu, number, address = int(stop[1]), int(stop[2]), int(stop[3], 16)
            name = list(targets)[number - 1]
            assert targets[name] == address
            events.append({"name": name, "cpu": cpu, "address": address, "trace_index": len(raw) - 1})
            assert command(f"cpu {cpu}")[0] == 0
            for read in ("r", "creg", "sreg"):
                assert command(read)[0] == 0
            if name == "entry":
                assert command("sb 80000000")[0] == 0
            elif name == "vmxon":
                assert command(f"step {cpu} 1")[0] == 0
                assert command("r")[0] == 0
            elif name == "apic_send_startup_ipi":
                session.timeout = 25
                assert command("sb 1000000")[0] == 0
            elif name == "halt":
                terminal = "linked-kernel-halt"
                command("q")
                break
            elif name == "user_probe":
                if any(row["name"] == "boot_node" and row["cpu"] == 1 for row in events):
                    terminal = "user-and-ap-observed"
                    command("q")
                    break
                assert command(f"del {number}")[0] == 0
            if name == "boot_node" and cpu == 1 and any(row["name"] == "user_probe" for row in events):
                terminal = "user-and-ap-observed"
                command("q")
                break
        else:
            raise RuntimeError("debugger stop count exceeded the protocol budget")
    serial = (work / "serial.log").read_text(errors="replace")
    serial = re.sub(r"\x1b\[[0-9;]*[A-Za-z]", "", serial).replace("\x00", "")
    assert "Loading pinned source boot fixture" in serial
    assert events and events[0]["name"] == "entry" and events[0]["cpu"] == 0
    log = (work / "bochs.log").read_text(errors="replace").splitlines()
    apic_log = [line for line in log if re.search(r"Deliver (?:INIT|Start Up) IPI|CPU 1 started up|Halting until SIPI|cpu software reset", line)]
    return {"targets": targets, "terminal": terminal, "events": events, "raw": raw,
            "serial": serial.splitlines(), "apic_log": apic_log}


def observe(args, root, kernel, artifact):
    """Package and verify an unchanged inert user module with the corresponding linked kernel."""
    grub = runpy.run_path(str(GRUB / "check.py"))
    sparse = runpy.run_path(str(XSAVE / "check.py"))["sparse_media"]
    prior = json.loads((BOCHS / "evidence.json").read_bytes())["tool_artifacts"]
    tools = {name: args.grub_tools / "usr/bin" / name for name in ("grub-mkimage", "genisoimage", "isoinfo")}
    tools.update({name: Path("/usr/bin") / name for name in ("as", "ld")})
    tools.update(emulator=args.bochs_tools / "usr/bin/bochs-bin",
                 bios=args.bochs_tools / "usr/share/bochs/BIOS-bochs-latest",
                 vga=args.bochs_tools / "usr/share/vgabios/vgabios.bin")
    plugin_dir = args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins"
    identities = {path.name: sha(path.read_bytes()) for path in (
        *tools.values(), *plugin_dir.glob("libbx_*.so.0.0.0"))}
    assert identities and all(prior[name] == checksum for name, checksum in identities.items())
    observer = {module.__name__: {"version": module.__version__, "sha256": sha(Path(module.__file__).read_bytes())}
                for module in (pexpect, ptyprocess)}
    with TemporaryDirectory(prefix="media-", dir=root) as directory:
        work = Path(directory)
        iso, media = sparse(grub, tools, args, work, kernel)
        assert media["kernel_sha256"] == artifact["elf_sha256"]
        expected = json.loads((BOCHS / "evidence.json").read_bytes())["results"]["upstream-default"]["media"]
        assert media["probe_sha256"] == expected["probe_sha256"]
        result = debugger(tools, args, work, iso, artifact["linked"])
        return {"media": media, "tools": identities, "observer": observer, **result}


def main():
    """Pin all reference artifacts, rebuild both archived cases and capture observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("archive", "tree", "build_tools", "grub_tools", "bochs_tools", "scratch"):
        parser.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    parser.add_argument("--raw", type=Path, required=True)
    parser.add_argument("--coarse", action="store_true")
    args = parser.parse_args()
    for name, expected in PROTOCOL["inputs"].items():
        assert sha((RT / name).read_bytes()) == expected, name
    build = runpy.run_path(str(BUILD / "check.py"))
    archive = json.loads(PREVIOUS.read_bytes())["configured_combination"]
    commands, env, tool_record = build["tools"](args.build_tools)
    assert tool_record == archive["tool_manifest"] == json.loads((BUILD / "evidence.json").read_bytes())["tools"]
    assert sha(args.archive.read_bytes()) == PROTOCOL["source_archive"]
    assert sha(args.tree.read_bytes()) == PROTOCOL["source_tree"]
    states = {}
    with TemporaryDirectory(prefix="rt38-combined-", dir=args.scratch) as temporary:
        root = Path(temporary)
        source, count = build["checked_source"](args.archive, args.tree, root)
        env["PYTHONPYCACHEPREFIX"] = str(root / "empty-python-cache")
        for name, case in PROTOCOL["profiles"].items():
            kernel, artifact = compile_image(archive["cases"][case], source, root / name, commands, env, build)
            states[name] = artifact
            states[name]["observation"] = observe(args, root, kernel, artifact)
            shutil.rmtree(kernel.parent)
    assert states["combined"]["elf_sha256"] != states["verification-control"]["elf_sha256"]
    inspector = {name: {"sha256": sha(Path("/usr/bin", name).read_bytes()),
                        "version": run(Path("/usr/bin", name), "--version").stdout.splitlines()[0]}
                 for name in ("nm", "objdump")}
    args.raw.write_text(json.dumps({"source_files": count, "states": states, "tools": tool_record,
                                   "inspectors": inspector, "observer": "coarse" if args.coarse else "detailed",
                                   "observer_protocol_sha256": sha((HERE / "observer-protocol.json").read_bytes()),
                                   "protocol_sha256": sha((HERE / "protocol.json").read_bytes())},
                                   indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
