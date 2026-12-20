"""Capture ordinary self-authorized SetPriority branch, store, and API results."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import runpy
from shlex import join, split
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
RT = HERE.parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
OLD = RT / "PC99-TWO-READY-QUEUE-01"
BUILD = RT / "SEL4-X64-BUILD-SCOPE-01"
BOOT = RT / "SEL4-X64-BOCHS-BOOT-01"

def sha(data):
    """Identify stable experimental inputs and bytes."""
    return sha256(data).hexdigest()


def source_scope(src, tree):
    """Check the already verified source revision and identify the exact predicate and effect."""
    from hashlib import sha1
    pins = PLAN["source_blobs"]
    assert {row["path"]: row["sha"] for row in tree["tree"] if row["path"] in pins} == pins
    inputs = {}
    for name, digest in pins.items():
        path = src / name
        blob = str(path.readlink()).encode() if path.is_symlink() else path.read_bytes()
        assert sha1(f"blob {len(blob)}\0".encode() + blob).hexdigest() == digest
        inputs[name] = blob.decode()
    tcb = inputs["src/object/tcb.c"]
    assert all(term in tcb for term in ("if (prio > mcp)", "rangeErrorMin = seL4_MinPrio",
               "rangeErrorMax = mcp", "checkPrio(newPrio, authTCB)", "thread_control_update_priority"))
    thread = inputs["src/kernel/thread.c"]
    assert "tptr->tcbPriority = prio;" in thread and "tcbSchedDequeue(tptr);" in thread
    assert inputs["libsel4/include/interfaces/sel4.xml"] == "object-api.xml"
    assert 'id="TCBSetPriority"' in inputs["libsel4/include/interfaces/object-api.xml"]


def sites(path, data, elf):
    """Cross-check the exact non-MCS inline comparison, branch and store instructions."""
    rows = list(elf["disassemble"](path, ["--disassemble=decodeSetPriority"]))
    assembly = [row[3] for row in rows]
    compare, = [i for i, text in enumerate(assembly) if re.fullmatch(r"cmp\s+rax,rbp", text)]
    store, = [i for i, text in enumerate(assembly) if re.fullmatch(r"mov\s+QWORD PTR \[rbx\+0x358\],rbp", text)]
    mcp, = [i for i, text in enumerate(assembly) if re.fullmatch(r"mov\s+rax,QWORD PTR \[rdx\+0x350\]", text)]
    assert mcp < compare < store and assembly[compare + 1].startswith("jb ")
    sections = elf["loads"](data)
    result = {}
    for key, i in (("compare", compare), ("branch", compare + 1), ("accepted", compare + 2),
                   ("store", store), ("stored", store + 1), ("mcp", mcp)):
        section, address, opcode, asm = rows[i]
        physical, actual = elf["mapped"](data, sections, address, len(opcode))
        assert section == ".text" and actual == opcode
        result[key] = {"virtual": address, "physical": physical, "bytes": opcode.hex(), "assembly": asm}
    branch = rows[compare + 1]
    target = branch[1] + len(branch[2]) + int.from_bytes(branch[2][2:], "little", signed=True)
    assert branch[2][:2] == b"\x0f\x82" and target == int(branch[3].split()[1], 16)
    result["rejected"] = target
    result["priority_offset"] = 0x358
    result["mcp_offset"] = 0x350
    return result


def fixture(root, source, build, helper):
    """Build a benign task using the exact generated public API headers."""
    row, = [item for item in json.loads((build / "compile_commands.json").read_bytes())
            if item["file"].endswith("/libsel4/src/sel4_bootinfo.c")]
    includes = [arg for arg in split(row["command"]) if arg.startswith("-I")]
    compiler = ["/usr/bin/gcc", "-std=gnu11", "-Os", "-mno-sse", "-mno-red-zone", "-ffreestanding",
                "-fno-builtin", "-fno-pic", "-fno-pie", "-fno-stack-protector", "-fno-asynchronous-unwind-tables",
                "-Werror", *includes, f"-ffile-prefix-map={source}=/sel4",
                f"-ffile-prefix-map={root}=/build", f"-ffile-prefix-map={HERE}=/fixture"]
    for filename, output in ((HERE / "probe.c", "probe.o"), (row["file"], "bootinfo.o")):
        helper["execute"]([*compiler, "-c", filename, "-o", output], root)
    helper["execute"](["/usr/bin/as", "--64", HERE / "probe.S", "-o", "entry.o"], root)
    file = root / "probe.elf"
    helper["execute"](["/usr/bin/ld", "-m", "elf_x86_64", "-z", "max-page-size=0x1000", "--build-id=none",
                       "-T", OLD / "probe.ld", "-o", file, "entry.o", "probe.o", "bootinfo.o"], root)
    return file


def observe(args, tools, root, iso, linked, user, config):
    """Read the exact kernel branch/store path and the unprivileged reply after each request."""
    rc, cfg = root / "observer.rc", root / "pc99.bochsrc"
    cfg.write_text(config(tools["bios"], tools["vga"], iso, root))
    cmd = [f"lbreak {linked['compare']['virtual']:#x}", f"lbreak {linked['store']['virtual']:#x}",
           f"lbreak {user:#x}"]
    report = ("r", "sreg")
    for request in PLAN["workload"]["requests"]:
        cmd.extend(("c", *report, f'writemem "before-{request}.bin" rcx+0x350 0x10',
                    "step 1", *report, "step 1", *report))
        if request < 256:
            cmd.extend(("c", *report, "step 1", *report, f'writemem "after-{request}.bin" rbx+0x350 0x10'))
        cmd.extend(("c", *report))
    rc.write_text("\n".join((*cmd, "q", "")))
    env = {"LC_ALL": "C", "TZ": "UTC", "TERM": "xterm", "PATH": "/usr/bin:/bin",
           "BXSHARE": str(args.bochs_tools / "usr/share/bochs"),
           "LTDL_LIBRARY_PATH": str(args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins")}
    invocation = [str(tools["emulator"]), "-q", "-f", str(cfg), "-debugger", "-rc", str(rc)]
    process = subprocess.run([tools["pty"], "-q", "-e", "-f", "-c", join(invocation), "/dev/null"], cwd=root,
                             env=env, input="", text=True, capture_output=True, timeout=95)
    assert process.returncode == 0 and not process.stderr, (process.stderr, process.stdout[-3000:])
    trace = process.stdout[process.stdout.index("(0) Breakpoint 1,"):]
    trace = re.sub(r"(?m)^Next at t=\d+$", "Next at t=<tick>", trace)
    return {"trace": trace.splitlines(), "memory": {p.stem: p.read_bytes().hex() for p in root.glob("*.bin")}}


def main():
    """Run the same generated-ABI fixture on two unchanged released kernels."""
    cli = argparse.ArgumentParser(description=__doc__)
    for name in ("archive", "tree", "build_tools", "images", "grub_tools", "bochs_tools"):
        cli.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    cli.add_argument("--raw", type=Path, required=True)
    args = cli.parse_args()
    assert all(sha((RT / path).read_bytes()) == digest for path, digest in PLAN["inputs"].items())
    boot, kernel, helper, elf = [runpy.run_path(str(path)) for path in (
        BOOT / "check.py", BUILD / "check.py", OLD / "check.py", RT / "PC99-M1-TRANSITION-CENSUS-01/elf.py")]
    commands, env, versions = kernel["tools"](args.build_tools)
    prior = json.loads((BUILD / "evidence.json").read_bytes())
    assert prior["tools"] == versions
    pinned = json.loads((RT / "SEL4-X64-XSAVE-BOOT-01/default-configuration.json").read_bytes())
    tools = {name: args.grub_tools / "usr/bin" / name for name in ("grub-mkimage", "genisoimage", "isoinfo")}
    tools.update(emulator=args.bochs_tools / "usr/bin/bochs-bin", pty=Path("/usr/bin/script"),
                 bios=args.bochs_tools / "usr/share/bochs/BIOS-bochs-latest",
                 vga=args.bochs_tools / "usr/share/vgabios/vgabios.bin")
    identities = {file.name: sha(file.read_bytes()) for file in tools.values()}
    previously = json.loads((BOOT / "evidence.json").read_bytes())["tool_artifacts"]
    assert all(previously[name] == digest for name, digest in identities.items())
    out = {}
    with TemporaryDirectory(prefix="rt38-self-priority-") as directory:
        root = Path(directory)
        src, count = kernel["checked_source"](args.archive, args.tree, root)
        assert count == 1010
        source_scope(src, json.loads(args.tree.read_bytes()))
        work = root / "fixture"
        work.mkdir()
        build, config = helper["configurations"](work, src, commands, env, 50, pinned)
        assert config["MAX_NUM_BOOTINFO_UNTYPED_CAPS"] == "50"
        probe = fixture(work, src, build, helper)
        symbols = subprocess.check_output(["/usr/bin/nm", probe], text=True)
        user = int(re.search(r"(?m)^([a-f0-9]+) T report_priority$", symbols)[1], 16)
        for name, (path, data, expected) in elf["profiles"](args.images).items():
            scratch = root / name
            scratch.mkdir()
            linked = sites(path, data, elf)
            iso, media = helper["media"](scratch, args, tools, path, probe)
            assert media["kernel"] == expected["elf_sha256"]
            out[name] = {"media": media, "sites": linked, "user_report": user,
                         **observe(args, tools, scratch, iso, linked, user, boot["configuration"])}
    args.raw.write_text(json.dumps({"protocol_sha256": sha((HERE / "protocol.json").read_bytes()),
                                    "build_tools": versions, "emulator_tools": identities,
                                    "fixture_sha256": sha((HERE / "probe.c").read_bytes()),
                                    "profiles": out}, indent=2, sort_keys=True) + "\n")

if __name__ == "__main__":
    main()
