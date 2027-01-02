"""Prepare the unmodified upstream capacity-128 kernel and generated user ABI."""

import hashlib
import json
from pathlib import Path
import runpy
import sys
import tarfile

HERE = Path(__file__).resolve().parent
RT = HERE.parents[1]
PAIR = RT / "PC99-TWO-READY-QUEUE-01"
BUILD = RT / "SEL4-X64-BUILD-SCOPE-01"
BOOT = RT / "SEL4-X64-BOCHS-BOOT-01"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def load(path):
    return json.loads(path.read_bytes())


def prepare(src, tools, root):
    profile = load(BUILD / "evidence.json")
    assert digest(src) == profile["source_archive_sha256"]
    helper = runpy.run_path(str(BUILD / "check.py"))
    commands, env, versions = helper["tools"](tools)
    for name, entry in profile["tools"].items():
        assert versions[name]["sha256"] == entry["sha256"]
    root.mkdir()
    with tarfile.open(src) as tar:
        tar.extractall(root, filter="data")
    source = root / ("seL4-" + profile["upstream_kernel_revision"])
    pair = runpy.run_path(str(PAIR / "check.py"))
    build, config = pair["configurations"](root, source, commands, env, 128, load(RT / pair["DEFAULT"]))
    prior = load(PAIR / "raw-observation.json")
    assert config == prior["configs"]["128"]
    kernel = digest(build / "kernel.elf")
    assert kernel == prior["runs"]["capacity128-yield"]["sha256"]["kernel"]
    print(json.dumps(dict(kernel=kernel, config=digest(build / "gen_config/kernel/gen_config.json"))))


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("assertions required")
    prepare(*(Path(arg).resolve() for arg in sys.argv[1:]))
