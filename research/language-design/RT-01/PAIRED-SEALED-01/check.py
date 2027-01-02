"""Reproduce public controls and check the structure of the sealed receipt."""
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
TASKS = ROOT / "agent-test-tasks"
ORACLE = HERE.parent / "CONTRACT-ONLY-PUBLIC-ORACLES-01"
BASE = "45563ba0408379ec63b2430055c9bbe4d0b5189b"


def require(ok):
    if not ok:
        raise ValueError("calibration mismatch")


def run(*args):
    return subprocess.check_output([sys.executable, "-B", *args], cwd=ROOT)


def pinned(path):
    return subprocess.check_output(["git", "show", f"{BASE}:{path.relative_to(ROOT)}"], cwd=ROOT)


def inspect_packet(root, expected):
    require(not root.is_symlink() and set(root.iterdir()) == {root / k for k in expected})
    for name, data in expected.items():
        path = root / name
        require(path.is_file() and not path.is_symlink() and path.stat().st_nlink == 1)
        require(path.read_bytes() == data)


def controls():
    exporter = TASKS / "assignment.py"
    for path in [exporter, *ORACLE.glob("*.py"), TASKS / "examples/FORMAL-RULES.md"]:
        require(path.read_bytes() == pinned(path))
    packets = {}
    with TemporaryDirectory() as tmp:
        for n in range(1, 70):
            task = f"T{n:02}"
            source, = (TASKS / "examples").glob(task + "-*.md")
            require(source.read_bytes() == pinned(source))
            for stage in (range(1, 6) if n == 30 else [0]):
                key = f"{task}-{stage}" if stage else task
                root = Path(tmp) / key
                args = [exporter, task]
                if n >= 56:
                    run(*args, "--prepare", root)
                    project, = re.findall(r"\]\(projects/([a-z]+\.(?:py|json))\)", source.read_text())
                    expected = {project: pinned(TASKS / "examples/projects" / project)}
                    brief = run(*args).split(b"\n\n## Frozen project")[0] + b"\n"
                    require(brief.count(b"### Supplied contract") == n % 2)
                else:
                    root.mkdir()
                    brief = run(*args, *(["--release", str(stage)] if stage else []))
                    (root / "brief.md").write_bytes(brief)
                    expected = {}
                expected["brief.md"] = brief
                inspect_packet(root, expected)
                for marker in (b"secret.md", b"**Independent check.", b"**Contract obligations.", b"]("):
                    require(marker not in brief)
                if stage:
                    rows = [line for line in source.read_bytes().splitlines() if re.match(rb"^\| [1-5] \|", line)]
                    require(len(rows) == 5 and b"**Examples." not in brief)
                    require([row in brief for row in rows] == [i < stage for i in range(5)])
                packets[key] = {k: sha256(v).hexdigest() for k, v in expected.items()}
        for mutation in ("extra", "replace", "link", "missing"):
            root = Path(tmp) / mutation
            root.mkdir()
            item = root / "brief.md"
            if mutation == "extra":
                item.write_bytes(b"ok")
                (root / "answers").touch()
            elif mutation == "replace":
                item.write_bytes(b"wrong")
            elif mutation == "link":
                item.symlink_to(Path(tmp) / "extra/brief.md")
            try:
                inspect_packet(root, {"brief.md": b"ok"})
            except ValueError:
                continue
            raise AssertionError(mutation)
    receipt = run(ORACLE / "check.py")
    require(receipt == pinned(ORACLE / "evidence.json"))
    return {"packets": packets, "development_sha256": sha256(receipt).hexdigest()}


def audit(data):
    require(set(data) == {"baseline", "pairs", "archive_sha256", "protocol"})
    require(data["baseline"] == BASE and data["protocol"] == (HERE / "protocol.sha").read_text().strip())
    require(re.fullmatch("[a-f0-9]{64}", data["archive_sha256"]))
    require(list(data["pairs"]) == [f"T{i}-T{i+1}" for i in range(56, 70, 2)])
    ids = set()
    hashes = set()
    for row in data["pairs"].values():
        require(set(row) == {"commitments", "controls", "starter_checks", "clean", "faulty"})
        require(row["controls"] == [10, 10] and row["starter_checks"] == 20)
        require(row["clean"] == row["faulty"] == 5 and len(row["commitments"]) == 10)
        for uid, digest in row["commitments"]:
            require(re.fullmatch("[a-f0-9]{32}", uid) and uid not in ids)
            require(re.fullmatch("[a-f0-9]{64}", digest) and digest not in hashes)
            ids.add(uid)
            hashes.add(digest)


if __name__ == "__main__":
    audit(json.loads((HERE / "aggregate.json").read_bytes()))
    print(json.dumps(controls(), indent=2, sort_keys=True))
