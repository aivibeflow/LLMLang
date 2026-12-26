"""Reconcile the interrupted boot from archived observations only."""

import gzip
from hashlib import sha256
import json
from pathlib import Path
import re
import struct

HERE = Path(__file__).resolve().parent
RAW = HERE / "raw"


def read(name):
    data = (RAW / name).read_bytes()
    return gzip.decompress(data) if name.endswith(".gz") else data


def require(condition, field):
    if not condition:
        raise ValueError(field)


def recount():
    for name, digest in json.loads(read("digests.json")).items():
        require(sha256((RAW / name).read_bytes()).hexdigest() == digest, name)
    before = json.loads(read("preflight.json"))
    for name, digest in before["inputs"].items():
        require(sha256((HERE / name).read_bytes()).hexdigest() == digest, name)
    commands = list(map(json.loads, read("commands.jsonl").splitlines()))
    require([c["exit"] for c in commands] == [0, 124], "exits")
    require([c["command"][1] for c in commands] == ["300", "3600"], "deadlines")
    require(commands[1]["command"][5:7] == ["registered", before["revision"]], "subject")
    print("elapsed ns", [c["elapsed_ns"] for c in commands],
          "sum", sum(c["elapsed_ns"] for c in commands))
    meta = json.loads(read("identity.json"))
    pins = json.loads((HERE / "fixture.json").read_bytes())
    require(meta["revision"] == before["revision"] and meta["cycles"] == 10000, "identity")
    require(meta["media"]["image"] == pins["registered"] and
            meta["media"]["kernel"] == pins["kernel"], "images")
    require(json.loads(read("prepare.stdout.gz")) ==
            {key: pins[key] for key in ("config", "kernel")}, "build")
    for key, name in [("config", "pc99.cfg"), ("script", "observe.rc")]:
        require(meta[key] == sha256(read(name)).hexdigest(), key)
    debug = read("debug.log.gz")
    require(re.findall(rb"(?m)^rip: ([0-9a-f_]+)", debug) == [b"00000000_00400000"], "entry")
    page = read("boot.bin.gz")
    require(len(page) == 4096, "BootInfo")
    lo, hi = struct.unpack_from("<QQ", page, 152)
    first, limit = struct.unpack_from("<QQ", page, 40)
    require(0 < lo < hi <= first <= limit-15 and hi-lo <= 128, "capacity")
    eligible = []
    for cap in range(lo, hi):
        addr, bits, device = struct.unpack_from("<QBB", page, 168+16*(cap-lo))
        if not device and bits >= 15:
            eligible.append((cap, addr, bits))
    print("untyped descriptors", hi-lo, "first free slot", first,
          "eligible", len(eligible), "first eligible", eligible[0])
    bochs = read("bochs.log.gz")
    require(b"Received SIGHUP" in bochs, "termination")
    pc = int(re.findall(rb"RIP=([0-9a-f]+)", bochs)[-1], 16)
    start, end = [int(line.split()[0], 16) for line in read("symbols.txt").splitlines()]
    require(start <= pc < end, "terminal instruction")
    print("terminal RIP", hex(pc), "no terminal user marker")


if __name__ == "__main__":
    recount()
