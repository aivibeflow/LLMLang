"""Replay two private MCP loan fixtures under isolated x86 TCG. Never install or publish."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import select
import struct
import subprocess
import time

from check_linux_io_image import CONFIG, IMAGE, REPS, Image, require
import check_linux_loans as loans

BOOT = "3b8cb71caf642d7d254e4fb0ceb4138452dbda98e8fa20263dd6b73dc877bc92"
OFFLINE = "874710c0320ed8e9da58d7ea7cda853f0b61543cbb3ec0bfa9fa9abd8eca7492"
HERE = Path(__file__).resolve().parent


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def compile_init(work, build, prelude):
    def run(*args, **kw):
        subprocess.run(args, cwd=work, check=True, timeout=60, **kw)

    # The two exports come from rlibs with a shared StableCrateId. Retain only
    # the bridge's reachable code and localize its private duplicate symbols.
    rustc = os.environ.get("RUSTC", "rustc")
    exports = ["test_slot_" + role for role in ("get", "set", "location", "close")]
    run(
        rustc,
        "--edition=2021",
        "--crate-type=lib",
        "-Cpanic=abort",
        "--emit=obj",
        "bridge.rs",
        "--extern",
        "slots=libslots.rlib",
        "-o",
        "bridge.o",
    )
    run(
        "ld",
        "-r",
        "--gc-sections",
        *["--undefined=" + s for s in exports],
        "bridge.o",
        "libslots.rlib",
        "-o",
        "all.o",
    )
    run("objcopy", *["--keep-global-symbol=" + s for s in exports], "all.o", "slots.o")
    (work / "guest.rs").write_text(prelude + (HERE / "linux_io_init.rs").read_text())
    run(
        rustc,
        "--edition=2021",
        "-Ctarget-feature=+crt-static",
        "-Crelocation-model=static",
        "-Cpanic=abort",
        "-Copt-level=2",
        "--extern",
        "kernel=libkernel.rlib",
        "-Clink-arg=slots.o",
        "guest.rs",
        "-o",
        "init",
    )
    (work / "spec").write_text(
        "dir /dev 0755 0 0\nnod /dev/null 0666 0 0 c 1 3\ndir /test 0700 0 0\nfile /init init 0755 0 0\n"
    )
    with (work / "initrd").open("wb") as stream:
        run(build / "usr/gen_init_cpio", "-t", "0", "spec", stdout=stream)
    return {
        name: digest(work / name)
        for name in (
            "guest.rs",
            "checked.rs",
            "bridge.rs",
            "plans.json",
            "libkernel.rlib",
            "libslots.rlib",
            "slots.o",
            "init",
            "initrd",
        )
    }


def sample(vm, image, enabled, masked=False):
    # The guest emits a register marker in a userspace pause loop. QMP is
    # private stdio. No chardev, network interface or guest disk is needed.
    deadline = time.monotonic() + 30

    def receive():
        remaining = deadline - time.monotonic()
        require(remaining > 0 and select.select([vm.stdout], [], [], remaining)[0], "monitor timeout")
        line = vm.stdout.readline()
        require(line, "QEMU exited")
        return json.loads(line)

    def request(cmd, **args):
        vm.stdin.write((json.dumps(dict(execute=cmd, arguments=args)) + "\n").encode())
        while True:
            message = receive()
            if "event" not in message:
                require("return" in message, message)
                return message["return"]

    def monitor(cmd):
        return request("human-monitor-command", **{"command-line": cmd})

    def physical(addr, n):
        raw = monitor(f"xp /{n}bx {addr:#x}")
        data = bytes(int(b, 16) for b in re.findall(r"0x([0-9a-f]{2})\b", raw))
        require(len(data) == n, raw)
        return data

    require("QMP" in receive(), "QMP handshake")
    request("qmp_capabilities")
    while True:
        time.sleep(0.1)
        regs = monitor("info registers")
        if "CPL=3" in regs and "R12=4c4c4d4c414e4701" in regs:
            break
    request("stop")
    state = [int(re.search(rf"R{i}=([0-9a-f]+)", regs)[1], 16) for i in (13, 14, 15)]
    require(state == ([0, 0x858458F6, 63] if enabled else [1, 0, 0]), ("guest failure", state))
    # CONFIG_RELOCATABLE=n. Verify the physical address mapping first.
    base = 0xFFFFFFFF80000000
    addr, size = image.span("linux_banner")
    banner = physical(addr - base, size)
    offset = image.offset(addr)
    require(banner == image.data[offset : offset + size], "live kernel banner")

    def unchanged(addr, n):
        pos = image.offset(addr)
        require(physical(addr - base, n) == image.data[pos : pos + n], ("live code", hex(addr)))

    # The loader patches the runtime user ceiling into __access_ok and
    # strncpy_from_user. Read it back rather than using the link-time sentinel.
    ceiling = 0x00007FFFFFFFEFFF
    access = 0xFFFFFFFF810C07D0
    path = image.span("strncpy_from_user")[0]
    for slot in (access + 10, path + 11):
        require(physical(slot - base, 8) == struct.pack("<Q", ceiling), "user address ceiling")
    unchanged(access, 10)
    unchanged(access + 18, 15)
    unchanged(path + 0x23, 0xA9 - 0x23)
    selected = enabled and not masked
    sites = {}
    for name, (ubuf, _) in REPS.items():
        fn = image.span(name)[0]
        site = fn + ubuf
        # cmov bound, UBUF pointer+offset, access check, SMAP pair,
        # and the conditional arithmetic after normal copy or fixup.
        clamp, gap = (0x21, 6) if name == "_copy_to_iter" else (0x73, 9)
        unchanged(fn + clamp, ubuf - gap - clamp)
        require(physical(site - base - gap, 3) == bytes.fromhex("0f 01 cb"), "stac")
        unchanged(site - gap + 3, gap - 3)
        require(physical(site - base + 5, 3) == bytes.fromhex("0f 01 ca"), "clac")
        unchanged(site + 8, 24)
        actual = physical(site - base, 5)
        fallback = struct.pack("<Bi", 0xE8, image.span("rep_movs_alternative")[0] - site - 5)
        require(actual == (bytes.fromhex("f3 a4 0f 1f 00") if selected else fallback), (name, actual.hex()))
        sites[name] = actual.hex()
    return dict(
        user_ceiling=hex(ceiling),
        cpuid_fsrm=enabled,
        clearcpuid=580 if masked else None,
        rep_selected=selected,
        guest_status=state[0],
        statfs=state[1],
        checks=state[2],
        banner=banner.rstrip(b"\0").decode().strip(),
        ubuf=sites,
    )


def boot(args, work, image, enabled, masked=False):
    cpu = "max,+fsrm" if enabled else "max,-fsrm"
    cmd = [
        args.qemu,
        "-L",
        args.firmware,
        "-bios",
        args.bios,
        "-machine",
        "pc-i440fx-10.0,accel=tcg",
        "-cpu",
        cpu,
        "-m",
        "256",
        "-smp",
        "1",
        "-no-reboot",
        "-no-user-config",
        "-nodefaults",
        "-display",
        "none",
        "-nic",
        "none",
        "-qmp",
        "stdio",
        "-kernel",
        args.build / "arch/x86/boot/bzImage",
        "-initrd",
        work / "initrd",
    ]
    if masked:
        # CPUID remains positive and the guest tests still run. Only the
        # independent live-byte check can expose this negative control.
        cmd.extend(["-append", "clearcpuid=580"])
    with subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, bufsize=0) as vm:
        try:
            return sample(vm, image, enabled, masked)
        finally:
            vm.terminate()
            try:
                vm.wait(timeout=5)
            except subprocess.TimeoutExpired:
                vm.kill()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "catalog", "build", "work", "qemu", "firmware", "bios"):
        parser.add_argument(name, type=lambda path: Path(path).resolve())
    args = parser.parse_args()
    require(__debug__, "MCP controls need assertions")
    args.work.mkdir()
    os.environ["LC_ALL"] = "C"
    kernel = args.build / "arch/x86/boot/bzImage"
    require(digest(kernel) == BOOT, "boot image")
    report = subprocess.check_output(["python3", HERE / "check_linux_io_image.py", args.build], timeout=60)
    require(sha256(report).hexdigest() == OFFLINE, "offline inspection")
    image = Image(args.build / "vmlinux")
    query = HERE / "linux_io_bounds.smt2"
    outcomes = subprocess.check_output(["z3", query], timeout=30, text=True).split()
    require(outcomes == "sat unsat sat unsat unsat sat unsat sat".split(), outcomes)
    packet = dict(
        conditional_bounds=dict(query=digest(query), answers=outcomes),
        server=digest(args.server),
        status="PRIVATE_OBSERVATIONS_ONLY",
        admission=False,
        config=CONFIG,
        vmlinux=IMAGE,
        bzImage=BOOT,
        inspection=OFFLINE,
        qemu=digest(args.qemu),
        bios=digest(args.bios),
        firmware=digest(args.firmware / "linuxboot_dma.bin"),
        providers=loans.BASE,
        libc=loans.VERSION,
        stores={},
    )
    with loans.session(args.server, args.work / "author") as c:
        loans.providers(c, args.catalog)
        publication = loans.author(c)
    checkout = loans.io.clean_git_package(args.work, publication)
    for backend in ("file", "sqlite"):
        work = args.work / backend
        loans.file_control(args.server, args.catalog, work, backend)
        prelude = loans.cold_replay(args.server, args.catalog, work, checkout, backend)
        files = compile_init(work, args.build, prelude)
        observations = [boot(args, work, image, enabled) for enabled in (False, True)]
        observations.append(boot(args, work, image, True, masked=True))
        packet["stores"][backend] = dict(files=files, observations=observations)
    a, b = packet["stores"].values()
    require(a["observations"] == b["observations"], "different guest observations")
    for name in ("guest.rs", "checked.rs", "bridge.rs", "plans.json"):
        require(a["files"][name] == b["files"][name], name)
    (args.work / "boot.json").write_text(json.dumps(packet, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
