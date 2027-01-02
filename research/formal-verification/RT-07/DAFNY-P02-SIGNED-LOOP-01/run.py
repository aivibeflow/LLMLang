"""Rebind the exact typed P02 subjects to a checked signed-loop interpretation."""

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
NATIVE = HERE.parent / "DAFNY-P02-NATIVE-SEARCH-01"
SIGNATURE = "(data: CConstPtr<I32>, len: I64, key: I32) -> I64"
TOKEN = re.compile(r"[A-Za-z_][A-Za-z_0-9]*|[0-9]+i64|\S")
TEMPLATE = """{
 let mut lo = 0i64;
 let mut hi = len;
 while lo < hi {
  let middle = lo + (hi - lo) / 2i64;
  let pivot = unsafe { *c_offset(data, middle) };
  if pivot < key { lo = LOWER; }
  else if key < pivot { hi = middle; }
  else { return middle; }
 }
 -1i64
}"""
MODES = {"advance": "middle + 1i64", "discard": "hi", "stall": "middle"}
SUBJECTS = {"reference": "advance", "discard_lower": "discard", "stalled_lower": "stall"}


def digest(path):
    """Pin the exact artifact bytes."""
    return sha256(path.read_bytes()).hexdigest()


def recognize(body):
    """Validate the complete body and extract the lower-branch update."""
    for mode, expression in MODES.items():
        if TOKEN.findall(body) == TOKEN.findall(TEMPLATE.replace("LOWER", expression)):
            return mode
    raise ValueError("body outside the three supported binary-search shapes")


def controls(body):
    """Decline body changes outside the modeled lower-branch mutation axis."""
    mutations = {
        "wrong_guard": ("while lo < hi", "while lo <= hi"),
        "wrong_midpoint": ("/ 2i64", "/ 3i64"),
        "wrong_read": ("c_offset(data, middle)", "c_offset(data, lo)"),
        "wrong_comparison": ("key < pivot", "key <= pivot"),
        "wrong_high_update": ("hi = middle", "hi = lo"),
        "wrong_hit": ("return middle", "return lo"),
        "wrong_miss": ("-1i64", "-2i64"),
    }
    for label, (old, new) in mutations.items():
        assert old in body
        try:
            recognize(body.replace(old, new, 1))
        except ValueError:
            continue
        raise AssertionError(label)
    return sorted(mutations)


def inspect(client, native, archive, label, body):
    """Inspect the unchanged exact Toolchain subject after publication."""
    published, subject = native["publish"](client, "p02_" + label, body)
    assert subject == archive["cases"][label]["subject"]
    implementation = subject["identities"]["search"]
    ws = client.call("open_workspace", {"snapshot_id": published["snapshot_id"]})
    uri = f"llmlang://workspace/{ws['workspace_id']}/object"
    row = native["read_object"](client, f"{uri}/functions/{implementation}")["row"]
    signature_hash = row["function_signature_hash"]
    signature = native["read_object"](client, f"{uri}/function_signatures/{signature_hash}")["row"]
    assert signature["function_signature_content"] == SIGNATURE
    assert row["canonical_body"] == body
    mode = recognize(row["canonical_body"])
    assert mode == SUBJECTS[label]
    return {"implementation": implementation, "signature_hash": signature_hash, "mode": mode,
            "typed_subject_sha256": subject["subject_sha256"], "status": subject["status"],
            "boundary": subject["boundary"], "body_sha256": sha256(body.encode()).hexdigest()}


