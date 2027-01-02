"""Recheck an exact archived copy loop with separate frame and progress rules."""

import argparse
from hashlib import sha256
import json
from os import environ
from pathlib import Path
import platform
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
LANG = ROOT / "research/language-design/RT-01"
OPERATIONAL = LANG / "T42-OPERATIONAL-COPY-01"
PIN = "1751c96762252ae6f74bdc1bd838ae0cbd4e0b79"
FILES = {
    "Copy": LANG / "T42-RANGE-COPY-QUALIFICATION-01/Copy.lean",
    "Operational": OPERATIONAL / "Operational.lean",
    "Subject": OPERATIONAL / "Subject.lean",
    "Rules": HERE / "Rules.lean",
    "CopyCase": HERE / "CopyCase.lean",
}


def pinned(path):
    """Bind the operational inputs to exact Git objects before replay."""
    raw = path.read_bytes()
    assert raw == subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    return raw


def main():
    """Replay the original translation, then check the generic rules on those exact subjects."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("lean", type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    previous = pinned(OPERATIONAL / "evidence.json")
    pinned(OPERATIONAL / "run.py")
    pinned(LANG / "T42-TYPED-COPY-REPLAY-01/evidence.json")
    model_bytes = {name: path.read_bytes() if path.parent == HERE else pinned(path) for name, path in FILES.items()}
    observations = json.loads(previous)
    assert sha256(args.lean.read_bytes()).hexdigest() == observations["lean_sha256"]
    with TemporaryDirectory(prefix="llmlang-loop-rules-") as temporary:
        directory = Path(temporary)
        reproduced = subprocess.run([
            "python3", "-B", str(OPERATIONAL / "run.py"), args.lean, "--generated", directory / "generated.lean",
        ], check=True, capture_output=True, timeout=120)
        assert not reproduced.stderr and reproduced.stdout == previous
        assert (directory / "generated.lean").read_bytes() == model_bytes["Subject"]
        for name, raw in model_bytes.items():
            (directory / f"{name}.lean").write_bytes(raw)
        env = environ | {"LEAN_PATH": str(directory), "LC_ALL": "C"}
        axiom_reports = {}
        for name in FILES:
            result = subprocess.run([args.lean, "-DwarningAsError=true", "-o", f"{name}.olean", f"{name}.lean"],
                                    cwd=directory, env=env, check=True, capture_output=True, text=True, timeout=45)
            assert not result.stderr
            axiom_reports[name] = result.stdout.splitlines()
    assert len(axiom_reports["Rules"]) == 4 and len(axiom_reports["CopyCase"]) == 12
    for report in (line for module in axiom_reports.values() for line in module):
        if "[" in report:
            assert set(report.partition("[")[2].rstrip("]").split(", ")) <= {"propext", "Classical.choice", "Quot.sound"}
        else:
            assert report.endswith("does not depend on any axioms"), report
    print(json.dumps({
        "base_revision": PIN, "python": platform.python_version(),
        "lean_version": observations["lean_version"], "lean_sha256": observations["lean_sha256"],
        "operational_receipt_sha256": sha256(previous).hexdigest(),
        "source_server_revision": observations["source_server_revision"], "subjects": observations["subjects"],
        "archived_matcher_refusals": observations["declined"],
        "sources_sha256": {str(FILES[name].relative_to(ROOT)): sha256(data).hexdigest()
                           for name, data in model_bytes.items()},
        "axiom_reports": axiom_reports,
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
