"""Observe the actual singleton ready queue and TCB across ordinary PC99 Yield."""

import argparse
from copy import deepcopy
from hashlib import sha1, sha256
import json
from pathlib import Path
import re
import runpy
from shlex import join
import struct
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
RT = HERE.parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
YIELD = RT / "SEL4-X64-BOCHS-YIELD-01"
BOOT = RT / "SEL4-X64-BOCHS-BOOT-01"
GRUB = RT / "SEL4-X64-BOOT-QUALIFICATION-01"
DISPATCH = RT / "SEL4-X64-YIELD-DISPATCH-01"
FLAGS = RT / "PC99-SYSCALL-RETURN-FLAGS-01"
CHECKPOINTS = ("before-dequeue", "before-append", "before-schedule", "switch-to-thread", "after-schedule")
QUEUE_BYTES = 256 * 16


def sha(data):
    """Identify exact inputs and archived raw observation bytes."""
    return sha256(data).hexdigest()


def source_scope(source):
    """Check exact source pinned for the one-running-thread scheduler path."""
    contents = {}
    for name, identity in PROTOCOL["source_git_blobs"].items():
        raw = (source / name).read_bytes()
        assert sha1(f"blob {len(raw)}\0".encode() + raw).hexdigest() == identity
        contents[name] = raw.decode()
    boot = contents["src/kernel/boot.c"]
    assert "tcb->tcbPriority = seL4_MaxPrio;" in boot and "tcb->tcbDomain = 0;" in boot
    assert "setThreadState(tcb, ThreadState_Running);" in boot
    state = contents["include/object/structures.h"]
    assert re.search(r"ThreadState_Inactive = 0,\s+ThreadState_Running,", state)
    bits = contents["include/object/structures_64.bf"]
    assert re.search(r"(?m)^    field tcbQueued\s+1$", bits)
    assert re.search(r"(?m)^    field tsType\s+4$", bits)
    assert "dom * CONFIG_NUM_PRIORITIES + prio" in contents["include/kernel/thread.h"]
    api = contents["src/api/syscall.c"]
    assert re.search(r"tcbSchedDequeue\(NODE_STATE\(ksCurThread\)\);\s+SCHED_APPEND_CURRENT_TCB;\s+rescheduleRequired\(\);", api)
    threads = contents["src/kernel/thread.c"]
    assert re.search(r"tcbSchedDequeue\(thread\);\s+NODE_STATE\(ksCurThread\) = thread;", threads)
    assert "head;" in threads and "switchToThread(thread);" in threads
    macros = contents["include/model/statedata.h"]
    assert "SchedulerAction_ResumeCurrentThread ((tcb_t*)0)" in macros
    assert "SchedulerAction_ChooseNewThread ((tcb_t*) 1)" in macros
    return {"root_domain": 0, "root_priority": 255, "running_tag": 1,
            "resume_current": 0, "choose_new": 1, "levels": [1, 4], "queue_entries": 256}


