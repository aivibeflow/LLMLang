"""Capture the exact boot write-protect and CPUID-gated CR4 transitions."""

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
BUILD = RT / "SEL4-X64-BUILD-SCOPE-01"
ELF = RT / "PC99-M1-TRANSITION-CENSUS-01/elf.py"
SOURCE = (
    "src/arch/x86/kernel/boot.c",
    "include/arch/x86/arch/machine/cpu_registers.h",
    "include/arch/x86/arch/object/structures.bf",
)


def sha(raw):
    return sha256(raw).hexdigest()


def pinned(path):
    data = path.read_bytes()
    assert subprocess.check_output(["git", "show", f"{PLAN['base']}:{path.relative_to(ROOT)}"], cwd=ROOT) == data
    return sha(data)


def source(archive, treefile):
    tree = json.loads(treefile.read_bytes())
    assert tree["sha"] == PLAN["upstream"] and not tree["truncated"]
    pins = {node["path"]: node["sha"] for node in tree["tree"] if node["path"] in SOURCE}
    assert set(pins) == set(SOURCE)
    records, text = {}, {}
    with tarfile.open(archive, "r|gz") as package:
        for member in package:
            _, _, name = member.name.partition("/")
            if name not in pins:
                continue
            data = package.extractfile(member).read()
            assert sha1(f"blob {len(data)}\0".encode() + data).hexdigest() == pins[name]
            records[name] = {"git_blob": pins[name], "sha256": sha(data)}
            text[name] = data.decode()
    markers = [
        "write_cr0(read_cr0() | CR0_WRITE_PROTECT);",
        "ebx_007.words[0] = x86_cpuid_ebx(0x7, 0);",
        "if (cpuid_007h_ebx_get_smap(ebx_007))",
        "if (!config_set(CONFIG_PRINTING) && !config_set(CONFIG_DANGEROUS_CODE_INJECTION))",
        "write_cr4(read_cr4() | CR4_SMAP);",
        "if (cpuid_007h_ebx_get_smep(ebx_007))",
        "write_cr4(read_cr4() | CR4_SMEP);",
    ]
    boot = text[SOURCE[0]].partition("BOOT_CODE bool_t init_cpu")[2]
    assert [boot.index(marker) for marker in markers] == sorted(boot.index(marker) for marker in markers)
    cr_bits = {key: int(bit) for key, bit in re.findall(
        r"#define (CR0_WRITE_PROTECT|CR4_SMAP|CR4_SMEP)\s+BIT\((\d+)\)", text[SOURCE[1]])}
    cpuid_block = text[SOURCE[2]].partition("block cpuid_007h_ebx")[2].split("}", 1)[0]
    used, cpuid_bits = 0, {}
    for field, width in re.findall(r"(?m)^\s*(?:field\s+([a-z0-9_]+)|padding)\s+(\d+)", cpuid_block):
        used += int(width)
        if field in {"smep", "smap"}:
            cpuid_bits[field] = 32 - used
    assert used == 32 and cpuid_bits == {"smap": 20, "smep": 7}
    assert cr_bits == {"CR0_WRITE_PROTECT": 16, "CR4_SMAP": 21, "CR4_SMEP": 20}
    return {
        "source_files": records, "source_cpuid_feature_bits": cpuid_bits, "source_cr_bits": cr_bits,
        "markers": {marker: text[SOURCE[0]][:text[SOURCE[0]].index(marker)].count("\n") + 1 for marker in markers},
    }


def configuration(expected):
    raw = (XSAVE / "default-configuration.json").read_bytes()
    assert raw.count(b'"FASTPATH": true,') == 1
    variants = {"upstream-default": raw, "fastpath-disabled": raw.replace(b'"FASTPATH": true,', b'"FASTPATH": false,')}
    out = {}
    for profile, body in variants.items():
        assert sha(body) == expected[profile]["generated_configuration_sha256"]
        values = json.loads(body)
        options = ("DANGEROUS_CODE_INJECTION", "PRINTING", "ARCH_X86_64", "FASTPATH")
        assert not values["DANGEROUS_CODE_INJECTION"] and not values["PRINTING"] and values["ARCH_X86_64"]
        out[profile] = {"sha256": sha(body), "selected": {option: values[option] for option in options}}
    return out


def linked_sites(path, data, elf):
    rows = list(elf["disassemble"](path, ["--disassemble=init_cpu"]))
    indexes = [index for index, row in enumerate(rows) if row[2] == bytes.fromhex("0fa2")]
    assert len(indexes) == 2
    cpuid = indexes[0]
    encodings = {
        "wp": (-3, "0f22c0"), "wp-next": (-2, "b807000000"),
        "cpuid": (0, "0fa2"), "smap-test": (1, "f7c300001000"),
        "smap-branch": (2, "740c"), "smap-read": (3, "0f20e0"),
        "smap-write": (5, "0f22e0"), "smep-test": (6, "81e380000000"),
        "smep-branch": (7, "740c"), "smep-read": (8, "0f20e0"),
        "smep-write": (10, "0f22e0"), "done": (11, "b807000000"),
    }
    assert rows[cpuid - 4][2].hex() == "480d00000100"
    assert rows[cpuid + 4][2].hex() == "480d00002000"
    assert rows[cpuid + 9][2].hex() == "480d00001000"
    loads = elf["loads"](data)
    selected = {}
    for name, (relative, opcode) in encodings.items():
        section, address, encoded, disassembly = rows[cpuid + relative]
        physical, actual = elf["mapped"](data, loads, address, len(encoded))
        assert section == ".boot" and encoded == actual and encoded.hex() == opcode
        selected[name] = {"pc": address, "physical": physical, "bytes": opcode, "disassembly": disassembly}
    for name, join_point in (("smap", "smep-test"), ("smep", "done")):
        branch = selected[f"{name}-branch"]
        opcode = bytes.fromhex(branch["bytes"])
        assert branch["pc"] + len(opcode) + int.from_bytes(opcode[1:], "little", signed=True) == selected[join_point]["pc"]
    return selected


