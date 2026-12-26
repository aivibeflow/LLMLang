"""Shared input identities only. No dispatch or verdict code."""

from hashlib import sha256
import json
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
CLIENT = HERE.parent / "OS-07-ELF-01"
BUILD = HERE.parents[1] / "SEL4-X64-BUILD-SCOPE-01"


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def identify(revision, archive):
    def git(*args):
        return subprocess.check_output(["git", *args], cwd=HERE)

    if git("rev-parse", "HEAD").decode().strip() != revision:
        raise ValueError("wrong HEAD")
    cfg = json.loads((HERE / "fixture.json").read_bytes())
    client = json.loads((CLIENT / "fixture.json").read_bytes())
    upstream = json.loads((BUILD / "evidence.json").read_bytes())
    frozen = [CLIENT / name for name in ("client.s", "fixture.json", "audit.py",
                                         "pin.py", "raw/first.jsonl")]
    frozen += [BUILD / name for name in ("check.py", "evidence.json", "packages.json")]
    hashes = {}
    for path in frozen + [HERE / name for name in (
            "fixture.json", "protocol.md", "inputs.py", "run.py", "check.py")]:
        label = path.relative_to(HERE.parents[4]).as_posix()
        ref = cfg["base"] if path in frozen else revision
        if git("show", f"{ref}:{label}") != path.read_bytes():
            raise ValueError(label)
        hashes[label] = digest(path)
    for tool in ("nm", "objdump"):
        if digest(Path("/usr/bin") / tool) != cfg[tool]:
            raise ValueError(tool)
    if digest(archive) != upstream["source_archive_sha256"]:
        raise ValueError("source")
    return cfg, client, upstream, {"revision": revision, "inputs": hashes,
                                  "archive": digest(archive), "wheel": client["wheel_digest"]}
