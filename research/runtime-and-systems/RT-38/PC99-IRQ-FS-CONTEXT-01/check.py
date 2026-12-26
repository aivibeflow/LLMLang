"""Capture FS register retention through the exact stock PC99 timer path."""

import argparse
from hashlib import sha1, sha256
import json
from pathlib import Path
import re
import runpy
from shlex import join
import struct
import subprocess
import tarfile
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
RT = HERE.parent
ENV = {"LC_ALL": "C", "TZ": "UTC", "TERM": "xterm", "PATH": "/usr/bin:/bin"}


def sha(data):
    """Identify local immutable file, tool and output bytes."""
    return sha256(data).hexdigest()


def read(path):
    """Read one pinned structured receipt."""
    return json.loads(path.read_bytes())


def source_scope(args, protocol):
    """Read the actual versioned FS save and restore source inputs."""
    assert sha(args.archive.read_bytes()) == protocol["archive_sha256"]
    snapshot = args.tree.read_bytes()
    assert sha(snapshot) == protocol["tree_sha256"]
    tree = json.loads(snapshot)
    assert tree["sha"] == protocol["upstream"] and not tree["truncated"]
    pins = protocol["source_blobs"]
    assert {row["path"]: row["sha"] for row in tree["tree"] if row["path"] in pins} == pins
    data = {}
    with tarfile.open(args.archive, "r:gz") as archive:
        for path, identity in pins.items():
            raw = archive.extractfile(f"seL4-{protocol['upstream']}/{path}").read()
            assert sha1(f"blob {len(raw)}\0".encode() + raw).hexdigest() == identity
            data[path] = raw.decode()
    generic = data["include/arch/x86/arch/machine.h"]
    assert "getRegister(thread, FS_BASE)" in generic and "x86_write_fs_base(fs_base, cpu);" in generic
    arch = data["include/arch/x86/arch/64/mode/machine.h"]
    assert "setRegister(thread, FS_BASE" in arch and "x86_read_fs_base(cpu)" in arch
    assert 'asm volatile("wrfsbase %0"' in arch and 'asm volatile("rdfsbase %0"' in arch
    vector = int(re.search(r"\bint_timer\s+=\s+(\d+),", data["include/plat/pc99/plat/machine.h"])[1])
    assert f"INT_HANDLER_WITHOUT_ERR_CODE({vector:02x},0)" in data["src/arch/x86/64/traps.S"]
    return vector


def compile_probes(root, tools, load, symbol):
    """Build and compare file-backed probe bytes up to the designated equal-width change."""
    users = {}
    for label, skip in (("write", 0), ("no-op", 1)):
        obj, image = root / (label + ".o"), root / (label + ".elf")
        subprocess.run([tools["as"], "--64", "--defsym", f"skip_fs_write={skip}",
                        HERE / "probe.S", "-o", obj], env=ENV, check=True)
        subprocess.run([tools["ld"], "-m", "elf_x86_64", "-z", "max-page-size=0x1000", "--build-id=none",
                        "-T", HERE / "probe.ld", "-o", image, obj], env=ENV, check=True)
        users[label] = image
    yes, no = (users[name].read_bytes() for name in ("write", "no-op"))
    trigger = symbol(users["write"], "fixture_write")
    assert trigger == symbol(users["no-op"], "fixture_write")
    assert load(yes, trigger, 5) == bytes.fromhex("f3490faed4")
    assert load(no, trigger, 5) == bytes.fromhex("0f1f440000")
    off = struct.unpack_from("<Q", yes, 32)[0]
    width, count = struct.unpack_from("<HH", yes, 54)
    assert (width, count) == (56, 1)
    kind, _, _, base, _, size, _, _ = struct.unpack_from("<II6Q", yes, off)
    assert kind == 1 and base <= trigger <= base + size - 5
    candidate = load(yes, base, size)
    delta = trigger - base
    assert load(no, base, size) == candidate[:delta] + bytes.fromhex("0f1f440000") + candidate[delta + 5:]
    return users


