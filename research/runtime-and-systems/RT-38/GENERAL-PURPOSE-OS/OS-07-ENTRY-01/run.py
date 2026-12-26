"""Build upstream PC99, execute the linked slowpath up to its first callee."""

import json
from pathlib import Path
import runpy
import subprocess
import sys
import tarfile
import time
import zipfile

from inputs import BUILD, CLIENT, digest, identify


def dispatch(image, symbols, args):
    from unicorn import Uc, UC_ARCH_X86, UC_MODE_64
    from unicorn.x86_const import UC_X86_REG_RSP, UC_X86_REG_RDI, UC_X86_REG_RIP

    # Slide the complete text LOAD down by a constant. Only PC-relative
    # transfers and the isolated stack are used before the first call.
    slide = 0xffffffff80000000
    cpu = Uc(UC_ARCH_X86, UC_MODE_64)
    cpu.mem_map(0x800000, 0x20000)
    cpu.mem_write(0x801d6c, image[0x7d6c:0x7d6c+0x14b16])
    cpu.mem_map(0x100000, 4096)
    cpu.reg_write(UC_X86_REG_RSP, 0x100ff8)
    cpu.reg_write(UC_X86_REG_RDI, args[3])
    pc = symbols["slowpath"]
    path = [pc]
    for _ in range(6):
        cpu.emu_start(pc-slide, 0, count=1)
        pc = cpu.reg_read(UC_X86_REG_RIP) + slide
        path.append(pc)
        for name in ("handleSyscall", "handleUnknownSyscall"):
            if pc == symbols[name]:
                return {"pcs": path, "argument": cpu.reg_read(UC_X86_REG_RDI),
                        "callee": name}
    raise ValueError("no dispatch")


def main():
    mode, rev, src, tools, wheel, out = sys.argv[1:]
    if not __debug__ or mode not in ("dev", "registered"):
        raise ValueError("mode")
    src, tools, wheel, out = [Path(p).resolve() for p in (src, tools, wheel, out)]
    cfg, client, baseline, subject = identify(rev, src)
    if wheel.name != client["wheel"] or digest(wheel) != client["wheel_digest"]:
        raise ValueError("wheel")
    out.mkdir()
    start = time.monotonic_ns()
    print(json.dumps(dict(mode=mode, subject=subject)), flush=True)
    with zipfile.ZipFile(wheel) as z:
        z.extractall(out / "pkg")
    library = out / "pkg/unicorn/lib/libunicorn.so.2"
    if digest(library) != client["library_digest"]:
        raise ValueError("library")
    sys.path.insert(0, str(out / "pkg"))
    import unicorn
    if (not Path(unicorn.__file__).is_relative_to(out / "pkg")
            or str(library) not in Path("/proc/self/maps").read_text()):
        raise ValueError("import")
    helper = runpy.run_path(str(BUILD / "check.py"))
    commands, env, versions = helper["tools"](tools)
    for name, spec in baseline["tools"].items():
        if versions[name]["sha256"] != spec["sha256"]:
            raise ValueError(name)
    with tarfile.open(src) as tar:
        tar.extractall(out, filter="data")
    tree = out / ("seL4-" + baseline["upstream_kernel_revision"])
    profile = cfg["profile"]
    build = helper["build"](tree, profile, out, commands, env)
    expected = baseline["profiles"][profile]
    for key in ("elf_sha256", "generated_configuration_sha256", "configuration"):
        if build[key] != expected[key]:
            raise ValueError(key)
    kernel = out / ("build-" + profile) / "kernel.elf"
    image = kernel.read_bytes()
    lines = subprocess.check_output(["/usr/bin/nm", kernel], text=True).splitlines()
    symbols = {v[2]: int(v[0], 16) for line in lines if len(v := line.split()) == 3}
    print(json.dumps(dict(elf=digest(kernel), config=build["generated_configuration_sha256"],
                          tools={k: versions[k]["sha256"] for k in baseline["tools"]})), flush=True)
    cases = [("development", [42, 0, 0, 42, 0])]
    if mode == "registered":
        data = map(json.loads, (CLIENT / "raw/first.jsonl").read_bytes().splitlines())
        row, = [r for r in data if r.get("arm") == "service" and r["specimen"] == cfg["specimen"]]
        cases = [(pc, args) for pc, args, *_ in row["result"]["trace"]]
        cases += [(label, [rax % 2**64, 0, 0, rdx % 2**64, 0])
                  for label, rax, rdx in cfg["controls"]]
    for label, args in cases:
        print(json.dumps(dict(site=label, registers=args, **dispatch(image, symbols, args))), flush=True)
    print(json.dumps(dict(elapsed_ns=time.monotonic_ns()-start)), flush=True)


if __name__ == "__main__":
    main()
