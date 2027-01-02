"""Build, run the measured CLI, replay declarations and compile negative controls."""
from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory
import gzip
import json
import os
import subprocess
import sys


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


out = Path(sys.argv[1])
out.mkdir(exist_ok=True)
lean = Path(os.environ["LEAN"]).resolve(strict=True)
checker = lean.with_name("leanchecker")
files = [Path("../SAT-EXECUTABLE-01/Search.lean"),
         Path("../SAT-CDCL-01/CDCL.lean"), Path("../SAT-CDCL-01/Watches.lean"),
         Path("Scheduled.lean"), Path("Certificates.lean"), Path("Main.lean")]
sources = {p.stem: digest(p) for p in files}
assert list(sources.values())[:3] == [
    "cf12e9000bcc52ea43d36ba5e0dbd02c9796f7baf8ccca0167e6493ac2fe647f",
    "8fa39332da38f1a7c99d236dfc7cfe83156d8e1e1f1132cadbcd51c55ab456aa",
    "148bb7e5a3997ea6da0b4908cfe476eae2036dace88ab853107547feb1e5b86a"]
assert digest(lean) == "db7f559d05795e7af52e42bc966c90240a39dcb9712161c54c97afa546e20c00"
assert digest(checker) == "2b2ff08805ace61c935b023f8114ac3f7f1d3bc79cb4e8c47ef7801a5af58798"
protocol = "468841c37bc953d4afc3a7e1686ab821306dd6fc"
mutations = {
    "priority": ("| .unit _ => true", "| .unit _ => false"),
    "deletion": ("!(pos t).all", "(pos t).all"),
    "descent": ("termination_by (pool d).length", "termination_by 0"),
}

with TemporaryDirectory() as work:
    def run(*args):
        p = subprocess.run(args, cwd=work, env={"PATH": f"{lean.parent}:/usr/bin:/bin",
                           "LC_ALL": "C", "LEAN_PATH": work}, stdout=subprocess.PIPE,
                           stderr=subprocess.STDOUT)
        return p.returncode, p.stdout

    record = {"sources": sources, "lean": digest(lean), "leanchecker": digest(checker),
              "protocol": protocol}
    for p in files:
        (Path(work) / p.name).write_bytes(p.read_bytes())
        if p.stem == "Main":
            continue
        artifact = p.with_suffix(".olean").name
        status, stdout = run(lean, "-DwarningAsError=true", "-o", artifact, p.name)
        if status or b"sorryAx" in stdout:
            raise RuntimeError(stdout)
        record[p.stem] = [status, stdout.decode().splitlines(), digest(Path(work) / artifact)]

    status, raw = run(lean, "--run", "Main.lean")
    (out / "raw.jsonl.gz").write_bytes(gzip.compress(raw, mtime=0))
    if status:
        raise RuntimeError(raw[-1000:])
    for p in files[:-1]:
        code, log = run(checker, "--verbose", p.stem)
        if code:
            raise RuntimeError(log)
        record[p.stem].extend([code, log.decode().splitlines()])
    original = Path("Scheduled.lean").read_text()
    for key, (old, new) in mutations.items():
        assert original.count(old) == 1
        target = Path(work) / "Wrong.lean"
        target.write_text(original.replace(old, new))
        code, log = run(lean, target.name)
        record[key] = [digest(target), code, log.decode().splitlines()]
        if code != 1 or b"error:" not in log:
            raise RuntimeError(log)

(out / "proof.json").write_text(json.dumps(record, sort_keys=True, indent=2) + "\n")
(out / "binding.json").write_text(json.dumps({
    "protocol": protocol, "producer": digest(Path("collect.py")),
    "proof": digest(out / "proof.json"), "command": ["lean", "--run", "Main.lean"],
    "status": status, "stdout": sha256(raw).hexdigest()
}, sort_keys=True, indent=2) + "\n")
