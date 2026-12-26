"""Capture ordinary PAT initialization for the exact stock PC99 subjects."""

import argparse
from hashlib import sha1, sha256
import json
from pathlib import Path
import re
import runpy
from shlex import join
import subprocess
import tarfile
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
RT = HERE.parent
ROOT = HERE.parents[3]
PLAN = json.loads((HERE / "protocol.json").read_bytes())
BOOT = RT / "SEL4-X64-BOCHS-BOOT-01"
MEDIA = RT / "SEL4-X64-BOOT-QUALIFICATION-01"
XSAVE = RT / "SEL4-X64-XSAVE-BOOT-01"
ELF = RT / "PC99-M1-TRANSITION-CENSUS-01/elf.py"
SOURCE = ("src/arch/x86/kernel/vspace.c", "include/arch/x86/arch/machine/pat.h",
          "include/arch/x86/arch/object/structures.bf", "src/arch/x86/kernel/boot.c")


def sha(data):
    return sha256(data).hexdigest()


def source(archive, tree_file):
    tree = json.loads(tree_file.read_bytes())
    assert tree["sha"] == PLAN["upstream"] and not tree["truncated"]
    entries = {row["path"]: row["sha"] for row in tree["tree"] if row["path"] in SOURCE}
    assert set(entries) == set(SOURCE)
    files, text = {}, {}
    with tarfile.open(archive, "r|gz") as package:
        for member in package:
            _, _, name = member.name.partition("/")
            if name not in entries:
                continue
            data = package.extractfile(member).read()
            assert sha1(f"blob {len(data)}\0".encode() + data).hexdigest() == entries[name]
            files[name] = {"git_blob": entries[name], "sha256": sha(data)}
            text[name] = data.decode()
    assert all(name in text for name in SOURCE)
    initializer = text[SOURCE[0]].split("BOOT_CODE bool_t init_pat_msr(void)", 1)[1].split("\n}", 1)[0]
    assert "x86_cpuid_edx(0x1, 0x0) & BIT(16)" in initializer
    assert "return false;" in initializer and "return true;" in initializer
    assert initializer.count("IA32_PAT_MSR") == 3
    assert "pat_msr.words[0] = x86_rdmsr_low(IA32_PAT_MSR);" in initializer
    assert "pat_msr.words[1] = x86_rdmsr_high(IA32_PAT_MSR);" in initializer
    assert "x86_wrmsr(IA32_PAT_MSR," in initializer and "if (!init_pat_msr())" in text[SOURCE[3]]
    constants = dict(re.findall(r"#define (IA32_PAT_\w+)\s+(0x[0-9a-f]+)", text[SOURCE[1]]))
    settings = re.findall(r"x86_pat_msr_set_pa([0-7])\(pat_msr, (IA32_PAT_\w+)\)", initializer)
    pat = text[SOURCE[2]].split("block x86_pat_msr {", 1)[1].split("}", 1)[0]
    layout = [line.split() for line in pat.splitlines() if line.strip()]
    assert layout == [entry for slot in range(7, -1, -1) for entry in
                      (["padding", "5"], ["field", f"pa{slot}", "3"])]
    return {"files": files, "msr": int(constants["IA32_PAT_MSR"], 16), "cpuid_bit": 16,
            "field_width": 3, "field_interval": 8,
            "settings": {slot: {"name": mode, "value": int(constants[mode], 16)} for slot, mode in settings}}


def linked(path, data, elf):
    routine = list(elf["disassemble"](path, ["--disassemble=init_pat_msr"]))
    caller = list(elf["disassemble"](path, ["--disassemble=init_cpu"]))
    call_index, = [index for index, row in enumerate(caller) if row[3].endswith("<init_pat_msr>")]
    load = elf["loads"](data)

    def pinned(instruction):
        section, address, opcode, asm = instruction
        physical, actual = elf["mapped"](data, load, address, len(opcode))
        assert section == ".boot" and actual == opcode
        return {"pc": address, "physical": physical, "bytes": opcode.hex(), "assembly": asm}

    rows = [pinned(instruction) for instruction in routine]
    call = pinned(caller[call_index])
    caller_return = pinned(caller[call_index + 1])
    assert call["bytes"].startswith("e8") and caller_return["bytes"] == "4885c0"
    assert caller_return["pc"] + int.from_bytes(bytes.fromhex(call["bytes"])[1:], "little", signed=True) == rows[0]["pc"]
    reads = [index for index, row in enumerate(rows) if row["bytes"] == "0f32"]
    assert len(reads) == 2 and reads[1] - reads[0] == 2
    wp, = [index for index, row in enumerate(rows) if row["bytes"] == "0f30"]
    cpuid, = [index for index, row in enumerate(rows) if row["bytes"] == "0fa2"]
    branch = rows[cpuid + 2]
    assert branch["bytes"].startswith("74")
    target = branch["pc"] + 2 + int.from_bytes(bytes.fromhex(branch["bytes"])[1:], "little", signed=True)
    refusal, = [row for row in rows if row["pc"] == target]
    return {"routine": rows, "caller_call": call, "caller_return": caller_return,
            "sites": {"cpuid": rows[cpuid], "cpuid-next": rows[cpuid + 1], "branch": branch,
                      "present": rows[cpuid + 3], "absent": refusal, "low": rows[reads[0]],
                      "low-next": rows[reads[0] + 1], "high": rows[reads[1]], "high-next": rows[reads[1] + 1],
                      "write": rows[wp], "write-next": rows[wp + 1]}}


