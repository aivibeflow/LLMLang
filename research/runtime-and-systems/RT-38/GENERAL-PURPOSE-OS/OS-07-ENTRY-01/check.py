"""Independent XML and exact linked instruction oracle for OS-07-ENTRY-01."""

from copy import deepcopy
import json
from pathlib import Path
import runpy
import subprocess
import sys
import tarfile
import xml.etree.ElementTree as ET

from inputs import CLIENT, digest, identify


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def oracle(src, baseline, root, cfg):
    directory = root / ("build-" + cfg["profile"])
    kernel = directory / "kernel.elf"
    config = directory / "gen_config/kernel/gen_config.json"
    profile = baseline["profiles"][cfg["profile"]]
    require(digest(kernel) == profile["elf_sha256"], "kernel")
    require(digest(config) == profile["generated_configuration_sha256"], "config")
    flags = json.loads(config.read_bytes())
    require(flags["SYSCALL"] and all(flags[k] is False for k in (
        "KERNEL_MCS", "FASTPATH", "SYSENTER", "VTX", "PRINTING",
        "ENABLE_BENCHMARKS", "DEBUG_BUILD", "DANGEROUS_CODE_INJECTION")), "profile")
    with tarfile.open(src) as tar:
        prefix = "seL4-" + baseline["upstream_kernel_revision"] + "/"
        xml = ET.fromstring(tar.extractfile(prefix + "libsel4/include/api/syscall.xml").read())
        names = [s.attrib["name"] for s in xml.findall("./api-master/config/syscall")]
        traps = tar.extractfile(prefix + "src/arch/x86/64/traps.S").read()
        require(b"jmp    c_handle_syscall" in traps, "entry")
    require(names == [v[0] for v in reversed(cfg["controls"][1:9])], "master")
    def asm(function):
        return subprocess.check_output(["/usr/bin/objdump", "--disassemble=" + function,
                                        kernel], text=True)
    entry = asm("handle_fastsyscall")
    handler = asm("c_handle_syscall")
    require("push   %rdx" in entry and "jmp    ffffffff80815040 <c_handle_syscall>" in entry
            and "mov    %rdx,%rdi" in handler and "call   ffffffff80815020 <slowpath>" in handler,
            "register handoff")
    # Fixed linked PCs from development disassembly. Check both relative calls
    # and the exact unsigned branch encoding directly from the ELF.
    raw = kernel.read_bytes()
    pos = 0x7d6c + (0x815020 - 0x801d6c)
    require(raw[pos:pos+25].hex() == "4883ec084883fff7760ae8a1feffffe84c2bffffe897aeffff", "bytes")
    return {2**64-i: name for i, name in enumerate(names, 1)}


def validate(rows, header, build, cases, native):
    require(len(rows) == len(cases)+3, "count")
    def same(a, b, why):
        require(json.dumps(a, sort_keys=True) == json.dumps(b, sort_keys=True), why)
    same(rows[0], header, "subject")
    same(rows[1], build, "build")
    start = 0xffffffff80815020
    for row, (site, regs) in zip(rows[2:-1], cases, strict=True):
        word = regs[3]
        direct = word in native
        pcs = [start, start+4, start+8, start+(10 if direct else 20),
               0xffffffff80814ed0 if direct else 0xffffffff8080fed0]
        same(row, dict(site=site, registers=regs, pcs=pcs, argument=word,
                       callee="handleSyscall" if direct else "handleUnknownSyscall"), "dispatch")
    require(list(rows[-1]) == ["elapsed_ns"] and type(rows[-1]["elapsed_ns"]) is int
            and 0 < rows[-1]["elapsed_ns"] <= 180_000_000_000, "budget")


def main():
    mode, rev, archive, out, trace = sys.argv[1:]
    require(mode in ("registered", "dev"), "mode")
    src = Path(archive)
    cfg, client, upstream, subject = identify(rev, src)
    native = oracle(src, upstream, Path(out), cfg)
    profile = upstream["profiles"][cfg["profile"]]
    build = dict(elf=profile["elf_sha256"], config=profile["generated_configuration_sha256"],
                 tools={k: v["sha256"] for k, v in upstream["tools"].items()})
    cases = [("development", [42, 0, 0, 42, 0])]
    if mode == "registered":
        sys.path.insert(0, str(CLIENT))
        predictions = runpy.run_path(str(CLIENT / "audit.py"))
        cases = list(zip(predictions["PC"], predictions["ARGS"], strict=True))
        require(len(cases) == 23, "sites")
        cases += [(name, [rax & (2**64-1), 0, 0, rdx & (2**64-1), 0])
                  for name, rax, rdx in cfg["controls"]]
    def unique(items):
        require(len(dict(items)) == len(items), "duplicate key")
        return dict(items)
    rows = [json.loads(line, object_pairs_hook=unique) for line in Path(trace).read_bytes().splitlines()]
    def verify(records):
        validate(records, dict(mode=mode, subject=subject), build, cases, native)
    verify(rows)
    tests = [(rows[:-2]+rows[-1:], "count"), (rows[:3]+rows[2:], "count")]
    for idx, field, value, reason in [
            (0, "subject", dict(subject, revision="stale"), "subject"),
            (1, "elf", "other", "build"), (2, "pcs", [], "dispatch"),
            (2, "callee", "handleSyscall", "dispatch"), (2, "argument", -1, "dispatch"),
            (2, "registers", [], "dispatch"), (2, "site", "other", "dispatch")]:
        bad = deepcopy(rows)
        bad[idx][field] = value
        tests.append((bad, reason))
    if mode == "registered":
        tests.append((rows[:3]+rows[2:3]+rows[4:], "dispatch"))
        tests.append((rows[:2]+rows[2:4][::-1]+rows[4:], "dispatch"))
    for bad, reason in tests:
        try:
            verify(bad)
        except ValueError as exc:
            require(str(exc) == reason, "unrelated rejection")
        else:
            raise ValueError("accepted mutation")
    print(json.dumps(dict(mode=mode, checked=len(cases), mutations=len(tests),
                          native_sites=[site for site, regs in cases if regs[3] in native])))


if __name__ == "__main__":
    main()
