"""Independent BootInfo decoder, transaction ledger and evidence mutation checks."""

import hashlib
import json
from pathlib import Path
import re
import struct
import sys

HERE = Path(__file__).resolve().parent
ROW = struct.Struct("<61I")
PINS = json.loads((HERE / "fixture.json").read_bytes())


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def expected(partitioned, base):
    """Derive the wire requests, replies, physical range and cap graph from the plan."""
    caps = {15: ("ram", base, 32768, None)}
    events, addresses = [], []
    peak = 0

    def event(op, src, dst=0, kind=0, bits=0, count=0, code=0):
        events.append((op, src, dst, kind, bits, count, code))

    def descend(slot, ancestor):
        parent = caps[slot][3]
        return parent is not None and (parent == ancestor or descend(parent, ancestor))

    def allocate(src, dest, kind, bits=0, count=1):
        nonlocal peak
        size = {0: 1 << bits, 1: 2048, 2: 16, 4: 32 << bits, 8: 4096, 10: 4096}[kind]
        _, start, capacity, _ = caps[src]
        end = max([start] + [v[1] + v[2] for v in caps.values() if v[3] == src])
        at = (end + size - 1) // size * size
        error = 8 if dest in caps else 10 if at + count*size > start + capacity else 0
        event(1, src, dest, kind, bits, count, error)
        if not error:
            for i in range(count):
                require(dest+i not in caps, "oracle overlap")
                caps[dest+i] = (kind, at+i*size, size, src)
            peak = max(peak, len(caps)-1)
        return start + capacity - end

    def drop(i):
        require(not any(descend(k, i) for k in caps), "oracle live descendant")
        event(2, i)
        del caps[i]

    def empty(*slots):
        for slot in slots:
            require(slot not in caps and 14 not in caps, "oracle residue")
            event(3, slot, 14, code=6)

    def inspect(i):
        require(caps[i][0] == 8, "oracle frame")
        event(4, i)
        addresses.append(caps[i][1])

    def release(owner, slots):
        if partitioned:
            event(5, owner)
            derived = {k for k in caps if descend(k, owner)}
            require(derived == set(slots), "oracle derivation")
            for k in derived:
                del caps[k]
            drop(owner)
        else:
            for k in slots:
                drop(k)

    allocate(15, 0, 0, 15)
    if partitioned:
        allocate(0, 1, 0, 14, 2)
    a, b = (2, 1) if partitioned else (0, 0)
    allocate(a, 9, 1)
    allocate(a, 9, 2)
    drop(9)
    empty(9)
    allocate(b, 3, 8, count=4)
    for i in range(3, 7):
        inspect(i)
    for slot, kind, bits in [(7, 8, 0), (8, 10, 0), (9, 1, 0), (10, 4, 6), (11, 2, 0)]:
        allocate(a, slot, kind, bits)
    inspect(7)
    event(3, 7, 12)
    caps[12] = (*caps[7][:3], 7)
    peak = max(peak, len(caps)-1)
    inspect(12)
    left = allocate(a, 13, 8)
    empty(13)
    release(a, [12, 7, 8, 9, 10, 11])
    empty(*range(7, 13))
    inspect(6)
    release(b, [3, 4, 5, 6])
    empty(*range(1, 7))
    allocate(0, 13, 0, 15)
    drop(13)
    drop(0)
    empty(0, 13)
    require(set(caps) == {15} and left == 4080, "oracle balance")
    return events, addresses, left, peak


