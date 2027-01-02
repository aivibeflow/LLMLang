"""Compile a freestanding seL4 root task and read its receipts through Bochs."""

from pathlib import Path
import json
import runpy
import shlex
import subprocess
import sys
from types import SimpleNamespace

from prepare import RT, PAIR, BOOT, BUILD, HERE, digest, load

pair = runpy.run_path(str(PAIR / "check.py"))
execute = pair["execute"]


def compile_guest(work, out, cycles):
    build = work / "build"
    row, = [r for r in load(build / "compile_commands.json")
            if r["file"].endswith("/libsel4/src/sel4_bootinfo.c")]
    includes = [arg for arg in shlex.split(row["command"]) if arg.startswith("-I")]
    flags = ["/usr/bin/gcc", "-std=gnu11", "-Os", "-mno-sse", "-mno-red-zone", "-ffreestanding",
             "-fno-builtin", "-fno-pic", "-fno-pie", "-fno-stack-protector",
             "-fno-asynchronous-unwind-tables", "-Werror", *includes,
             f"-ffile-prefix-map={work}=/build", f"-ffile-prefix-map={HERE}=/fixture",
             f"-DCYCLES={cycles}"]
    for src, obj in [(HERE / "allocator.c", "allocator.o"), (row["file"], "bootinfo.o")]:
        execute([*flags, "-c", src, "-o", obj], out)
    execute(["/usr/bin/as", "--64", HERE / "start.S", "-o", "start.o"], out)
    image = out / "root.elf"
    execute(["/usr/bin/ld", "-m", "elf_x86_64", "-z", "max-page-size=0x1000", "--build-id=none",
             "-T", PAIR / "probe.ld", "-o", image, "start.o", "allocator.o", "bootinfo.o"], out)
    assert not execute(["/usr/bin/nm", "-u", image], out)
    return image


def boot(work, tools, out, cycles, rev):
    image = compile_guest(work, out, cycles)
    pins = load(HERE / "fixture.json")
    assert digest(image) == pins["dev" if cycles == 2 else "registered"]
    assert digest(work / "build/gen_config/kernel/gen_config.json") == pins["config"]
    kernel = work / "build/kernel.elf"
    prior = load(PAIR / "raw-observation.json")
    assert digest(kernel) == prior["runs"]["capacity128-yield"]["sha256"]["kernel"]
    assert load(work / "build/gen_config/kernel/gen_config.json") == prior["configs"]["128"]
    artifacts = load(BOOT / "evidence.json")["tool_artifacts"]
    plugins = tools / "usr/lib/x86_64-linux-gnu/bochs/plugins"
    paths = [*(tools / "usr/bin" / n for n in ("grub-mkimage", "genisoimage", "isoinfo", "bochs-bin")),
             tools / "usr/share/bochs/BIOS-bochs-latest", tools / "usr/share/vgabios/vgabios.bin",
             *sorted(plugins.glob("*.so.0.0.0")), Path("/usr/bin/script"), Path("/usr/bin/as")]
    bins = {p.name: p for p in paths}
    for name, p in bins.items():
        assert digest(p) == artifacts[name], name
    iso, hashes = pair["media"](out, SimpleNamespace(grub_tools=tools), bins, kernel, image)
    make_config = runpy.run_path(str(BOOT / "check.py"))["configuration"]
    cfg = out / "pc99.cfg"
    cfg.write_text(make_config(bins["BIOS-bochs-latest"], bins["vgabios.bin"], iso, out))
    nm = execute(["/usr/bin/nm", image], out).decode().splitlines()
    sym = {t[2]: int(t[0], 16) for line in nm if len(t := line.split()) == 3}
    rc = out / "observe.rc"
    rc.write_text(f"""lbreak {sym['_start']:#x}
lbreak {sym['stopped']:#x}
c
r
sreg
writemem "boot.bin" rdi 0x1000
delete 1
c
r
sreg
writemem "state.bin" {sym['state']:#x} 0x40
writemem "rows.bin" {sym['records']:#x} {10000*488:#x}
q
""")
    receipt = dict(revision=rev, cycles=cycles, media=hashes, config=digest(cfg),
                   script=digest(rc), tools={k: digest(v) for k, v in bins.items()})
    (out / "identity.json").write_text(json.dumps(receipt, indent=2))
    launch = [str(bins["bochs-bin"]), "-q", "-f", str(cfg), "-debugger", "-rc", str(rc)]
    env = pair["ENV"] | {"TERM": "xterm", "BXSHARE": str(tools / "usr/share/bochs"),
                         "LTDL_LIBRARY_PATH": str(plugins)}
    with (out / "debug.log").open("wb") as log:
        subprocess.run([bins["script"], "-q", "-e", "-f", "-c", shlex.join(launch), "/dev/null"],
                       cwd=out, env=env, input=b"", stdout=log, check=True)


if __name__ == "__main__":
    mode, revision, work, tools, result = sys.argv[1:]
    if not __debug__ or mode not in ("dev", "registered"):
        raise ValueError("invalid invocation")
    if mode == "registered":
        assert execute(["git", "rev-parse", "HEAD"], HERE).decode().strip() == revision
        assert not execute(["git", "status", "--porcelain"], HERE)
        base = load(HERE / "fixture.json")["base"]
        for rel in ("PC99-TWO-READY-QUEUE-01", "SEL4-X64-BUILD-SCOPE-01",
                    "SEL4-X64-BOOT-QUALIFICATION-01", "SEL4-X64-BOCHS-BOOT-01",
                    "SEL4-X64-XSAVE-BOOT-01/default-configuration.json"):
            assert not execute(["git", "diff", "--name-only", base, revision, "--", rel], RT)
    out = Path(result).resolve()
    out.mkdir()
    boot(Path(work).resolve(), Path(tools).resolve(), out, 2 if mode == "dev" else 10000, revision)
