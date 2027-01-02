"""Independently reconstruct fixed PC99 user address translations from physical words."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import platform
import re
import runpy
from shlex import join
import shutil
from struct import unpack_from
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "9681fe4440fd0113485a8b3e98f682af66f91681"
RT = HERE.parent
GRUB = RT / "SEL4-X64-BOOT-QUALIFICATION-01"
BOCHS = RT / "SEL4-X64-BOCHS-BOOT-01"
BUILD = RT / "SEL4-X64-BUILD-SCOPE-01"
PROBE = 0x40000A
FRAME_MASK = ((1 << 52) - 1) & ~0xFFF


def sha(data):
    """Identify actual artifact bytes and archived source snapshots."""
    return sha256(data).hexdigest()


def exact(path):
    """Check the live copy against its immutable predecessor."""
    blob = subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    assert blob == path.read_bytes()
    return blob


def prior_addresses(trace, cr3):
    """Select physical read locations from the earlier page walk without reusing its data."""
    labels = ("PML4", "PDPE", "PDE", "PTE")
    entries = []
    for label in labels:
        row = next(line for line in trace if line.lstrip().startswith(f"{label}:"))
        entries.append(int(row.split()[1], 16))
    tables = [cr3 & FRAME_MASK, *(word & FRAME_MASK for word in entries)]
    indices = [(PROBE >> shift) & 511 for shift in (39, 30, 21, 12)]
    addresses = [table + index * 8 for table, index in zip(tables[:4], indices, strict=True)]
    # Address zero shares the first two table entries with the probe.
    assert indices[:2] == [0, 0] and indices[2:] == [2, 0]
    return addresses, tables[2], tables[-1]


def observe(tools, bochs, root, iso, config, entries, zero, frame):
    """Capture 64-bit paging words as two physical 32-bit reads in the paused guest."""
    cfg = root / "mmu.bochsrc"
    cfg.write_text(config(tools["bios"], tools["vga"], iso, root))
    rc = root / "mmu.rc"
    physical_words = "".join(f"xp /2wx {address:#x}\n" for address in (*entries, zero))
    rc.write_text(f"lbreak {PROBE:#x}\nc\nr\ncreg\nsreg\n{physical_words}"
                  f"xp /4wx {frame:#x}\npage {PROBE:#x}\npage 0\nq\n")
    driver = [str(tools["emulator"]), "-q", "-f", str(cfg), "-debugger", "-rc", str(rc)]
    env = {"LC_ALL": "C", "TZ": "UTC", "TERM": "xterm", "PATH": "/usr/bin:/bin",
           "BXSHARE": str(bochs / "usr/share/bochs"),
           "LTDL_LIBRARY_PATH": str(bochs / "usr/lib/x86_64-linux-gnu/bochs/plugins")}
    result = subprocess.run([tools["pty"], "-q", "-e", "-f", "-c", join(driver), "/dev/null"],
                            cwd=root, env=env, input="", text=True, capture_output=True, timeout=85)
    assert result.returncode == 0 and not result.stderr, (result.returncode, result.stdout[-4000:], result.stderr)
    return result.stdout


def physical_reads(trace, expected):
    """Decode exact little-endian word lanes, keeping each physical address."""
    rows = re.findall(r"^0x([0-9a-f]+) <bogus\+\s+0>:\s+((?:0x[0-9a-f]{8}\s*)+)$", trace, re.MULTILINE)
    actual = [(int(addr, 16), [int(word, 16) for word in raw.split()]) for addr, raw in rows]
    assert [addr for addr, _ in actual] == expected, actual
    assert all(len(words) == 2 for _, words in actual[:-1]) and len(actual[-1][1]) == 4
    return {addr: lo | (hi << 32) for addr, (lo, hi) in actual[:-1]}, b"".join(
        word.to_bytes(4, "little") for word in actual[-1][1])


def walk(memory, cr3, linear, nxe):
    """Independently walk the known subset using 64-bit word masks."""
    if not (0 <= linear < 2**47 or 2**64 - 2**47 <= linear < 2**64):
        return {"result": "noncanonical"}
    table = cr3 & FRAME_MASK
    masks = (True, True, True)
    for level, shift in enumerate((39, 30, 21, 12)):
        address = table + ((linear >> shift) & 511) * 8
        if address not in memory:
            return {"result": "missing", "entry_address": address}
        word = memory[address]
        if not word & 1:
            return {"result": "nonpresent", "entry_address": address}
        if not nxe and word & 2**63:
            return {"result": "reservedNX", "entry_address": address}
        if level < 3 and word & 0x80:
            return {"result": "unsupportedPageSize", "entry_address": address}
        user, write, execute = masks
        masks = (user and bool(word & 4), write and bool(word & 2), execute and not bool(word & 2**63))
        table = word & FRAME_MASK
    return {"result": "mapped", "physical": table + (linear & 4095), "pcid": cr3 & 4095,
            "user": masks[0], "writable": masks[1], "executable": masks[2]}


def cases(memory, cr3, nxe, entries, frame):
    """Compare the observed translations and mutations of one explicit word at a time."""
    top, _, directory, leaf = entries
    controls = {
        "actual-probe": (memory, cr3, PROBE, nxe),
        "actual-null": (memory, cr3, 0, nxe),
        "missing-captured-leaf": ({a: w for a, w in memory.items() if a != leaf}, cr3, PROBE, nxe),
        "noncanonical": (memory, cr3, 2**47, nxe),
        "unsupported-large-page": (memory | {directory: memory[directory] | 0x80}, cr3, PROBE, nxe),
        "supervisor-ancestor": (memory | {top: memory[top] & ~4}, cr3, PROBE, nxe),
        "readonly-ancestor": (memory | {top: memory[top] & ~2}, cr3, PROBE, nxe),
        "nonexecute-ancestor": (memory | {top: memory[top] | 2**63}, cr3, PROBE, True),
        "reserved-nx": (memory | {top: memory[top] | 2**63}, cr3, PROBE, False),
        "independent-pcid": (memory, (cr3 & FRAME_MASK) | 7, PROBE, nxe),
    }
    observations = {label: walk(*scope) for label, scope in controls.items()}
    assert observations["actual-probe"] == {"result": "mapped", "physical": frame + 10, "pcid": 1,
                                             "user": True, "writable": True, "executable": True}
    assert observations["actual-null"] == {"result": "nonpresent", "entry_address": directory - 16}
    expected = {"missing-captured-leaf": "missing", "noncanonical": "noncanonical",
                "unsupported-large-page": "unsupportedPageSize", "reserved-nx": "reservedNX"}
    assert all(observations[name]["result"] == result for name, result in expected.items())
    for name, field in (("supervisor-ancestor", "user"), ("readonly-ancestor", "writable"),
                        ("nonexecute-ancestor", "executable"), ("independent-pcid", "pcid")):
        value = 7 if field == "pcid" else False
        assert observations[name] == observations["actual-probe"] | {field: value}
    return controls, observations


def lean_source(profile_cases):
    """Generate exact finite Lean statements comparing the separately computed outcomes."""
    statements = ["import Walk", "open PC99PageWalk", "set_option maxRecDepth 4000"]
    proof_names = []
    for profile, (controls, expected) in profile_cases.items():
        for name, (memory, cr3, address, nxe) in controls.items():
            encoded = "[" + ", ".join(f"({addr}, {data})" for addr, data in sorted(memory.items())) + "]"
            row = expected[name]
            result = f".{row['result']}"
            if row["result"] == "mapped":
                result += f" {row['physical']} {row['pcid']} " + " ".join(
                    str(row[k]).lower() for k in ("user", "writable", "executable"))
            elif "entry_address" in row:
                result += f" {row['entry_address']}"
            theorem = (profile + "_" + name).replace("-", "_")
            proof_names.append(theorem)
            statements.extend([f"theorem {theorem} : walk {cr3} {address} {str(nxe).lower()} {encoded} = {result} := by decide",
                               f"#print axioms {theorem}"])
    return "\n".join(statements) + "\n", proof_names


def verify_lean(lean, root, generated, expected):
    """Kernel-check the generic operations and every concrete physical-word binding."""
    env = {"LEAN_PATH": str(root)}
    shutil.copyfile(HERE / "Walk.lean", root / "Walk.lean")
    (root / "Cases.lean").write_text(generated)
    audited = []
    for args in (("-o", "Walk.olean", "Walk.lean"), ("Cases.lean",)):
        result = subprocess.run([lean, "-DwarningAsError=true", *args], cwd=root, env=env,
                                capture_output=True, text=True, timeout=50)
        assert result.returncode == 0 and not result.stderr, result.stdout + result.stderr
        audited.extend(result.stdout.splitlines())
    assert len(audited) == len(expected) + 2
    assert all(line.startswith(f"'{name}' ") for line, name in zip(audited[2:], expected, strict=True))
    assert all("sorryAx" not in line for line in audited)
    return audited


def main():
    """Rebuild the exact images, sample physical memory, and compare a checked walk."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("archive", "tree", "build_tools", "grub_tools", "bochs_tools", "lean"):
        parser.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    parser.add_argument("--raw", type=Path, required=True)
    args = parser.parse_args()
    dirs = {"build": BUILD, "grub": GRUB, "bochs": BOCHS}
    paths = [directory / name for directory in dirs.values() for name in ("check.py", "evidence.json")]
    paths += [GRUB / name for name in ("early.cfg", "probe.S", "probe.ld")] + [BOCHS / "raw-observation.json"]
    pinned = {str(path.relative_to(ROOT)): sha(exact(path)) for path in paths}
    versions = {name: json.loads((directory / "evidence.json").read_bytes()) for name, directory in dirs.items()}
    scripts = {name: runpy.run_path(str(directory / "check.py")) for name, directory in dirs.items()}
    old = json.loads((BOCHS / "raw-observation.json").read_bytes())["seed_37"]
    compiler, env, details = scripts["build"]["tools"](args.build_tools)
    assert details == versions["build"]["tools"]
    tools = {name: args.grub_tools / "usr/bin" / name for name in ("grub-mkimage", "genisoimage", "isoinfo")}
    tools.update({name: Path("/usr/bin") / name for name in ("as", "ld")})
    tools.update({"emulator": args.bochs_tools / "usr/bin/bochs-bin", "pty": Path("/usr/bin/script"),
                  "bios": args.bochs_tools / "usr/share/bochs/BIOS-bochs-latest",
                  "vga": args.bochs_tools / "usr/share/vgabios/vgabios.bin"})
    assert all(sha(path.read_bytes()) == versions["bochs"]["tool_artifacts"][path.name] for path in tools.values())
    raw, observations, all_cases = {}, {}, {}
    with TemporaryDirectory(prefix="llmlang-x64-page-walk-") as tmp:
        root = Path(tmp)
        source, files = scripts["build"]["checked_source"](args.archive, args.tree, root)
        for profile in ("upstream-default", "fastpath-disabled"):
            result = scripts["build"]["build"](source, profile, root, compiler, env)
            assert result == versions["build"]["profiles"][profile]
            built = root / f"build-{profile}"
            kernel = root / f"{profile}.elf"
            shutil.copyfile(built / "kernel.elf", kernel)
            shutil.rmtree(built)
            work = root / profile
            work.mkdir()
            iso, media = scripts["grub"]["make_iso"](args.grub_tools, tools, work, kernel, True)
            prior = versions["bochs"]["results"][profile]
            assert media == prior["media"]
            cr3 = prior["registers"]["cr3"]
            trace = old[profile]["debugger_breakpoint_and_registers"]
            entries, zero, frame = prior_addresses(trace, cr3)
            stdout = observe(tools, args.bochs_tools, work, iso, scripts["bochs"]["configuration"], entries, zero, frame)
            endpoint, fresh_trace = scripts["bochs"]["examine"](stdout)
            assert all(prior[key] == endpoint[key] for key in endpoint)
            memory, physical_code = physical_reads("\n".join(fresh_trace), [*entries, zero, frame])
            original = (work / "iso-tree/boot/probe.elf").read_bytes()
            offset, _, _, length = unpack_from("<4Q", original, 64 + 8)
            assert original[offset:offset + length] == physical_code[:length] and length == 14
            assert physical_code[10:12] == bytes.fromhex("f390")
            nxe = bool(endpoint["registers"]["efer"] & (1 << 11))
            assert not nxe
            expected = cases(memory, cr3, nxe, entries, frame)
            all_cases[profile] = expected
            observations[profile] = {"kernel_elf_sha256": prior["kernel_elf"], "physical_words": memory,
                                     "executing_code_hex": physical_code[:length].hex(), "cr3": cr3, "nxe": nxe,
                                     "walk_states": expected[1]}
            raw[profile] = fresh_trace
            shutil.rmtree(work)
        fixture, theorems = lean_source(all_cases)
        audited = verify_lean(args.lean, root, fixture, theorems)
    args.raw.write_text(json.dumps(raw, indent=2, sort_keys=True) + "\n")
    print(json.dumps({"pin": PIN, "python": platform.python_version(), "source_files": files,
                      "pinned_inputs": pinned, "lean_sha256": sha(args.lean.read_bytes()),
                      "model_sha256": sha((HERE / "Walk.lean").read_bytes()),
                      "proof_axioms": audited, "fixture_source": fixture, "profiles": observations},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
