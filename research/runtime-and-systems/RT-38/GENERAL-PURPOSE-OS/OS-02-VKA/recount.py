"""Read the archived attempt only. No boot, network or external tool bundle."""
import gzip
import hashlib
import json
from pathlib import Path
import tempfile

from audit import verify
from check import require

raw = Path("raw")
revision = "782c7719e9074a2ef48acd11d4e93cc2b82c73b5"
tree = "4fa41959b88ce5c685bdaf2e9bee416320e15138"
serial = gzip.decompress((raw / "serial.log.gz").read_bytes())
for line in (raw / "SHA256SUMS").read_text().splitlines():
    digest, name = line.split()
    data = serial if name == "serial.log" else (raw / name).read_bytes()
    require(hashlib.sha256(data).hexdigest() == digest, name)


def read(name):
    return json.loads((raw / name).read_text())


pre = read("preflight.json")
require((pre["revision"], pre["tree"], pre["status"]) ==
        (revision, tree, "## HEAD (no branch)"), "checkout")
available = min(pre["host_available"], pre["cgroup_limit"] - pre["cgroup_current"])
require(available >= 5 * 2**30 and pre["disk_free"] >= 64 * 2**20, "capacity")
require(read("identity.json") == dict(read("prepare.stdout"), revision=revision), "identity")
require(read("identity.json")["pins"] == json.loads(Path("pins.json").read_text()), "pins")
stop = read("stop.json")
require(stop["reason"] == "marker" and stop["exit"] == 0, "stop")
commands = [json.loads(s) for s in (raw / "commands.jsonl").read_text().splitlines()]
require([(c["argv"][4], c["exit"]) for c in commands] ==
        [("prepare.py", 0), ("collect.py", 0), ("audit.py", 0)], "commands")
with tempfile.TemporaryDirectory() as tmp:
    log = Path(tmp) / "serial.log"
    log.write_bytes(serial)
    verify(log)
lines = serial.decode().splitlines()
rows = [s.split() for s in lines if s.startswith("VKA ")]
latest = {}
for i, row in enumerate(rows, 1):
    latest[row[1]] = list(map(int, row[11:]))
    if row[2] in ("pending", "helper_cleanup", "inspect"):
        print(i, row[2], [sum(column) for column in zip(*latest.values())])
    if row[2] == "lend":
        print("loan", row[1], "child slot parent untyped frame cookie address", *row[4:11])
print("startup allocation messages", sum("Failed to allocate object" in s
                                         for s in lines[:lines.index("Starting test suite sel4test")]))
print("serial bytes", len(serial), "rows", len(rows), "command ns",
      sum(c["elapsed_ns"] for c in commands), "guest wrapper ns", stop["elapsed_ns"])
print("available bytes", available, "free disk", pre["disk_free"])
print((raw / "audit.stdout").read_text(), end="")