def validate(data, revision, mode):
    n = 2 if mode == "dev" else 10000
    meta = json.loads(data["identity.json"])
    require(meta["revision"] == revision and meta["cycles"] == n, "revision")
    require(meta["media"]["kernel"] == PINS["kernel"] and
            meta["media"]["image"] == PINS[mode], "image")
    boot = HERE.parents[1] / "SEL4-X64-BOCHS-BOOT-01"
    tools = json.loads((boot / "evidence.json").read_bytes())["tool_artifacts"]
    require(set(meta["tools"]) >= {"as", "script", "bochs-bin", "grub-mkimage", "genisoimage",
                                  "isoinfo", "vgabios.bin", "BIOS-bochs-latest"} and
            all(tools[k] == v for k, v in meta["tools"].items()), "tool")
    require(meta["media"]["grub_core"] ==
            "fe50cf2fbbd40d1f66d4b56d2ffa2d80811d73a2ac0209f34db4e4dce681b81b", "loader")
    require(hashlib.sha256(data["root.elf"]).hexdigest() == PINS[mode] and
            hashlib.sha256(data["root.elf"].ljust(12*1024**2, b"\0")).hexdigest()
            == meta["media"]["module"], "module")
    for key, file in [("config", "pc99.cfg"), ("script", "observe.rc")]:
        require(hashlib.sha256(data[file]).hexdigest() == meta[key], "capture")
    require(data["observe.rc"] == (
        b'lbreak 0x400000\nlbreak 0x40000c\nc\nr\nsreg\nwritemem "boot.bin" rdi 0x1000\ndelete 1\nc\nr\nsreg\n' +
        f'writemem "state.bin" 0x406000 0x40\nwritemem "rows.bin" 0x406040 {10000*488:#x}\nq\n'.encode()),
        "ranges")
    trace = data["debug.log"].decode(errors="replace")
    require(re.findall(r"(?m)^rip: ([0-9a-f_]+)", trace) == ["00000000_00400000", "00000000_0040000c"]
            and re.findall(r"(?m)^cs:(0x\w+)", trace) == ["0x002b", "0x003b"], "stops")
    page = data["boot.bin"]
    require(len(page) == 4096, "page")
    first, limit = struct.unpack_from("<QQ", page, 40)
    lo, hi = struct.unpack_from("<QQ", page, 152)
    require(0 < lo < hi <= first <= limit-15 and hi-lo <= 128, "slots")
    regions = [struct.unpack_from("<QBB", page, 168+16*i) for i in range(hi-lo)]
    choices = [(i+lo, addr) for i, (addr, bits, dev) in enumerate(regions)
               if dev == 0 and 15 <= bits <= 28 and addr % (1 << bits) == 0]
    require(bool(choices), "ram")
    src, base = choices[0]
    require(struct.unpack("<8Q", data["state.bin"]) ==
            (src, first, n*2, 0, 0, 0, n*65536, 20000*ROW.size+80), "balance")
    plans = [expected(p, base) for p in [0, 1]]
    require(len(data["rows.bin"]) == 2*n*ROW.size, "length")
    for index, values in enumerate(ROW.iter_unpack(data["rows.bin"])):
        g = index//2+1
        p = (g ^ index) & 1
        events, addresses, left, peak = plans[p]
        require(values[:2] == (g, p), "order")
        require(values[2:6] == (1, 1, left, len(events)), "lease")
        require(list(values[6:13]) == addresses, "frames")
        words = values[13:]
        require(not any(words[len(events):]), "padding")
        for word, wanted in zip(words, events):
            fields = tuple((word >> offset) & mask for offset, mask in
                           [(28,15),(24,15),(20,15),(15,31),(11,15),(8,7),(0,255)])
            require(fields[:-1] == wanted[:-1], "request")
            require(fields[-1] == wanted[-1], "reply")
    return dict(cycles_each=n, calls_each=[len(x[0])*n for x in plans],
                peak_live_slots=[x[3] for x in plans], first=first, ram_slot=src, base=base)


def main():
    mode, rev, path = sys.argv[1:]
    require(mode in ("dev", "registered"), "mode")
    data = {name: (Path(path)/name).read_bytes() for name in
            ("identity.json", "root.elf", "pc99.cfg", "observe.rc", "debug.log", "boot.bin", "rows.bin", "state.bin")}
    if mode == "dev":
        require(len(data["rows.bin"]) == 20000*ROW.size and
                not any(data["rows.bin"][4*ROW.size:]), "dev tail")
        data["rows.bin"] = data["rows.bin"][:4*ROW.size]
    result = validate(data, rev, mode)
    if mode == "registered":
        require(len(rev) == 40 and all(c in "0123456789abcdef" for c in rev), "commit")
    rows = data["rows.bin"]
    meta = json.loads(data["identity.json"])
    tests = [("rows.bin", rows[ROW.size:], "length"),
             ("rows.bin", rows+rows[:ROW.size], "length"),
             ("rows.bin", rows[:ROW.size]+rows[:-ROW.size], "order"),
             ("identity.json", json.dumps(dict(meta, revision="stale")), "revision"),
             ("identity.json", json.dumps(dict(meta, media=dict(meta["media"], image="other"))), "image")]
    tests.append(("boot.bin", data["boot.bin"][:40] + bytes(8) + data["boot.bin"][48:], "slots"))
    for name, offset, reason in [("rows.bin", 12, "lease"), ("rows.bin", 44, "frames"),
                                 ("rows.bin", 52, "reply"), ("rows.bin", 55, "request"),
                                 ("state.bin", 40, "balance")]:
        changed = bytearray(data[name])
        changed[offset] ^= 2
        tests.append((name, changed, reason))
    for name, changed, reason in tests:
        try:
            validate(data | {name: changed}, rev, mode)
        except ValueError as exc:
            require(str(exc) == reason, f"wrong rejection {reason}, got {exc}")
        else:
            raise ValueError("accepted mutation")
    print(json.dumps(dict(result, rejected=[reason for _, _, reason in tests])))


if __name__ == "__main__":
    main()
