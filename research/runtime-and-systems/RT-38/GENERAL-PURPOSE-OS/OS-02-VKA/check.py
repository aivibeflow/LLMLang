"""Development checks for the unoptimised upstream ELF or one complete guest log."""
import re
import subprocess
import sys
from pathlib import Path


def require(condition, message):
    if not condition:
        raise ValueError(message)


def elf(path):
    symbols = subprocess.check_output(["nm", path], text=True).split()
    for name in ("TEST_DOMAINVKA0001", "allocman_make_vka", "allocman_utspace_free"):
        require(symbols.count(name) == 1, name)
    for function, sequence in {
        "domain_vka": "create_helper_process create_helper_process issue issue settle "
                      "cleanup_helper start_helper wait_for_helper settle cleanup_helper",
        "issue": "vka_alloc_untyped vka_cspace_make_path vka_cspace_alloc_path "
                 "vka_untyped_retype seL4_X86_Page_GetAddress seL4_CapRights_new vka_cnode_copy",
        "settle": "vka_cnode_delete vka_cnode_delete vka_cspace_free_path "
                  "vka_cnode_delete vka_cspace_free_path vka_utspace_free",
        "inspect_frame": "seL4_X86_Page_GetAddress",
    }.items():
        code = subprocess.check_output(["objdump", "-d", "--disassemble=" + function, path], text=True)
        calls = re.findall(r"\bcall\s+\w+ <([^>]+)>", code)
        filtered = [c for c in calls if c not in {"event", "_test_abort", "_test_fail", "sel4test_get_result"}]
        require(filtered == sequence.split(), (function, filtered))


def trace(path):
    rows = [line.split() for line in Path(path).read_text().splitlines() if line.startswith("VKA ")]
    start = "allocate slot retype address lend".split()
    end = "cancel delete_frame return_frame_slot delete_untyped return_ut_slot return_cookie helper_cleanup".split()
    expected = [(g, op) for g, ops in ((1, start), (2, start + ["pending"]),
                                      (1, end), (2, ["inspect"] + end)) for op in ops]
    require(len(rows) == len(expected), "missing or extra receipts")
    identities, frames, addresses = {}, {}, {}
    # Outstanding sets are derived solely from the operation sequence.
    live = {1: set(), 2: set()}
    grant = {"allocate": {"memory", "ut_slot", "ut"}, "slot": {"frame_slot"},
             "retype": {"frame"}, "lend": {"lease", "child_slot"}}
    release = dict(cancel="lease", delete_frame="frame", return_frame_slot="frame_slot",
                   delete_untyped="ut", return_ut_slot="ut_slot", return_cookie="memory",
                   helper_cleanup="child_slot")
    for row, (g, op) in zip(rows, expected):
        require(row[:4] == ["VKA", str(g), op, "0"], row)
        child, dest, parent, ut, frame, cookie, addr, *balance = map(int, row[4:])
        require(min(child, dest, parent, ut) > 0 and child != parent, row)
        key = child, dest, parent, ut, cookie
        require(identities.setdefault(g, key) == key, row)
        if op == "slot":
            require(frame > 0, row)
            frames[g] = frame
        if op == "address":
            require(addr >= 0 and addr % 4096 == 0, row)
            addresses[g] = addr
        require((frame, addr) == (frames.get(g, 0), addresses.get(g, 0)), row)
        live[g].update(grant.get(op, ()))
        if op in release:
            live[g].remove(release[op])
        require(balance == [4096 * ("memory" in live[g])] +
                [int(k in live[g]) for k in ("ut_slot", "frame_slot", "frame", "lease", "child_slot")], row)
        if op == "pending":
            require(identities[1][2] == parent and identities[1][0] != child, row)
            require(len({identities[1][3], ut, frames[1], frame, child, identities[1][0]}) == 6, row)
            require(addresses[1] != addr and all("lease" in s for s in live.values()), row)
        if op == "inspect":
            require(not live[1] and "lease" in live[2], row)
    require(not any(live.values()), "unsettled resources")


if __name__ == "__main__":
    {"elf": elf, "trace": trace}[sys.argv[1]](sys.argv[2])
    print(sys.argv[1], "ok")
