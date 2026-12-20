"""Bind occurrence-level recursion obligations to two exact archived flat-arena bodies."""

import argparse
from hashlib import sha256
import json
from os import environ
from pathlib import Path
import platform
import re
import runpy
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
RT = HERE.parent.parent / "RT-07"
ARENA = RT / "DAFNY-P05-ARENA-PROOF-01"
NATIVE = RT / "DAFNY-P05-NATIVE-TREE-01"
PIN = "5497d31d2cc77ee8cabe1ea84aa876a2eddf3637"
FILES = {"Tree": NATIVE / "Tree.lean", "Arena": ARENA / "Arena.lean", "Subjects": ARENA / "Subjects.lean",
         "Recursion": HERE / "Recursion.lean"}


def archived(path):
    """Read an original input from the recorded experiment revision."""
    return subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)


def pinned(path):
    """Verify the selected subject input and proof provenance against a Git object."""
    raw = path.read_bytes()
    assert raw == archived(path)
    return raw


def arena_inputs():
    """Check the decoded body and permit only the JSON reader migration in the arena helper."""
    source = json.loads((NATIVE / "count.body.json").read_bytes())["canonicalBody"]
    if source.encode("utf-8") != archived(NATIVE / "count.llmlang"):
        raise ValueError("count body differs from the pinned template")
    runner = ARENA / "run.py"
    expected = archived(runner).replace(b'"count.llmlang"', b'"count.body.json"').replace(
        b'SOURCE.read_text().strip()', b'json.loads(SOURCE.read_bytes())["canonicalBody"].strip()')
    if runner.read_bytes() != expected:
        raise ValueError("unexpected change in the arena helper")
    return source.strip(), runpy.run_path(str(runner))


def exact_occurrences(archive, native, template, prior):
    """Read two distinct source occurrences before comparing their resolved self edge."""
    subjects = {}
    for label, item in archive["subjects"].items():
        package = f"p05_{label}"
        body = template.replace("PACKAGE", package)
        if label == "wrong_child":
            body = body.replace("count(cells, right)", "count(cells, left)")
        assert sha256(body.encode()).hexdigest() == item["body_sha256"]
        assert prior["recognize"](body, package) == item["repeat_left"]
        assert item["implementation"] == item["self_callee"] and item["conditional_status"] == "ASSUMPTIONS_RECORDED"
        recorded = native["runs"][label]["subject"]
        assert recorded["callee_edge"] == item["self_callee"] and recorded["required_contract"] == item["contract"]
        selected = list(re.finditer(rf"{package}::count\(cells, (left|right)\)", body))
        assert [match[1] for match in selected] == (["left", "left"] if item["repeat_left"] else ["left", "right"])
        subjects[label] = item | {"occurrences": [{"position": index + 1, "operand": match[1],
                                                   "body_byte_offset": len(body[:match.start()].encode())}
                                                  for index, match in enumerate(selected)]}
        changed = body[:selected[-1].start(1)] + "root" + body[selected[-1].end(1):]
        try:
            prior["recognize"](changed, package)
        except ValueError:
            subjects[label]["second_operand_parent_refused"] = True
        else:
            raise AssertionError("parent recursion admitted")
    return subjects


def main():
    """Check exact subject provenance, archived model proofs and generic recursion rules."""
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("lean", type=lambda path: Path(path).resolve(strict=True))
    args = cli.parse_args()
    previous = pinned(ARENA / "evidence.json")
    archive = json.loads(previous)
    native = json.loads(pinned(NATIVE / "evidence.json"))
    template, prior = arena_inputs()
    subjects = exact_occurrences(archive, native, template, prior)
    assert prior["specialize"](archive["subjects"]).encode() == pinned(FILES["Subjects"])
    assert sha256(args.lean.read_bytes()).hexdigest() == archive["tools_sha256"]["lean"]
    source = {name: path.read_bytes() if path.parent == HERE else pinned(path) for name, path in FILES.items()}
    with TemporaryDirectory(prefix="llmlang-recursion-rule-") as scratch:
        work = Path(scratch)
        env = environ | {"LEAN_PATH": scratch, "LC_ALL": "C"}
        axioms = {}
        for name, content in source.items():
            (work / f"{name}.lean").write_bytes(content)
            result = subprocess.run([args.lean, "-DwarningAsError=true", "-o", f"{name}.olean", f"{name}.lean"],
                                    cwd=work, env=env, text=True, capture_output=True, timeout=45, check=True)
            assert not result.stderr
            axioms[name] = result.stdout.splitlines()
    assert len(axioms["Recursion"]) == 7
    for report in (line for lines in axioms.values() for line in lines):
        if "[" in report:
            assert set(report.partition("[")[2].rstrip("]").split(", ")) <= {"propext", "Classical.choice", "Quot.sound"}
        else:
            assert report.endswith("does not depend on any axioms"), report
    print(json.dumps({
        "base_revision": PIN, "python": platform.python_version(), "lean": archive["lean"],
        "lean_sha256": archive["tools_sha256"]["lean"], "arena_receipt_sha256": sha256(previous).hexdigest(),
        "source_server_revision": archive["server_revision"], "subjects": subjects, "axioms": axioms,
        "sources_sha256": {str(FILES[name].relative_to(ROOT)): sha256(raw).hexdigest() for name, raw in source.items()},
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