def linked_scope(image, elf, prior, helpers):
    """Bind linked calls, concrete TCB field offsets and the selected queue-bank symbols."""
    facts = helpers["linked_dispatch"](image, elf, -7)
    assert facts == prior["linked"]
    symbol_rows = subprocess.check_output(["/usr/bin/nm", "-S", image], text=True)
    symbols = {name: (int(base, 16), int(size, 16)) for base, size, name in
               re.findall(r"(?m)^([0-9a-f]+) ([0-9a-f]+) \w (\w+)$", symbol_rows)}
    extents = {"ksReadyQueues": QUEUE_BYTES * 16, "ksReadyQueuesL1Bitmap": 16 * 8,
               "ksReadyQueuesL2Bitmap": 16 * 4 * 8, "ksCurThread": 8, "ksCurDomain": 8,
               "ksIdleThread": 8, "ksSchedulerAction": 8}
    for name, size in extents.items():
        assert symbols[name][1] == size
    linked = {}
    for name in ("tcbSchedAppend", "tcbSchedDequeue", "schedule", "chooseThread", "switchToThread"):
        listing = subprocess.check_output(["/usr/bin/objdump", f"--disassemble={name}", image], text=True)
        linked[name] = listing
    assert re.search(r"\bmov\s+0x308\(%rdi\),%rdi\b", linked["tcbSchedAppend"])
    assert re.search(r"\bmov\s+0x348\(%rax\),%r10\b", linked["tcbSchedAppend"])
    assert re.search(r"\bmov\s+0x358\(%rax\),%r9\b", linked["tcbSchedAppend"])
    assert re.search(r"\bmov\s+%rcx,0x380\(%rax\)", linked["tcbSchedAppend"])
    assert re.search(r"\bmov\s+%rax,0x378\(%rcx\)", linked["tcbSchedAppend"])
    assert re.search(r"\bmov\s+0x300\(%rdx\),%rax\b", linked["schedule"])
    assert re.search(r"\bjmp\s+[0-9a-f]+ <switchToThread>", linked["chooseThread"])
    assert re.search(r"\bcall\s+[0-9a-f]+ <tcbSchedDequeue>", linked["switchToThread"])
    return {"calls": facts["calls"], "selection": symbols["switchToThread"][0],
            "symbols": {name: list(symbols[name]) for name in extents},
            "field_offsets": {"state_tag": 0x300, "queued_word": 0x308, "domain": 0x348, "priority": 0x358,
                              "scheduler_next": 0x378, "scheduler_previous": 0x380}}


def ranges(linked, tcb):
    """Choose exact addresses from the linked symbols and pinned live-TCB premise."""
    sym = linked["symbols"]
    records = [("current", sym["ksCurThread"][0], 8), ("idle", sym["ksIdleThread"][0], 8),
               ("domain_now", sym["ksCurDomain"][0], 8), ("action", sym["ksSchedulerAction"][0], 8),
               ("bitmap_l1", sym["ksReadyQueuesL1Bitmap"][0], 8),
               ("bitmap_l2", sym["ksReadyQueuesL2Bitmap"][0], 32),
               ("queues", sym["ksReadyQueues"][0], QUEUE_BYTES)]
    records.extend((name, tcb + offset, 8) for name, offset in linked["field_offsets"].items())
    return records


