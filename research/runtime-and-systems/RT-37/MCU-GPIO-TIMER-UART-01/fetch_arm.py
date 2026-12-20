"""Populate the pinned source directories required for the STM32 GPIO pilot."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import subprocess
from urllib.request import urlopen

from stm32_build import SDK_REVISIONS

MANIFEST = Path(__file__).resolve().parent.parent / "MCU-TARGET-MANIFESTS-01" / "manifests.json"
VENDOR = "STMicroelectronics"
HEADERS = {
    "f1": ("cmsis_compiler.h", "cmsis_gcc.h", "cmsis_version.h", "core_cm3.h", "mpu_armv7.h"),
    "f4": ("cmsis_compiler.h", "cmsis_gcc.h", "cmsis_version.h", "core_cm4.h",
           "mpu_armv7.h", "cachel1_armv7.h"),
}


def read(url, target, expected=None):
    """Save a vendor file from a pinned revision and record its byte digest."""
    with urlopen(url, timeout=20) as source:
        data = source.read()
    digest = sha256(data).hexdigest()
    assert expected is None or digest == expected, (url, digest, expected)
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_bytes(data)
    return digest


def checkout(directory, repository, revision):
    """Fetch an exact SDK gitlink into its own scratch repository."""
    directory.mkdir(parents=True, exist_ok=True)

    def git(*args, check=True):
        return subprocess.run(["git", "-C", str(directory), *args], check=check,
                              capture_output=True, text=True, timeout=60)

    git("init", "-q")
    if git("rev-parse", "HEAD", check=False).stdout.strip() != revision:
        git("-c", "gc.auto=0", "fetch", "--depth=1",
            f"https://github.com/{VENDOR}/{repository}.git", revision)
        git("checkout", "--detach", "-q", revision)
    assert git("rev-parse", "HEAD").stdout.strip() == revision
    assert not git("status", "--porcelain=v1").stdout
    return revision


def fetch(root):
    """Prepare both device profiles using the exact vendor manifest revisions."""
    sources = json.loads(MANIFEST.read_text())["sources"]
    jobs = {}
    with ThreadPoolExecutor(max_workers=6) as pool:
        for family, revisions in SDK_REVISIONS.items():
            target = root / f"stm32-{family}"
            repos = (f"cmsis_device_{family}", f"stm32{family}xx_hal_driver")
            for name, repo, revision in zip(("device", "hal"), repos, revisions, strict=True):
                jobs[f"{family}/{name}"] = pool.submit(checkout, target / name, repo, revision)
            for suffix in ("layout.ld", "startup.s"):
                name = f"{family}-{suffix}"
                item = sources[name]
                jobs[name] = pool.submit(read, item["url"], root / name, item["sha256"])
            cube = sources[f"{family}-startup.s"]["url"].split("/Projects/", 1)[0]
            for name in HEADERS[family]:
                path = f"Drivers/CMSIS/Include/{name}"
                jobs[f"{family}/{path}"] = pool.submit(read, f"{cube}/{path}", target / "common" / path)
        return {name: job.result() for name, job in sorted(jobs.items())}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    args = parser.parse_args()
    print(json.dumps(fetch(args.root), indent=2))
