#!/usr/bin/env python3
"""Bind the verified P05 subject to the checked flat-memory recurrence."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import re
import runpy
import shutil
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PREVIOUS = HERE.parent / "DAFNY-P05-NATIVE-TREE-01"
ARCHIVE = PREVIOUS / "evidence.json"
SOURCE = PREVIOUS / "count.body.json"
PIN = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
TOKEN = re.compile(r"::|[A-Za-z_][A-Za-z_0-9]*|[0-9]+[iu]64|\S")

# This deliberately narrow source shape is transcribed independently of
# the archived template. Every cursor calculation and call is checked.
PATTERN = """{
 if root < 0i64 { return 0u64; }
 unsafe {
  let left = *c_offset(cells, root * 2i64);
  let right = *c_offset(cells, root * 2i64 + 1i64);
  1u64 + PACKAGE::count(cells, left) + PACKAGE::count(cells, SECOND)
 }
}"""


def digest(path):
    """Pin one exact file."""
    return sha256(path.read_bytes()).hexdigest()


def recognize(source, package):
    """Check the whole scalar recursion template and return the second call's mode."""
    assert re.fullmatch(r"p05_(?:reference|wrong_child)", package)
    for repeat, argument in ((False, "right"), (True, "left")):
        candidate = PATTERN.replace("PACKAGE", package).replace("SECOND", argument)
        if TOKEN.findall(candidate) == TOKEN.findall(source):
            return repeat
    raise ValueError("body outside the supported postorder recursion pattern")


def controls(body):
    """Challenge pointer stride, child offset, sentinel, and exact call qualification."""
    alternatives = {
        "wrong_left_stride": ("root * 2i64", "root * 3i64"),
        "bad_right_offset": ("+ 1i64", "+ 2i64"),
        "wrong_sentinel_guard": ("root < 0i64", "root <= 0i64"),
        "changed_recursive_provider": ("p05_reference::count", "another_provider::count"),
        "wrong_result_base": ("return 0u64", "return 1u64"),
    }
    for name, (before, after) in alternatives.items():
        try:
            recognize(body.replace(before, after, 1), "p05_reference")
        except ValueError:
            continue
        raise AssertionError(name)
    return list(alternatives)


def specialize(subjects):
    """Produce theorem instances for the two stored subjects and their observed self edges."""
    correct = subjects["reference"]["implementation"]
    wrong = subjects["wrong_child"]["implementation"]
    return f"""import Arena

open LLMLang.DafnyP05
open LLMLang.DafnyP05.Arena

-- Exact inspected implementation and self-callee {correct}
theorem referenceSubject (m : Memory) (t : Tree) (start budget : Nat)
    (layout : represents m start t) (enough : count t ≤ budget) :
    visit {str(subjects["reference"]["repeat_left"]).lower()} m budget (root start t) = some (count t) :=
  flat_count false m t start budget layout enough

-- Exact inspected implementation and self-callee {wrong}
theorem faultySubject (m : Memory) (t : Tree) (start budget : Nat)
    (layout : represents m start t) (enough : count t ≤ budget) :
    visit {str(subjects["wrong_child"]["repeat_left"]).lower()} m budget (root start t) =
      some (2 ^ leftDepth t - 1) :=
  flat_count true m t start budget layout enough

#print axioms referenceSubject
#print axioms faultySubject
"""


def kernel(lean, work, generated):
    """Check rank, flat addresses, recurrence, and exact generated instances."""
    env = os.environ | {"LEAN_PATH": str(work)}
    shutil.copyfile(PREVIOUS / "Tree.lean", work / "Tree.lean")
    shutil.copyfile(HERE / "Arena.lean", work / "Arena.lean")
    (work / "Subjects.lean").write_text(generated)
    for module_name in ("Tree", "Arena"):
        output = subprocess.check_output([lean, "-DwarningAsError=true", "-o", f"{module_name}.olean",
                                          f"{module_name}.lean"], cwd=work, env=env, text=True, timeout=60)
        if module_name == "Arena":
            arena = output.splitlines()
    typed = subprocess.check_output([lean, "-DwarningAsError=true", "Subjects.lean"],
                                    cwd=work, env=env, text=True, timeout=60).splitlines()
    assert len(arena) == 4 and len(typed) == 2
    assert all("sorryAx" not in line for line in (*arena, *typed))
    return {"arena_theorems": arena, "pinned_instances": typed}


def published_signature(client, module, published, implementation):
    """Retrieve and check the typed signature of the exact published body."""
    workspace = client.call("open_workspace", {"snapshot_id": published["snapshot_id"]})
    uri = f"llmlang://workspace/{workspace['workspace_id']}/object"
    row = module["read_object"](client, f"{uri}/functions/{implementation}")["row"]
    signature_hash = row["function_signature_hash"]
    signature = module["read_object"](client, f"{uri}/function_signatures/{signature_hash}")["row"]
    assert signature["function_signature_content"] == module["SIGNATURE"]
    return signature_hash


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for tool in ("server", "lean"):
        parser.add_argument(tool, type=lambda value: Path(value).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    archived = json.loads(ARCHIVE.read_bytes())
    tools = {name: digest(getattr(args, name)) for name in ("server", "lean")}
    assert tools == archived["tools_sha256"]
    module = runpy.run_path(str(PREVIOUS / "run.py"))
    subjects = {}
    template = json.loads(SOURCE.read_bytes())["canonicalBody"].strip()
    reference_body = template.replace("PACKAGE", "p05_reference")
    with TemporaryDirectory(prefix="llmlang-p05-arena-") as folder:
        work = Path(folder)
        try:
            with module["server"](args.server, work / "catalog") as client:
                for name in ("reference", "wrong_child"):
                    mutant = name == "wrong_child"
                    package = "p05_" + name
                    published, observed = module["publish"](client, package, template, mutant)
                    assert observed == archived["runs"][name]["subject"]
                    body = template.replace("PACKAGE", package)
                    if mutant:
                        body = body.replace("count(cells, right)", "count(cells, left)")
                    mode = recognize(body, package)
                    assert mode == mutant
                    subjects[name] = {"implementation": observed["identities"]["count"],
                                      "self_callee": observed["callee_edge"],
                                      "contract": observed["required_contract"],
                                      "signature_hash": published_signature(
                                          client, module, published, observed["identities"]["count"]),
                                      "typed_subject_sha256": observed["subject_sha256"],
                                      "body_sha256": sha256(body.encode()).hexdigest(),
                                      "repeat_left": mode, "conditional_status": observed["status"]}
        finally:
            module["shutdown_suite_daemons"]()
        generated = specialize(subjects)
        proof = kernel(args.lean, work, generated)
    if args.generated is not None:
        args.generated.write_text(generated)
    paths = [Path(__file__), HERE / "Arena.lean", SOURCE, ARCHIVE,
             PREVIOUS / "Tree.lean", PREVIOUS / "run.py"]
    print(json.dumps({"server_revision": PIN, "python": platform.python_version(),
                      "lean": subprocess.check_output([args.lean, "--version"], text=True).strip(),
                      "tools_sha256": tools, "subjects": subjects, "proof": proof,
                      "declined_source_shapes": controls(reference_body),
                      "sources_sha256": {str(p.relative_to(ROOT)): digest(p) for p in paths},
                      "generated_sha256": sha256(generated.encode()).hexdigest()},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
