"""Run passive and minimally interrupted observers on the exact same PC99 media."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import re
import runpy
import shutil
import subprocess
from tempfile import TemporaryDirectory
from time import monotonic

import pexpect

HERE = Path(__file__).resolve().parent
RT = HERE.parent
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
MANIFEST = RT / "PC99-COMBINED-MANIFEST-01"
BOCHS = RT / "SEL4-X64-BOCHS-BOOT-01"
BUILD = RT / "SEL4-X64-BUILD-SCOPE-01"
GRUB = RT / "SEL4-X64-BOOT-QUALIFICATION-01"
XSAVE = RT / "SEL4-X64-XSAVE-BOOT-01"
ARCHIVE = RT / "X64-PROFILE-COMPOSITION-AUDIT-01/evidence.json"
SITE = {"ap-one-stop": "start_boot_aps", "vtd-one-stop": "vtd_zero_units", "vmxon-stop": "vmxon", "vmxon-step": "vmxon"}


def sha(raw):
    """Identify the exact consumed bytes."""
    return sha256(raw).hexdigest()


def text(path):
    """Read an emulator log that may still be empty or growing."""
    return path.read_text(errors="replace") if path.exists() else ""


def relevant_apic(log):
    """Keep raw CPU1 lifecycle and APIC records in their original order."""
    return [line for line in log.splitlines() if re.search(
        r"Deliver (?:INIT|Start Up) IPI|CPU 1 started up|Halting until SIPI|cpu software reset", line)]


def passive(session, root, deadline):
    """Read logs without initializing the debugger or issuing guest or debugger commands."""
    first_kernel_sipi = None
    bounded_window = PROTOCOL["boot"]["passive_after_kernel_sipi_seconds"]
    drain = []
    while monotonic() < deadline:
        try:
            drain.append(session.read_nonblocking(65536, timeout=0.25))
        except pexpect.TIMEOUT:
            pass
        except pexpect.EOF:
            return "emulator-exit", [], "".join(drain)[-1600:]
        sipis = [line for line in relevant_apic(text(root / "bochs.log")) if "Deliver Start Up IPI" in line]
        if first_kernel_sipi is None and len(sipis) >= 2:
            first_kernel_sipi = monotonic()
        if first_kernel_sipi is not None and monotonic() - first_kernel_sipi >= bounded_window:
            return "passive-after-kernel-sipi", [], "".join(drain)[-1600:]
    return "wall-timeout", [], "".join(drain)[-1600:]


def debugger(session, deadline, preliminary, mode):
    """Set an endpoint and optionally one prior stop, then continue existing execution."""
    prompt = r"<bochs:\d+> "
    assert session.expect([prompt, pexpect.EOF, pexpect.TIMEOUT], timeout=10) == 0, session.before[-2000:]
    raw = []

    def command(directive):
        """Read an exact debugger reply up to the fixed host deadline."""
        session.sendline(directive)
        result = session.expect([prompt, pexpect.EOF, pexpect.TIMEOUT], timeout=max(0.1, deadline - monotonic()))
        response = session.before.replace("\r", "")
        raw.append({"command": directive, "response": response})
        return result, response

    if preliminary is not None:
        assert command(f"lbreak {preliminary['virtual']:#x}")[0] == 0
    assert command(f"lbreak {int(PROTOCOL['boot']['user_rip'], 16):#x}")[0] == 0
    terminal = None
    for _ in range(2 if preliminary else 1):
        event, reply = command("c")
        if event:
            terminal = ["", "emulator-exit", "wall-timeout"][event]
            break
        breakpoint = re.search(r"(?m)^\(([01])\) Breakpoint (\d+), (0x[0-9a-f]+) in ", reply)
        assert breakpoint, reply
        cpu, actual = int(breakpoint[1]), int(breakpoint[3], 16)
        assert cpu == 0
        if preliminary and actual == preliminary["virtual"]:
            assert len([r for r in raw if r["command"] == "c"]) == 1
            if mode in ("vmxon-stop", "vmxon-step"):
                assert command(f"del {breakpoint[2]}")[0] == 0
            if mode == "vmxon-step":
                assert command("step 0 1")[0] == 0
            continue
        assert actual == int(PROTOCOL["boot"]["user_rip"], 16)
        assert command("r")[0] == 0
        terminal = "user-endpoint"
        break
    assert terminal, raw
    return terminal, raw, ""


def bind_tools(args):
    """Use exact prior emulator, media-construction executables, firmware and plugins."""
    tools = {name: args.grub_tools / "usr/bin" / name for name in ("grub-mkimage", "genisoimage", "isoinfo")}
    tools.update({name: Path("/usr/bin") / name for name in ("as", "ld")})
    tools.update(emulator=args.bochs_tools / "usr/bin/bochs-bin",
                 bios=args.bochs_tools / "usr/share/bochs/BIOS-bochs-latest",
                 vga=args.bochs_tools / "usr/share/vgabios/vgabios.bin")
    plugin_dir = args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins"
    digests = {path.name: sha(path.read_bytes()) for path in (
        *tools.values(), *plugin_dir.glob("libbx_*.so.0.0.0"))}
    exact = json.loads((BOCHS / "evidence.json").read_bytes())["tool_artifacts"]
    assert all(exact[name] == digest for name, digest in digests.items())
    return tools, digests


def replay(args, root, image, mode, index, row, tools, config):
    """Run an independent emulator on the same immutable boot ISO."""
    work = root / f"{image}-{mode}-{index}"
    work.mkdir()
    iso, media, identity = row
    launch = config(tools["bios"], tools["vga"], iso, work)
    assert launch.count("count=1,") == 1
    cfg = work / "pc99.bochsrc"
    cfg.write_text(launch.replace("count=1,", "count=2,"))
    env = {"LC_ALL": "C", "TZ": "UTC", "TERM": "xterm", "PATH": "/usr/bin:/bin",
           "BXSHARE": str(args.bochs_tools / "usr/share/bochs"),
           "LTDL_LIBRARY_PATH": str(args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins")}
    flags = ["-q", "-f", str(cfg)]
    if mode != "passive":
        flags.append("-debugger")
    site = identity["linked"]["sites"].get(SITE.get(mode))
    deadline = monotonic() + PROTOCOL["boot"]["wall_limit_seconds"]
    with pexpect.spawn(str(tools["emulator"]), flags, cwd=work, env=env,
                       encoding="utf-8", codec_errors="replace", echo=False) as session:
        terminal, trace, startup_tail = (
            passive(session, work, deadline) if mode == "passive" else debugger(session, deadline, site, mode))
    serial = re.sub(r"\x1b\[[0-9;]*[A-Za-z]", "", text(work / "serial.log")).replace("\x00", "").splitlines()
    lines = relevant_apic(text(work / "bochs.log"))
    assert any("Loading pinned source boot fixture" in line for line in serial), startup_tail
    assert any("Jumping to kernel" in line for line in serial), serial
    return {"profile": image, "mode": mode, "repeat": index, "debugger_flag": "-debugger" in flags,
            "media": media, "terminal": terminal, "serial": serial, "apic_log": lines,
            "preliminary": site, "debugger": trace}



def step_control(args, prior, tools, emulator_tools, config):
    """Run the isolated single-step pair with the exact read-only ISO from the main replay."""
    study = (HERE / "step-protocol.json").read_bytes()
    contrast = json.loads(study)
    iso = args.step_iso
    expected = prior["states"]["combined"]
    media = expected["observation"]["media"].copy()
    for name, key in (("kernel.elf", "kernel_sha256"), ("probe.elf", "probe_sha256")):
        data = subprocess.check_output([tools["isoinfo"], "-R", "-i", iso, "-x", f"/boot/{name}"])
        assert sha(data) == media[key]
    media["iso_sha256"] = sha(iso.read_bytes())
    subject = (iso, media, expected)
    with TemporaryDirectory(prefix="rt38-apic-step-", dir=args.scratch) as directory:
        root = Path(directory)
        with ThreadPoolExecutor(max_workers=4) as pool:
            pending = [pool.submit(replay, args, root, "combined", mode, index, subject, tools, config)
                       for index in range(contrast["repeats"]) for mode in contrast["modes"]]
            runs = [future.result() for future in pending]
    assert sha(iso.read_bytes()) == media["iso_sha256"]
    return {"protocol_sha256": sha((HERE / "protocol.json").read_bytes()), "step_protocol_sha256": sha(study),
            "emulator_tools": emulator_tools, "runs": runs}


def main():
    """Build the two pinned artifacts once and repeat each observation in fresh emulator processes."""
    cli = argparse.ArgumentParser(description=__doc__)
    for name in ("archive", "tree", "build_tools", "grub_tools", "bochs_tools", "scratch"):
        cli.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    cli.add_argument("--raw", type=Path, required=True)
    cli.add_argument("--step-iso", type=lambda raw: Path(raw).resolve(strict=True))
    cli.add_argument("--linked-output", type=Path)
    cli.add_argument("--iso-output", type=Path)
    args = cli.parse_args()
    assert all(sha((RT / name).read_bytes()) == digest for name, digest in PROTOCOL["inputs"].items())
    prior = json.loads((MANIFEST / "raw-observation.json").read_bytes())
    recorded = json.loads(ARCHIVE.read_bytes())["configured_combination"]
    compile_image = runpy.run_path(str(MANIFEST / "check.py"))["compile_image"]
    cases = json.loads((MANIFEST / "protocol.json").read_bytes())["profiles"]
    build = runpy.run_path(str(BUILD / "check.py"))
    grub = runpy.run_path(str(GRUB / "check.py"))
    config = runpy.run_path(str(BOCHS / "check.py"))["configuration"]
    sparse = runpy.run_path(str(XSAVE / "check.py"))["sparse_media"]
    tools, emulator_tools = bind_tools(args)
    if args.step_iso:
        record = step_control(args, prior, tools, emulator_tools, config)
        args.raw.write_text(json.dumps(record, indent=2, sort_keys=True) + "\n")
        return
    commands, env, tool_record = build["tools"](args.build_tools)
    assert tool_record == recorded["tool_manifest"]
    subjects, linked = {}, {}
    boundary = runpy.run_path(str(HERE / "linked.py"))["linked"]
    with TemporaryDirectory(prefix="rt38-apic-observer-", dir=args.scratch) as directory:
        root = Path(directory)
        source, count = build["checked_source"](args.archive, args.tree, root)
        assert count == prior["source_files"] == 1010
        env["PYTHONPYCACHEPREFIX"] = str(root / "empty-python-cache")
        for name, case in cases.items():
            folder = root / ("build-" + name)
            kernel, artifact = compile_image(recorded["cases"][case], source, folder, commands, env, build)
            expected = prior["states"][name]
            for key in ("configuration_sha256", "header_sha256", "elf_sha256", "elf_size", "linked"):
                assert artifact[key] == expected[key], key
            assert artifact["elf_sha256"] == PROTOCOL["subject"][name]
            work = root / ("media-" + name)
            work.mkdir()
            iso, media = sparse(grub, tools, args, work, kernel)
            assert media == expected["observation"]["media"]
            subjects[name] = (iso, {**media, "iso_sha256": sha(iso.read_bytes())}, artifact)
            iso.chmod(0o400)
            if args.linked_output:
                linked[name] = boundary(kernel)
            if args.iso_output and name == "combined":
                args.iso_output.hardlink_to(iso)
            shutil.rmtree(folder)
        shutil.rmtree(source)
        tasks = [(name, mode, repeat) for repeat in range(PROTOCOL["repeats"])
                 for name, modes in PROTOCOL["modes"].items() for mode in modes]
        with ThreadPoolExecutor(max_workers=PROTOCOL["boot"]["parallel_processes"]) as pool:
            pending = [pool.submit(replay, args, root, name, mode, index, subjects[name], tools, config)
                       for name, mode, index in tasks]
            runs = [future.result() for future in pending]
        assert all(sha(iso.read_bytes()) == media["iso_sha256"] for iso, media, _ in subjects.values())
    if args.linked_output:
        args.linked_output.write_text(json.dumps(linked, indent=2, sort_keys=True) + "\n")
    args.raw.write_text(json.dumps({"protocol_sha256": sha((HERE / "protocol.json").read_bytes()),
                                    "source_files": count, "build_tools": tool_record, "emulator_tools": emulator_tools,
                                    "subjects": {name: value[2] for name, value in subjects.items()},
                                    "runs": runs}, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