def kernel_sites(image, original, prior, vector, load, symbol):
    """Cross-check exact linked instructions and the same TCB offset on both paths."""
    raw = image.read_bytes()
    assert sha(raw) == original["elf_sha256"]
    save = subprocess.check_output(["/usr/bin/objdump", "-wd", "--disassemble=c_handle_interrupt", image], text=True)
    found = re.search(r"(?m)^([a-f0-9]+):\s+(f3 48 0f ae c2)\s+rdfsbase\s+%rdx\n"
                      r"([a-f0-9]+):\s+(48 89 90 (?:[a-f0-9]{2} ){3}[a-f0-9]{2})\s+mov\s+%rdx,0x([a-f0-9]+)\(%rax\)$",
                      save)
    read_fs, store = int(found[1], 16), int(found[3], 16)
    offset = int(found[5], 16)
    assert store == read_fs + 5
    saved_bytes = bytes.fromhex(found[4])
    assert int.from_bytes(saved_bytes[3:], "little", signed=True) == offset
    assert load(raw, read_fs, 5 + len(saved_bytes)) == bytes.fromhex(found[2]) + saved_bytes
    restore = subprocess.check_output(["/usr/bin/objdump", "-wd", "--disassemble=restore_user_context", image],
                                    text=True)
    chosen = re.search(rf"(?m)^([a-f0-9]+):\s+(48 8b 90 (?:[a-f0-9]{{2}} ){{3}}[a-f0-9]{{2}})\s+"
                       rf"mov\s+0x{offset:x}\(%rax\),%rdx\n([a-f0-9]+):\s+(f3 48 0f ae d2)\s+wrfsbase\s+%rdx$",
                       restore)
    load_pc, wrfs = int(chosen[1], 16), int(chosen[3], 16)
    loaded_bytes = bytes.fromhex(chosen[2])
    assert int.from_bytes(loaded_bytes[3:], "little", signed=True) == offset
    assert load(raw, load_pc, len(loaded_bytes) + 5) == loaded_bytes + bytes.fromhex(chosen[4])
    stub = symbol(image, f"int_{vector:02x}")
    timer, iret = (prior["sites"][key]["pc"] for key in ("entry_frame", "iret"))
    assert timer == stub + 2 and load(raw, stub, 2) == b"\x6a\x00"
    assert load(raw, iret, 2) == bytes.fromhex(prior["sites"]["iret"]["bytes"])
    return {"timer": timer, "rdfsbase": read_fs, "store": store, "store_bytes": saved_bytes.hex(),
            "slot_offset": offset, "wrfsbase": wrfs, "load_bytes": loaded_bytes.hex(),
            "iret": iret, "iret_bytes": load(raw, iret, 2).hex()}


