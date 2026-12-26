"""Replay 0008 in an isolated comparison guest. Never issues a provider contract."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import select
import shutil
import subprocess
import time

import check_syscall_examples as examples
from mcp_e2e import server, shutdown_suite_daemons

HERE = Path(__file__).resolve().parent
DRAFT = examples.DRAFT
EXAMPLE = "0008-syscall-tcp-echo"
REPORT = DRAFT / "reports/implementation-080-loopback.json"
MATRIX = DRAFT / "reports/implementation-080-entry-matrix.json"
KERNEL = "build/arch/x86/boot/bzImage"
TABLE = "src/arch/x86/entry/syscalls/syscall_64.tbl"
GENERATED = "build/arch/x86/include/generated/asm/syscalls_64.h"
ROLES = {41: "socket", 42: "connect", 43: "accept", 49: "bind", 50: "listen", 51: "getsockname"}
ARCHIVE = {
    "packages/builtin": "d0526cf34cc93eb289651b5201d37f7a698bf0cbbdc7f10014e7a1631d66ca1f",
    "packages/syscalls": "01727a36a17aa09cb464d3bcbc3f294534c9966636f925fd4c6d581420c01661",
    "packages/linux_net": "37654dceab560e876a953535504724b86b1088989388a3893c2811d2f17ae38b",
    "examples/" + EXAMPLE: "e721e62b0fdea4772b6703d6b5ffa3883dddd5199883aab859037a73e5ae50c8",
}


def digest(path):
    with Path(path).open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def require(ok, label):
    if not ok:
        raise ValueError(label)


def profile(root, archive):
    files = [
        TABLE,
        GENERATED,
        "src/arch/x86/entry/syscall_64.c",
        "src/net/socket.c",
        "src/net/ipv4/af_inet.c",
        "src/net/ipv4/tcp.c",
        "src/net/ipv4/devinet.c",
        "src/drivers/net/loopback.c",
        "src/include/uapi/linux/in.h",
        "build/.config",
        "build/usr/gen_init_cpio",
        "build/net/socket.o",
        "build/net/ipv4/af_inet.o",
        "build/drivers/net/loopback.o",
        "build/vmlinux",
        KERNEL,
    ]
    config = (root / "build/.config").read_text().splitlines()
    for key in "X86_64 NET INET SERIAL_8250_CONSOLE BLK_DEV_INITRD BINFMT_ELF".split():
        require(f"CONFIG_{key}=y" in config, key)
    for key in "IPV6 NETDEVICES MODULES SMP".split():
        require(f"# CONFIG_{key} is not set" in config, key)
    tools = "gcc as ld ar nm objcopy objdump make flex bison m4 bc xz gzip tar".split()
    toolchain = {t: digest(shutil.which(t)) for t in tools}
    for name in ["cc1", "libc.a", "libgcc.a"]:
        toolchain[name] = digest(
            subprocess.check_output(
                ["gcc", ("-print-prog-name=" if name == "cc1" else "-print-file-name=") + name], text=True
            ).strip()
        )
    return dict(
        profile="llmlang-loopback-v1",
        commit="adc218676eef25575469234709c2d87185ca223a",
        source_archive=digest(archive),
        files={p: digest(root / p) for p in files},
        tools=toolchain,
        recipe=digest(HERE / "build_linux_loopback.sh"),
        guest=digest(HERE / "linux_loopback_init.c"),
        matrix=digest(MATRIX),
        program=digest(DRAFT / "examples" / EXAMPLE / "functions.json"),
    )


def handlers(root):
    table = [line.split() for line in (root / TABLE).read_text().splitlines()]
    generated = (root / GENERATED).read_text().splitlines()
    kernel = root / "build/vmlinux"
    symbols = subprocess.check_output(["nm", "-S", "--defined-only", kernel], text=True)
    dispatch = subprocess.check_output(["objdump", "-d", "--disassemble=x64_sys_call", kernel], text=True)
    edges = json.loads(MATRIX.read_text())[EXAMPLE]["edges"]
    result = {}
    for nr, name in ROLES.items():
        role = "syscalls." + name
        symbol = "__x64_sys_" + name
        require([str(nr), "common", name, "sys_" + name] in table, role)
        require(f"__SYSCALL({nr}, sys_{name})" in generated, role)
        ((address, size),) = re.findall(rf"^([0-9a-f]+) ([0-9a-f]+) T {symbol}$", symbols, re.M)
        require(int(size, 16) > 8 and re.search(rf"jmp\s+{address} <{symbol}>", dispatch), symbol)
        edge = edges[role]
        require("missing_role" in edge and "selected" not in edge, role)
        result[role] = dict(number=nr, address=address, size=int(size, 16), archive_impl=edge["archive_impl"])
    return result


def current(binary, work, store):
    with examples.session(binary, work, store) as c:
        tables = {}
        for name, pin in {**examples.group.raw.BASE, "linux_net": examples.VERSIONS["linux_net"]}.items():
            base = examples.ROOT if name == "linux_net" else examples.BASE
            result = c.call("import_package", dict(path=str(base / name)))
            require(result["version_hash"] == pin, name)
            tables[name] = examples.package_tables(c, name)
        refusal = examples.blocked(c, tables, only="0008")
        # The archived report predates the structural diagnostic. Preserve
        # its raw provider identities, and check the entire current refusal
        # against the paired File/SQLite receipt, including missing roles.
        historical = json.loads(MATRIX.read_text())[EXAMPLE]
        entry = refusal[EXAMPLE]
        require(entry["imports"] == historical["imports"] and
                entry["implementation"] == historical["implementation"], "changed archived inputs")
        require(entry["edges"].keys() == historical["edges"].keys(), "changed archived roles")
        for role, edge in historical["edges"].items():
            actual = entry["edges"][role]
            require(actual["archive_impl"] == edge["archive_impl"], role)
            if "selected" in edge:
                require(actual == edge, role)
            else:
                require("missing_role" in actual, role)
        receipt = DRAFT / "reports/implementation-074-application-frames.json"
        require(entry == json.loads(receipt.read_text())["matrix"][EXAMPLE], "changed current entry evidence")


def build_archive(binary, work, store):
    with server(binary, work / "archive", state_store=store, timeout=240) as c:
        for path, snapshot in ARCHIVE.items():
            record = c.call("import_package", dict(path=str(DRAFT / path)))
            require(record["snapshot_id"] == snapshot and record["verification_status"] == "unchecked", path)
        for level in (0, 3):
            request = dict(snapshot_id=ARCHIVE["examples/" + EXAMPLE], target="linux-x86_64")
            result = c.call("build_package", dict(**request, optimize=bool(level)))
            require(
                all(result[k] == v for k, v in request.items())
                and result["verification_status"] == "unchecked",
                "archive build",
            )
            shutil.copyfile(result["artifact"], work / f"tcp{level}")


def initrd(root, work):
    names = ["init", "tcp0", "tcp3"]
    spec = "dir /dev 755 0 0\nnod /dev/console 600 0 0 c 5 1\n"
    for name in names:
        os.utime(work / name, (1731801600,) * 2)
        spec += f"file /{name} {name} 755 0 0\n"
    (work / "spec").write_text(spec)
    with (work / "initrd").open("wb") as out:
        subprocess.run(
            [root / "build/usr/gen_init_cpio", "-t", "1731801600", "spec"], cwd=work, stdout=out, check=True
        )
    return {name: digest(work / name) for name in names + ["spec", "initrd"]}


def platform_inputs(args):
    return {
        name: digest(path)
        for name, path in {
            "qemu": args.qemu,
            "bios": args.bios,
            "linuxboot_dma": args.roms / "linuxboot_dma.bin",
            "linuxboot": args.roms / "linuxboot.bin",
            "init": args.work / "init",
        }.items()
    }


def boot(args):
    cmd = [
        args.qemu,
        "-L",
        args.roms,
        "-bios",
        args.bios,
        "-machine",
        "pc-i440fx-10.0,accel=tcg",
        "-cpu",
        "max,+fsrm",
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
        "-serial",
        "stdio",
        "-kernel",
        args.root / KERNEL,
        "-initrd",
        args.work / "initrd",
        "-append",
        "console=ttyS0,115200n8 panic=1 -- llmlang-loopback-v1",
    ]
    env = os.environ.copy()
    if args.libs:
        env["LD_LIBRARY_PATH"] = str(args.libs)
    deadline = time.monotonic() + 45
    data = bytearray()
    with subprocess.Popen(
        cmd, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, env=env
    ) as vm:
        try:
            while time.monotonic() < deadline and len(data) < 1024 * 1024:
                if not select.select([vm.stdout], [], [], 1)[0]:
                    continue
                block = os.read(vm.stdout.fileno(), 8192)
                if not block:
                    break
                data.extend(block)
                if re.search(rb"LLM (DONE|FAIL[^\n]*)\r?\n", data):
                    break
        finally:
            vm.terminate()
            try:
                vm.wait(3)
            except subprocess.TimeoutExpired:
                vm.kill()
            (args.work / "serial.log").write_bytes(data)
    lines = data.decode(errors="replace").splitlines()
    require(lines and lines[0].startswith("Linux version 6.12.0 (llmlang@loopback)"), "kernel banner")
    return [line for line in lines if line.startswith("LLM ")]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("root", "archive", "work", "server", "qemu", "bios", "roms", "libs"):
        parser.add_argument("--" + key, type=lambda s: Path(s).resolve(), required=key in ("root", "archive"))
    parser.add_argument("--store", choices=["file", "sqlite"])
    args = parser.parse_args()
    require(__debug__, "run without -O to enable MCP checks")
    expected = json.loads(REPORT.read_text())
    inputs = profile(args.root, args.archive)
    for key, value in inputs.items():
        require(value == expected["inputs"][key], "changed " + key)
    require(handlers(args.root) == expected["handlers"], "changed socket handlers")
    print("loopback-v1 pinned inputs and six dispatch targets match", flush=True)
    if not args.work:
        require(
            not any([args.store, args.server, args.qemu, args.bios, args.roms, args.libs]), "missing --work"
        )
        return
    require(
        all([args.store, args.server, args.qemu, args.bios, args.roms]),
        "supply store, server, qemu, bios, roms",
    )
    args.work.mkdir()
    subprocess.run(
        [
            "gcc",
            "-std=c11",
            "-Wall",
            "-Wextra",
            "-Werror",
            "-O2",
            "-static",
            "-s",
            "-Wl,--build-id=none",
            "-o",
            args.work / "init",
            HERE / "linux_loopback_init.c",
        ],
        check=True,
    )
    require(platform_inputs(args) == expected["platform"], "changed guest or emulator")
    current(args.server, args.work / "current", args.store)
    try:
        build_archive(args.server, args.work, args.store)
    finally:
        shutdown_suite_daemons()
    artifacts = initrd(args.root, args.work)
    lines = boot(args)
    require(lines == expected["observations"], "unexpected guest result, see serial.log")
    receipt = dict(
        profile=digest(REPORT),
        store=args.store,
        server=digest(args.server),
        packages=ARCHIVE,
        target="linux-x86_64",
        verification_status="unchecked",
        artifacts=artifacts,
        observations=lines,
    )
    (args.work / "receipt.json").write_text(json.dumps(receipt, sort_keys=True, indent=2) + "\n")
    print(args.store, "entry refused, 12 archived guest runs matched")


if __name__ == "__main__":
    main()
