"""Package the raw build and interruption records, including partial output."""
from hashlib import sha256
import json
from pathlib import Path
import sys

root = Path(sys.argv[1])
names = ["dry-run.log","start","end","start.mem","end.mem","deps.log","gate.start","gate.end","gate.log","prepare.json",
         "witness.before","post/after-rules.json","post/read/before.json","post/read.log","post/read.exit",
         "resume.mem","post/targets.mem"]
for command in ["cache","runtime","rules","proof-hygiene","proof-modularity","parser","prepare","refutation",
                "resume","witness","extension","compose","post/available","post/targets"]:
    names.extend([command+".exit",command+".log"])
    if command in ("resume","witness","extension","compose","post/available","post/targets"):
        names.extend([command+".start",command+".end"])
files = {}
for name in names:
    raw = (root/name).read_bytes()
    files[name] = dict(sha256=sha256(raw).hexdigest(),text=raw.decode())
limits = {key:(Path("/sys/fs/cgroup")/key).read_text().strip() for key in ("cpu.max","memory.max")}
print(json.dumps(dict(files=files,limits=limits),sort_keys=True))