def observe(args, bochs, tools, root, iso, sites, name, expected):
    config = bochs["configuration"](tools["bios"], tools["vga"], iso, root)
    knobs = []
    if expected["smap"]:
        knobs.append('add_features="smap"')
    if not expected["smep"]:
        knobs.append('exclude_features="smep"')
    if knobs:
        config = config.replace("reset_on_triple_fault=0\n", "reset_on_triple_fault=0, " + ", ".join(knobs) + "\n")
    cfg, rc = root / "pc99.bochsrc", root / "observer.rc"
    cfg.write_text(config)
    checkpoints = ("wp", "cpuid", "smap-branch", "smap-write", "smep-branch", "smep-write")
    commands = [f"lbreak {sites[point]['pc']:#x}" for point in checkpoints]
    commands.append(f"lbreak {bochs['PROBE']:#x}")
    snapshot = ["r", "creg", "sreg"]
    def before_and_after():
        commands.extend(["c", *snapshot, "step 1", *snapshot])
    for _ in range(2):
        before_and_after()
    for feature in ("smap", "smep"):
        before_and_after()
        if expected[feature]:
            before_and_after()
    commands.extend(["c", *snapshot, "q"])
    rc.write_text("\n".join(commands) + "\n")
    driver = [str(tools["emulator"]), "-q", "-f", str(cfg), "-debugger", "-rc", str(rc)]
    env = {"LC_ALL": "C", "TZ": "UTC", "TERM": "xterm", "PATH": "/usr/bin:/bin",
           "BXSHARE": str(args.bochs_tools / "usr/share/bochs"),
           "LTDL_LIBRARY_PATH": str(args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins")}
    process = subprocess.run([tools["pty"], "-q", "-e", "-f", "-c", join(driver), "/dev/null"],
                             cwd=root, env=env, input="", text=True, capture_output=True, timeout=65)
    assert not process.stderr, (name, process.stderr)
    if process.returncode != 0:
        observed = "(0) Breakpoint 1," in process.stdout
        status = "run-failed" if observed else "configuration-unavailable"
        return {"status": status, "exit": process.returncode, "diagnostic": process.stdout.splitlines()[-30:],
                "feature_settings": knobs}
    observed = process.stdout[process.stdout.index("(0) Breakpoint 1,"):]
    observed = re.sub(r"(?m)^Next at t=\d+$", "Next at t=<tick>", observed)
    return {"status": "observed", "trace": observed.splitlines(), "feature_settings": knobs}


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    for name in ("archive", "tree", "images", "grub_tools", "bochs_tools", "scratch"):
        cli.add_argument(name, type=lambda path: Path(path).resolve(strict=True))
    cli.add_argument("raw", type=Path)
    args = cli.parse_args()
    helper, grub, bochs, elf = (runpy.run_path(str(path)) for path in
                               (XSAVE / "check.py", MEDIA / "check.py", BOOT / "check.py", ELF))
    paths = [XSAVE / "check.py", XSAVE / "default-configuration.json", BUILD / "evidence.json",
             MEDIA / "check.py", BOOT / "check.py", BOOT / "evidence.json", ELF]
    paths.extend(MEDIA / item for item in ("early.cfg", "probe.S", "probe.ld"))
    digests = {str(path.relative_to(ROOT)): pinned(path) for path in paths}
    previous = json.loads((BOOT / "evidence.json").read_bytes())
    build = json.loads((BUILD / "evidence.json").read_bytes())
    configs = configuration(build["profiles"])
    tools = {name: args.grub_tools / "usr/bin" / name for name in ("grub-mkimage", "genisoimage", "isoinfo")}
    tools.update({name: Path("/usr/bin") / name for name in ("as", "ld", "objdump")})
    tools.update(emulator=args.bochs_tools / "usr/bin/bochs-bin", pty=Path("/usr/bin/script"),
                 bios=args.bochs_tools / "usr/share/bochs/BIOS-bochs-latest",
                 vga=args.bochs_tools / "usr/share/vgabios/vgabios.bin")
    identities = {path.name: sha(path.read_bytes()) for path in tools.values()}
    for path in (args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins").glob("libbx_*.so.0.0.0"):
        identities[path.name] = sha(path.read_bytes())
    assert all(previous["tool_artifacts"][key] == digest for key, digest in identities.items() if key != "objdump")
    static = source(args.archive, args.tree)
    out = {}
    for profile, (path, data, _) in elf["profiles"](args.images).items():
        links = linked_sites(path, data, elf)
        with TemporaryDirectory(dir=args.scratch, prefix=f"rt38-boot-cr-{profile}-") as directory:
            root = Path(directory)
            iso, media = helper["sparse_media"](grub, tools, args, root, path)
            assert media == previous["results"][profile]["media"]
            observations = {}
            for name, features in PLAN["cpu_rows"].items():
                child = root / name
                child.mkdir()
                observations[name] = observe(args, bochs, tools, child, iso, links, name, features)
            out[profile] = {"sites": links, "config": configs[profile], "media": media, "observations": observations}
    args.raw.write_text(json.dumps({
        "protocol_sha256": sha((HERE / "protocol.json").read_bytes()), "pinned_inputs": digests,
        "tool_identities": identities, "source": static, "profiles": out,
    }, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
