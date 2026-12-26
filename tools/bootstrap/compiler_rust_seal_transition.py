"""Cross-check two completed hosted Rust seed rebuilds across a proof-only archive change."""
import argparse
import json
from pathlib import Path
import subprocess

from rust_seed_rebuild import digest, inventory


def read(root):
    build = root / "build"
    report = json.loads((build / "rebuild.json").read_bytes())
    raw = (build / "entry.json").read_bytes()
    entry = json.loads(raw)
    files = inventory(root / "bundle")
    assert entry["version"] == "checked-archive-v1" and entry["callable_emission"]
    assert entry["bundle"]["profile"] == "llmlang.stage0.linux-x86_64.checked-unified.v1"
    assert entry["bundle"]["package"] == report["package"]
    assert entry["bundle"]["dependencies"] == report["providers"]
    assert report["entry"] == digest(raw) and entry["files"] == files
    assert report["files"] == len(files)
    assert report["members"] == len(entry["members"]) == 35
    assert report["selection"] == digest((root / "selection.json").read_bytes())
    assert entry["rust_sha256"] == digest((build / "seed.rs").read_bytes())
    assert report["handoff"] == digest((build / "runtime.json").read_bytes())
    return entry, report


def check(root, other, report):
    build = root / "build"
    binaries = ("stage1", "stage2/stage2", "stage3/stage3")
    for name, link in zip(binaries, report["links"], strict=True):
        binary = build / name
        assert digest(binary.read_bytes()) == link["binary"]
        for source, expected in link["inputs"].items():
            assert digest((binary.parent / source).read_bytes()) == expected
        for directory, accepted in ((root, True), (other, False)):
            result = subprocess.run([binary, directory / "bundle"], env={}, cwd=build, input=b"",
                                    capture_output=True, timeout=1800)
            if accepted:
                assert result.returncode == 0 and len(result.stdout) == report["owned_bytes"] > 0
                assert digest(result.stdout) == report["owned_sha256"]
            else:
                assert result.returncode == 1 and not result.stdout, (binary, directory)


def compare(before, after):
    old, prior = read(before)
    new, current = read(after)
    assert prior["selection"] == current["selection"]
    assert old.keys() == new.keys()
    assert {k for k in old if old[k] != new[k]} == {"files", "rust_sha256"}
    assert old["bundle"] == new["bundle"] and old["members"] == new["members"]
    assert old["files"].keys() == new["files"].keys()
    changes = {key: [value, new["files"][key]] for key, value in old["files"].items()
               if value != new["files"][key]}
    assert set(changes) == {"stdlib/verification_" + table + suffix
                            for table in ("obligations", "runs") for suffix in (".dump", ".index.pb")}
    check(before, after, prior)
    check(after, before, current)
    assert read(before) == (old, prior) and read(after) == (new, current)
    return dict(files=changes, previous=prior, current=current)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("before", "after"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires assertions")
    print(json.dumps(compare(args.before.resolve(), args.after.resolve()), indent=2, sort_keys=True))