def observe(boot, args, tools, root, iso, probes, linked, addresses):
    """Read the stock kernel's selected queue bank and thread state without mutating it."""
    before, _, resumed = probes
    calls = linked["calls"]
    kernel_sites = [calls["tcbSchedDequeue"]["site"], calls["tcbSchedAppend"]["site"],
                    calls["schedule"]["site"], linked["selection"], calls["activateThread"]["site"]]
    sites = [before, *kernel_sites, resumed]
    commands = [f"lbreak {before:#x}", "c", "r", "sreg"]
    commands += [f"lbreak {address:#x}" for address in sites[1:]]
    for label in CHECKPOINTS:
        commands.extend(["c", "r", "sreg"])
        commands.extend(f'writemem "{label}-{name}.bin" {address:#x} {size:#x}'
                        for name, address, size in addresses)
    commands += ["c", "r", "sreg", "q", ""]
    cfg, rc = root / "pc99.bochsrc", root / "observe.rc"
    cfg.write_text(boot["configuration"](tools["bios"], tools["vga"], iso, root))
    rc.write_text("\n".join(commands))
    launch = [str(tools["emulator"]), "-q", "-f", str(cfg), "-debugger", "-rc", str(rc)]
    env = {"LC_ALL": "C", "TZ": "UTC", "TERM": "xterm", "PATH": "/usr/bin:/bin",
           "BXSHARE": str(args.bochs_tools / "usr/share/bochs"),
           "LTDL_LIBRARY_PATH": str(args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins")}
    reply = subprocess.run([tools["pty"], "-q", "-e", "-f", "-c", join(launch), "/dev/null"],
                           cwd=root, env=env, input="", text=True, capture_output=True, timeout=90)
    assert reply.returncode == 0 and not reply.stderr, (reply.returncode, reply.stdout[-6000:], reply.stderr)
    parts = re.split(r"(?m)^\(0\) Breakpoint (\d+), (0x[0-9a-f]+) in [^\n]+\n", reply.stdout)
    breaks = list(zip(parts[1::3], parts[2::3], parts[3::3], strict=True))
    assert [(int(n), int(pc, 16)) for n, pc, _ in breaks] == list(enumerate(sites, 1)), reply.stdout[-4500:]
    labels = ["user-before", *CHECKPOINTS, "user-resumed"]
    result = {}
    for label, (_, pc, text) in zip(labels, breaks, strict=True):
        state = {name: int(re.search(pattern, text, re.M)[1].replace("_", ""), 16)
                 for name, pattern in {"rdi": r"^rdi: ([0-9a-f_]+)$", "rip": r"^rip: ([0-9a-f_]+)$",
                                       "r15": r"^r15: ([0-9a-f_]+)$", "cs": r"^cs:0x([0-9a-f]+),"}.items()}
        assert int(pc, 16) == state["rip"]
        assert state["cs"] & 3 == (3 if label.startswith("user") else 0)
        state["lines"] = [line for line in text.splitlines() if re.match(r"^\(0\) \[|^(?:rdi|rip|r15|cs):", line)]
        if label in CHECKPOINTS:
            memory = {}
            for name, address, size in addresses:
                blob = (root / f"{label}-{name}.bin").read_bytes()
                assert len(blob) == size
                memory[name] = {"address": address, "hex": blob.hex()}
            state["memory"] = memory
        result[label] = state
    return result


def decode(memory):
    """Rebuild the domain queue tuples and bitmap words from the exact little-endian memory reads."""
    raw = {name: bytes.fromhex(record["hex"]) for name, record in memory.items()}
    queues = list(struct.iter_unpack("<QQ", raw.pop("queues")))
    l2 = struct.unpack("<4Q", raw.pop("bitmap_l2"))
    state = {name: int.from_bytes(data, "little") for name, data in raw.items()}
    occupied = {index: [head, end] for index, (head, end) in enumerate(queues) if head or end}
    active = [index for index in range(len(queues)) if l2[3 - (index // 64)] & (1 << (index % 64))]
    independent_l1 = sum(1 << index for index, word in enumerate(reversed(l2)) if word)
    assert set(occupied) == set(active)
    assert state["bitmap_l1"] == independent_l1
    return state | {"occupied": occupied, "l2": list(l2)}


def match(observed, facts, caller):
    """Check the bounded transitions against an independent empty/singleton list oracle."""
    states = {label: decode(observed[label]["memory"]) for label in CHECKPOINTS}
    assert caller > 1 << 63
    assert observed["user-before"]["r15"] == observed["user-resumed"]["r15"] == 0x4c4c4d4c50433939
    for label in ("before-dequeue", "before-append", "switch-to-thread"):
        assert observed[label]["rdi"] == caller
    occupied = {"before-schedule", "switch-to-thread"}
    action_needed = {"before-schedule", "switch-to-thread"}
    for label, row in states.items():
        assert row["current"] == caller and row["idle"] not in (0, caller)
        assert row["domain_now"] == row["domain"] == facts["root_domain"]
        assert row["priority"] == facts["root_priority"]
        assert row["state_tag"] & 15 == facts["running_tag"]
        queues = {facts["root_priority"]: [caller, caller]} if label in occupied else {}
        assert row["occupied"] == queues
        assert row["queued_word"] & 1 == int(label in occupied)
        assert row["action"] == facts["choose_new" if label in action_needed else "resume_current"]
        if label in occupied:
            assert row["scheduler_next"] == row["scheduler_previous"] == 0
    return states


def refused(raw, facts, caller):
    """Apply negative controls only to copies of the observed records."""
    changes = {"wrong-head": ("before-schedule", "queues", 16 * 255, 1),
               "wrong-l2": ("before-schedule", "bitmap_l2", 7, 0x80),
               "missing-queued": ("switch-to-thread", "queued_word", 0, 1),
               "changed-current": ("after-schedule", "current", 0, 1)}
    for label, (stage, item, offset, flip) in changes.items():
        altered = deepcopy(raw)
        row = altered[stage]["memory"][item]
        data = bytearray.fromhex(row["hex"])
        data[offset] ^= flip
        row["hex"] = data.hex()
        try:
            match(altered, facts, caller)
        except AssertionError:
            continue
        raise AssertionError(label)
    return sorted(changes)


def main():
    """Reproduce an ordinary one-thread queue lifecycle on both exact published images."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("source", "images", "grub_tools", "bochs_tools", "scratch"):
        parser.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    parser.add_argument("--raw", required=True, type=Path)
    args = parser.parse_args()
    for name, expected in PROTOCOL["input_sha256"].items():
        assert sha((RT / name).read_bytes()) == expected, name
    source = source_scope(args.source)
    previous = json.loads((DISPATCH / "evidence.json").read_text())
    build = json.loads((BOOT / "evidence.json").read_text())
    bochs, grub, probe, flags, dispatch = [runpy.run_path(str(directory / "check.py"))
                                          for directory in (BOOT, GRUB, YIELD, FLAGS, DISPATCH)]
    tools = {name: args.grub_tools / "usr/bin" / name for name in ("grub-mkimage", "genisoimage", "isoinfo")}
    tools.update({name: Path("/usr/bin") / name for name in ("as", "ld", "nm", "objdump")})
    tools.update(emulator=args.bochs_tools / "usr/bin/bochs-bin", pty=Path("/usr/bin/script"),
                 bios=args.bochs_tools / "usr/share/bochs/BIOS-bochs-latest",
                 vga=args.bochs_tools / "usr/share/vgabios/vgabios.bin")
    paths = [*tools.values(), *(args.bochs_tools / "usr/lib/x86_64-linux-gnu/bochs/plugins").glob("libbx_*.so.0.0.0")]
    hashes = {path.name: sha(path.read_bytes()) for path in paths}
    assert all(build["tool_artifacts"][name] == value for name, value in hashes.items() if name not in ("nm", "objdump"))
    results, raw = {}, {}
    for profile in PROTOCOL["profiles"]:
        prior = previous["profiles"][profile]
        caller = prior["yield"]["states"]["tcbSchedDequeue"]["rdi"]
        assert caller == prior["yield"]["states"]["tcbSchedAppend"]["rdi"]
        image = args.images / f"{profile}.elf"
        elf = image.read_bytes()
        assert sha(elf) == prior["yield"]["media"]["kernel_sha256"]
        linked = linked_scope(image, elf, prior, dispatch)
        with TemporaryDirectory(prefix="pc99-queue-state-", dir=args.scratch) as directory:
            root = Path(directory)
            iso, probes, media = flags["sparse_yield"](probe, grub, args, tools, root, image, False)
            assert media == prior["yield"]["media"]
            observed = observe(bochs, args, tools, root, iso, probes, linked, ranges(linked, caller))
            decoded = match(observed, source, caller)
            results[profile] = {"media": media, "linked": linked, "tcbrdi": caller, "decoded": decoded,
                                "offline_refusals": refused(observed, source, caller)}
            raw[profile] = observed
    args.raw.write_text(json.dumps(raw, sort_keys=True, indent=2) + "\n")
    print(json.dumps({"id": PROTOCOL["id"], "baseline": PROTOCOL["baseline"], "pinned_source": source,
                      "protocol_sha256": sha((HERE / "protocol.json").read_bytes()),
                      "checker_sha256": sha(Path(__file__).read_bytes()), "tools_sha256": hashes, "profiles": results},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