def observe(args, bochs, tools, root, iso, view, present):
    config = bochs["configuration"](tools["bios"], tools["vga"], iso, root)
    if not present:
        config = config.replace("reset_on_triple_fault=0\n", 'reset_on_triple_fault=0, exclude_features="pat"\n')
    cfg, rc = root / "observer.bochsrc", root / "observer.rc"
    cfg.write_text(config)
    sites = view["sites"]
    steps = [f"lbreak {sites[name]['pc']:#x}" for name in ("cpuid", "branch", "low", "high", "write")]
    steps.extend([f"lbreak {view['caller_return']['pc']:#x}", f"lbreak {bochs['PROBE']:#x}"])
    snapshot = ["r", "sreg"]
    pat = 'show "cpu0.MSR.pat"'

    def pair(before=(), after=()):
        steps.extend(["c", *snapshot, *before, "step 1", *snapshot, *after])

    pair()
    pair()
    if present:
        pair(before=(pat,))
        pair()
        pair(after=(pat,))
    steps.extend(["c", *snapshot])
    if present:
        steps.extend(["c", *snapshot, pat])
    steps.append("q")
    rc.write_text("\n".join(steps) + "\n")
    env = {"LC_ALL": "C", "TZ": "UTC", "TERM": "xterm", "PATH": "/usr/bin:/bin",
           "BXSHARE": str(args.bochs_tools / "usr/share/bochs"),
           "LTDL_LIBRARY_PATH": str(args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins")}
    exe = [str(tools["emulator"]), "-q", "-f", str(cfg), "-debugger", "-rc", str(rc)]
    process = subprocess.run([tools["pty"], "-q", "-e", "-f", "-c", join(exe), "/dev/null"],
                             cwd=root, env=env, text=True, capture_output=True, timeout=65, input="")
    assert not process.stderr, process.stderr
    start = process.stdout.find("(0) Breakpoint 1,")
    if process.returncode or start < 0:
        tail = re.sub(re.escape(str(root)), "<run>", process.stdout).splitlines()[-45:]
        return {"status": "run-failed" if start >= 0 else "unavailable", "exit": process.returncode,
                "diagnostic": tail}
    output = re.sub(r"(?m)^Next at t=\d+$", "Next at t=<tick>", process.stdout[start:])
    return {"status": "observed", "trace": output.splitlines()}


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    for name in ("archive", "tree", "images", "grub_tools", "bochs_tools", "scratch"):
        cli.add_argument(name, type=lambda path: Path(path).resolve(strict=True))
    cli.add_argument("raw", type=Path)
    args = cli.parse_args()
    helper, grub, bochs, elf = (runpy.run_path(str(path)) for path in
                               (XSAVE / "check.py", MEDIA / "check.py", BOOT / "check.py", ELF))
    paths = [XSAVE / "check.py", MEDIA / "check.py", BOOT / "check.py", BOOT / "evidence.json", ELF]
    paths.extend(MEDIA / item for item in ("early.cfg", "probe.S", "probe.ld"))
    identities = {}
    for path in paths:
        data = path.read_bytes()
        assert subprocess.check_output(["git", "show", f"{PLAN['base']}:{path.relative_to(ROOT)}"], cwd=ROOT) == data
        identities[str(path.relative_to(ROOT))] = sha(data)
    previous = json.loads((BOOT / "evidence.json").read_bytes())
    tools = {key: args.grub_tools / "usr/bin" / key for key in ("grub-mkimage", "genisoimage", "isoinfo")}
    tools.update({key: Path("/usr/bin") / key for key in ("as", "ld", "objdump")})
    tools.update(emulator=args.bochs_tools / "usr/bin/bochs-bin", pty=Path("/usr/bin/script"),
                 bios=args.bochs_tools / "usr/share/bochs/BIOS-bochs-latest",
                 vga=args.bochs_tools / "usr/share/vgabios/vgabios.bin")
    tool_hashes = {path.name: sha(path.read_bytes()) for path in tools.values()}
    for path in (args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins").glob("libbx_*.so.0.0.0"):
        tool_hashes[path.name] = sha(path.read_bytes())
    assert all(previous["tool_artifacts"][key] == digest for key, digest in tool_hashes.items() if key != "objdump")
    static = source(args.archive, args.tree)
    result = {}
    for name, (path, data, _) in elf["profiles"](args.images).items():
        view = linked(path, data, elf)
        with TemporaryDirectory(dir=args.scratch, prefix="rt38-pat-boot-") as directory:
            root = Path(directory)
            iso, media = helper["sparse_media"](grub, tools, args, root, path)
            assert media == previous["results"][name]["media"]
            observations = {}
            for present, label in ((True, "baseline"), (False, "pat-absent")):
                child = root / label
                child.mkdir()
                observations[label] = observe(args, bochs, tools, child, iso, view, present)
            result[name] = {"linked": view, "media": media, "observations": observations}
    args.raw.write_text(json.dumps({
        "protocol_sha256": sha((HERE / "protocol.json").read_bytes()), "inputs": identities,
        "tool_hashes": tool_hashes, "source": static, "profiles": result,
    }, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
