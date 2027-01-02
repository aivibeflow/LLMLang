"""Validate a contiguous prefix without trusting producer totals or executing the guest."""

from hashlib import sha256
import json
from pathlib import Path
import runpy
import struct
import sys

HERE = Path(__file__).resolve().parent
OLD = HERE.parent / "OS-02-ALLOC-01"
ORACLE = runpy.run_path(str(OLD / "check.py"))["expected"]
PINS = json.loads((HERE / "pins.json").read_bytes())
TOOLS = json.loads((HERE.parents[1] / "SEL4-X64-BOOT-QUALIFICATION-01/evidence.json").read_bytes())
HEADER, PAIR, FOOTER = 4284, 740, 252


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def unique(items):
    require(len(items) == len(dict(items)), "duplicate key")
    return dict(items)


def subject(identity, rev, n):
    meta = json.loads(identity, object_pairs_hook=unique)
    require(meta["revision"] == rev and meta["count"] == n, "subject")
    m = meta["media"]
    module = ("29fcd5be534d91739f40433a2210a30c9b6c39f894b1067b9226529e49754d0c" if n == 32
              else "3d84d11ddbe87aa16a98b13cd9ec179545c8d3ad6fbf2f1dffd8d121e4bf62cf")
    require(m["kernel"] == PINS["kernel"] and m["image"] == PINS[str(n)]
            and m["module"] == module and meta["config"] == PINS["config"]
            and m["grub_core"] == "fe50cf2fbbd40d1f66d4b56d2ffa2d80811d73a2ac0209f34db4e4dce681b81b",
            "image")
    expected = {k: TOOLS["tools_sha256"][k] for k in
                ("genisoimage", "isoinfo", "grub-mkimage", "qemu", "bios")}
    require(meta["tools"] == expected, "tools")
    args = meta["argv"].copy()
    for i in (0, 2, 4, -4):
        args[i] = Path(args[i]).name
    require(args == ("qemu-system-x86_64 -L qemu -bios bios-256k.bin -machine pc,accel=tcg "
                     "-cpu max -m 256M -smp 1 -display none -vga none -monitor none -nic none "
                     "-no-reboot -serial file:serial.log -boot d -cdrom pc99.iso -S -gdb stdio").split(),
            "profile")


def boot(page):
    lo, hi = struct.unpack_from("<QQ", page, 152)
    first, limit = struct.unpack_from("<QQ", page, 40)
    require(0 < lo < hi <= first <= limit-15 and hi-lo <= 128, "slot bounds")
    for slot in range(lo, hi):
        addr, bits, device = struct.unpack_from("<QBB", page, 168 + 16*(slot-lo))
        if not device and bits >= 15:
            require(bits <= 28 and addr % (1 << bits) == 0, "region")
            return slot, first, addr
    raise ValueError("no region")


def verify_row(raw, g, policy, plan):
    requests, addresses, left, peak = plan
    head = struct.unpack_from("<13I", raw)
    require(head[:2] == (g, policy), "order")
    require(head[2:6] == (1, 1, left, len(requests)), "loan")
    require(head[6:] == tuple(addresses), "addresses")
    for i, (op, src, dst, kind, size, count, result) in enumerate(requests):
        word, = struct.unpack_from("<I", raw, 52 + 4*i)
        require(word >> 8 == (op << 20 | src << 16 | dst << 12 | kind << 7 | size << 3 | count),
                "request")
        require(word & 255 == result, "reply")
    require(not any(raw[52 + 4*len(requests):]), "padding")
    return len(requests), peak


def audit(identity, data, rev, n):
    previous = sha256(identity).digest()
    cursor = last = verified = 0
    stats = dict(required=n, verified=0, complete=False, status="unverified")

    def frame(length, address):
        nonlocal previous, cursor, last
        raw = data[cursor:cursor+length]
        require(len(raw) == length, "truncated")
        require(sha256(previous + raw[:-32]).digest() == raw[-32:], "chain")
        previous = raw[-32:]
        cursor += length
        t, = struct.unpack_from("<Q", raw)
        require(t > last, "clock")
        last = t
        pc, flags, cs = struct.unpack_from("<QII", raw, 136)
        require(pc == address and cs in (0x2b, 0x3b), "stop")
        return raw[8:156], raw[156:-32]

    try:
        subject(identity, rev, n)
        _, page = frame(HEADER, 0x400000)
        start = last
        src, first, base = boot(page)
        plans = [ORACLE(p, base) for p in (0, 1)]
        stats.update(source=src, first=first, base=base, calls=[0, 0], peak=[0, 0])
        for g in range(1, n+1):
            regs, payload = frame(PAIR, 0x402144 if n == 32 else 0x402147)
            require(struct.unpack_from("<Q", regs, 8)[0] == g+1, "generation")
            state = struct.unpack_from("<8Q", payload)
            require(state == (src, first, 2*g, 0, 0, 0, 65536*g, 4880080), "balance")
            transaction = {}
            for pos in range(2):
                policy = (g+pos) % 2
                row = payload[64+244*pos:308+244*pos]
                transaction[policy] = verify_row(row, g, policy, plans[policy])
            for policy, (calls, peak) in transaction.items():
                stats["calls"][policy] += calls
                stats["peak"][policy] = max(stats["peak"][policy], peak)
            verified = g
            stats.update(verified=g, prefix_bytes=cursor, prefix_hash=previous.hex(),
                         pair_ns=last-start)
        _, final = frame(FOOTER, 0x40000c)
        require(struct.unpack("<8Q", final) == state, "terminal balance")
        require(cursor == len(data), "trailing")
        stats.update(complete=True, status="ok", digest=previous.hex(), capture_ns=last-start)
    except (ValueError, KeyError, TypeError, IndexError, AttributeError) as exc:
        stats.update(status=str(exc), verified=verified)
    return stats


if __name__ == "__main__":
    mode, rev, path = sys.argv[1:]
    require(mode in ("dev", "registered"), "mode")
    if mode == "registered":
        require(len(rev) == 40 and all(x in "0123456789abcdef" for x in rev), "revision")
    out = Path(path)
    result = audit((out/"identity.json").read_bytes(), (out/"pairs.bin").read_bytes(),
                   rev, 32 if mode == "dev" else 10000)
    print(json.dumps(result))
    sys.exit(0 if result["complete"] else 1)