def specialize(subjects):
    """Bind the interpreted source mode to theorem instances for each pinned subject."""
    reference = subjects["reference"]
    discard = subjects["discard_lower"]
    stalled = subjects["stalled_lower"]
    return f"""import SignedLoop

open LLMLang.DafnyP02
open LLMLang.DafnyP02.SignedLoop

-- Exact inspected implementation {reference["implementation"]}
theorem referenceStep (read : Int → Int) (key : Int) (lo hi : Nat) :
    run read key lo hi =
      let tail := match step .{reference["mode"]} read key lo hi with
        | .inl result => (result, [])
        | .inr (lower, upper) => run read key lower.toNat upper.toNat
      if lo < hi then (tail.1, midpoint lo hi :: tail.2) else tail :=
  runStep read key lo hi

-- Exact inspected implementation {discard["implementation"]}
theorem discardSubject :
    let read := fun i : Int => if i = 2 then 7 else 0
    step .{discard["mode"]} read 7 0 3 = .inr (3, 3) ∧
    step .{discard["mode"]} read 7 3 3 = .inl (-1) ∧ read 2 = 7 :=
  discardWitness

-- Exact inspected implementation {stalled["implementation"]}
theorem stalledSubject : step .{stalled["mode"]} (fun _ => 1) 2 0 1 = .inr (0, 1) :=
  stalledWitness

#print axioms referenceStep
#print axioms discardSubject
#print axioms stalledSubject
"""


def kernel(lean, directory, subjects):
    """Check the original invariant, signed transition semantics and subject instances."""
    shutil.copyfile(NATIVE / "Search.lean", directory / "Search.lean")
    shutil.copyfile(HERE / "SignedLoop.lean", directory / "SignedLoop.lean")
    (directory / "Subjects.lean").write_text(subjects)
    env = os.environ | {"LEAN_PATH": str(directory)}
    output = {}
    for module in ("Search", "SignedLoop", "Subjects"):
        checked = subprocess.run(
            [lean, "-DwarningAsError=true", "-o", f"{module}.olean", f"{module}.lean"],
            cwd=directory, env=env, text=True, stdout=subprocess.PIPE, timeout=90)
        if checked.returncode:
            raise RuntimeError(checked.stdout)
        output[module] = checked.stdout.splitlines()
    assert {key: len(lines) for key, lines in output.items()} == {"Search": 4, "SignedLoop": 7, "Subjects": 3}
    assert all("sorryAx" not in line for lines in output.values() for line in lines)
    return output


def main():
    """Write the exact tool and proof receipt."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "lean"):
        parser.add_argument(name, type=lambda path: Path(path).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    archive_path = NATIVE / "evidence.json"
    archive = json.loads(archive_path.read_bytes())
    tools = {name: digest(getattr(args, name)) for name in ("server", "lean")}
    assert tools == archive["tools_sha256"]
    native = runpy.run_path(str(NATIVE / "run.py"))
    body_path = NATIVE / "search.body.json"
    original = json.loads(body_path.read_bytes())["canonicalBody"].strip()
    correct = "lo = middle + 1i64;"
    assert original.count(correct) == 1
    with TemporaryDirectory(prefix="llmlang-p02-signed-") as folder:
        work = Path(folder)
        try:
            with native["server"](args.server, work / "server") as client:
                subjects = {}
                for label, mode in SUBJECTS.items():
                    body = original.replace(correct, f"lo = {MODES[mode]};")
                    subjects[label] = inspect(client, native, archive, label, body)
        finally:
            native["shutdown_suite_daemons"]()
        assert len({item["signature_hash"] for item in subjects.values()}) == 1
        generated = specialize(subjects)
        proof = kernel(args.lean, work, generated)
    if args.generated is not None:
        args.generated.write_text(generated)
    sources = [Path(__file__), HERE / "SignedLoop.lean", body_path,
               archive_path, NATIVE / "run.py", NATIVE / "Search.lean"]
    print(json.dumps({
        "server_revision": "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1",
        "python": platform.python_version(), "lean": subprocess.check_output([args.lean, "--version"],
                                                                            text=True).strip(),
        "tools_sha256": tools, "subjects": subjects, "proof": proof,
        "generated_sha256": sha256(generated.encode()).hexdigest(),
        "declined_source_shapes": controls(original),
        "sources_sha256": {str(path.relative_to(ROOT)): digest(path) for path in sources},
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
