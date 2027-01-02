"""Bind the paper projection and separate static ELF observations to exact upstream materials."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess
from urllib.request import urlopen

HERE = Path(__file__).resolve().parent
KERNEL = "62e345c240a15671484530b4e6e069ce266c28d7"
MODEL = "12c300e75bb0ca0c82f76496fafacd7e614c0aba"
FILES = {
    ("l4v", MODEL, "spec/abstract/Schedule_A.thy"): (
        "queues (Max {prio. queues prio", "gets cur_domain", "switch_to_idle_thread",
        "guarded_switch_to (hd (max_non_empty_queue queues))"),
    ("l4v", MODEL, "spec/haskell/src/SEL4/Kernel/Thread.lhs"): (
        "finiteBitSize w - 1 - countLeadingZeros w", "l2BitmapSize - 1 - i",
        "let l1index = wordLog2 l1", "let l2index = wordLog2 l2", "l1IndexToPrio l1index .|.",
        "l1IndexToPrio i = (fromIntegral i)", "ready_qs_runnable", "ksReadyQueues_asrt"),
    ("seL4", KERNEL, "include/kernel/thread.h"): (
        "L2_BITMAP_SIZE - 1 - l1index", "wordBits - 1 - clzl", "l1index_to_prio(l1index) | l2index"),
    ("seL4", KERNEL, "include/model/statedata.h"): (
        "#define L2_BITMAP_SIZE ((CONFIG_NUM_PRIORITIES + wordBits - 1) / wordBits)",),
    ("seL4", KERNEL, "src/kernel/thread.c"): (
        "void chooseThread(void)", "getHighestPrio(dom)", "ready_queues_index(dom, prio)].head"),
    ("seL4", KERNEL, "config.cmake"): ("config_string(KernelNumPriorities NUM_PRIORITIES", "DEFAULT 256"),
}


def source_files(directory):
    """Read named C/design/abstract source bytes at their exact revisions."""
    result = []
    for (repo, rev, path), markers in FILES.items():
        url = f"https://raw.githubusercontent.com/seL4/{repo}/{rev}/{path}"
        if directory:
            data = (directory / Path(path).name).read_bytes()
        else:
            with urlopen(url, timeout=15) as response:
                data = response.read()
        lines = data.decode().splitlines()
        locations = {marker: [i for i, line in enumerate(lines, 1) if marker in line] for marker in markers}
        assert all(locations.values()), (path, locations)
        result.append({"url": url, "bytes": len(data), "sha256": sha256(data).hexdigest(), "lines": locations})
    return result


def linked_profiles(images):
    """Record text ranges and instructions from the two exact upstream ELF subjects."""
    receipt = HERE.parent / "SEL4-X64-BUILD-SCOPE-01/evidence.json"
    expected = json.loads(receipt.read_text())["profiles"]
    result = {}
    for name, row in expected.items():
        elf = images / f"{name}.elf"
        data = elf.read_bytes()
        assert (len(data), sha256(data).hexdigest()) == (row["elf_bytes"], row["elf_sha256"])
        disassembly = subprocess.check_output(["objdump", "-d", "--disassemble=chooseThread", elf], text=True)
        symbol, = re.findall(r"^([0-9a-f]+) <chooseThread>:", disassembly, re.M)
        lines = [line.strip() for line in disassembly.splitlines() if re.match(r"^[ ]*[0-9a-f]+:", line)]
        instructions = [line.split("\t")[-1] for line in lines]
        assert sum(line.startswith("bsr ") for line in instructions) == 2
        assert any(re.search(r"lea +\-0x3c\(", line) for line in instructions)
        assert any(re.search(r"shl +\$0x6,", line) for line in instructions)
        assert any(re.search(r"shl +\$0x8,", line) for line in instructions)
        assert any("<ksIdleThread>" in line for line in instructions)
        assert any("<switchToThread>" in line for line in instructions)
        result[name] = {
            "elf_sha256": row["elf_sha256"], "elf_bytes": row["elf_bytes"], "start": "0x" + symbol,
            "disassembly": lines, "configuration": row["configuration"],
        }
    return result


def main():
    """Recover scoped references and verify equality to the archived receipt."""
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("--upstream-dir", type=Path)
    args.add_argument("--images", required=True, type=Path)
    args.add_argument("--record", type=Path)
    opts = args.parse_args()
    actual = {"sources": source_files(opts.upstream_dir), "linked": linked_profiles(opts.images),
              "objdump": subprocess.check_output(["objdump", "--version"], text=True).splitlines()[0]}
    if opts.record:
        opts.record.write_text(json.dumps(actual, indent=2, sort_keys=True) + "\n")
    else:
        assert actual == json.loads((HERE / "upstream.json").read_text())
        print("pinned upstream sources and static ELF observations match")


if __name__ == "__main__":
    main()