def observe(args, tools, root, iso, config, user, linked):
    """Follow one naturally delivered interrupt through stock instruction boundaries."""
    rc, cfg = root / "observe.rc", root / "pc99.bochsrc"
    cfg.write_text(config(tools["BIOS-bochs-latest"], tools["vgabios.bin"], iso, root))
    snap = ["r", "creg", "sreg"]
    slot = f"rax+{linked['slot_offset']:#x}"
    steps = [f"lbreak {user['fixture_write']:#x}", "c", *snap, "delete 1", "step 1", *snap,
             f"lbreak {linked['timer']:#x}", "c", *snap, "delete 2",
             f"lbreak {linked['rdfsbase']:#x}", "c", *snap,
             f'writemem "old-slot.bin" {slot} 0x8', "delete 3", "step 1", *snap, "step 1", *snap,
             f'writemem "saved-slot.bin" {slot} 0x8',
             f"lbreak {linked['wrfsbase']:#x}", "c", *snap,
             f'writemem "restore-slot.bin" {slot} 0x8', "delete 4", "step 1", *snap,
             f"lbreak {linked['iret']:#x}", "c", *snap, "delete 5", "step 1", *snap,
             f"lbreak {user['probe_marker']:#x}", "c", *snap, "q", ""]
    rc.write_text("\n".join(steps))
    env = ENV | {"BXSHARE": str(args.bochs_tools / "usr/share/bochs"),
                 "LTDL_LIBRARY_PATH": str(args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins")}
    launch = [str(tools["bochs-bin"]), "-q", "-f", str(cfg), "-debugger", "-rc", str(rc)]
    driver = [tools["script"], "-q", "-e", "-f", "-c", join(launch), "/dev/null"]
    reply = subprocess.run(driver, cwd=root, env=env, input="", text=True, capture_output=True, timeout=90)
    assert reply.returncode == 0 and not reply.stderr, (reply.stderr, reply.stdout[-7000:])
    assert "Loading pinned source boot fixture" in (root / "serial.log").read_text()
    start = re.search(r"(?m)^\(0\) Breakpoint 1, ", reply.stdout).start()
    trace = re.sub(r"(?m)^Next at t=\d+$", "Next at t=<tick>", reply.stdout[start:])
    return trace.splitlines(), {path.stem: path.read_bytes().hex() for path in sorted(root.glob("*.bin"))}


def main():
    """Replay both benign inputs on the exact two preregistered stock ELF files."""
    p = argparse.ArgumentParser(description=__doc__)
    for name in ("archive", "tree", "images", "grub_tools", "bochs_tools"):
        p.add_argument(name, type=lambda item: Path(item).resolve(strict=True))
    p.add_argument("--raw", type=Path, required=True)
    args = p.parse_args()
    protocol_raw = (HERE / "protocol.json").read_bytes()
    protocol = json.loads(protocol_raw)
    for path, identity in protocol["inputs"].items():
        assert sha((RT / path).read_bytes()) == identity, path
    defs = read(RT / "SEL4-X64-XSAVE-BOOT-01/default-configuration.json")
    assert defs["FSGSBASE_INST"] and not defs["FSGSBASE_MSR"] and not defs["SET_TLS_BASE_SELF"]
    vector = source_scope(args, protocol)
    boot, media, elf, user = (runpy.run_path(str(RT / path / "check.py")) for path in
                             ("SEL4-X64-BOCHS-BOOT-01", "PC99-TWO-READY-QUEUE-01",
                              "SEL4-X64-YIELD-DISPATCH-01", "SEL4-X64-BOCHS-YIELD-01"))
    prior = read(RT / "SEL4-X64-PC99-TIMER-IRQ-01/evidence.json")
    originals = read(RT / "SEL4-X64-BUILD-SCOPE-01/evidence.json")
    tools = {name: args.grub_tools / "usr/bin" / name for name in ("grub-mkimage", "genisoimage", "isoinfo")}
    tools.update({name: Path("/usr/bin") / name for name in ("as", "ld", "nm", "objdump", "script")})
    tools.update({"bochs-bin": args.bochs_tools / "usr/bin/bochs-bin",
                  "BIOS-bochs-latest": args.bochs_tools / "usr/share/bochs/BIOS-bochs-latest",
                  "vgabios.bin": args.bochs_tools / "usr/share/vgabios/vgabios.bin"})
    plugins = (args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins").glob("libbx_*.so.0.0.0")
    hashes = {path.name: sha(path.read_bytes()) for path in (*tools.values(), *plugins)}
    known = read(RT / "SEL4-X64-BOCHS-BOOT-01/evidence.json")["tool_artifacts"]
    assert all(known[name] == value for name, value in hashes.items() if name not in ("nm", "objdump"))
    load, symbol = elf["loaded_bytes"], user["symbol"]
    runs = {}
    with TemporaryDirectory(prefix="pc99-irq-fs-") as tmp:
        scratch = Path(tmp)
        fixtures = compile_probes(scratch, tools, load, symbol)
        for profile in protocol["profiles"]:
            kernel = args.images / f"{profile}.elf"
            linked = kernel_sites(kernel, originals["profiles"][profile], prior["profiles"][profile], vector, load, symbol)
            for mode, image in fixtures.items():
                root = scratch / f"{profile}-{mode}"
                root.mkdir()
                values = {label: symbol(image, label) for label in
                          ("fixture_write", "fixture_after_write", "fixture_read", "probe_marker", "tls_value")}
                region_bytes = values["probe_marker"] - values["fixture_read"]
                module = image.read_bytes()
                values["reader_bytes"] = load(module, values["fixture_read"], region_bytes).hex()
                values["marker_bytes"] = load(module, values["tls_value"], 8).hex()
                iso, identities = media["media"](root, args, tools, kernel, image)
                output, memory = observe(args, tools, root, iso, boot["configuration"], values, linked)
                runs[f"{profile}/{mode}"] = {"media": identities, "linked": linked, "user": values,
                                             "trace": output, "memory": memory}
    record = {"protocol_sha256": sha(protocol_raw), "vector": vector, "tools_sha256": hashes, "runs": runs}
    args.raw.write_text(json.dumps(record, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
