"""Bind the exact typed P01 snapshot and shifted subjects to the checked two-phase model."""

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
NATIVE = HERE.parent / "DAFNY-P01-SNAPSHOT-FAULT-01"
SIGNATURE = "(data: CMutPtr<U8>, saved: CMutPtr<U8>, src: I64, dst: I64, n: I64) -> I32"
TOKEN = re.compile(r"[A-Za-z_][A-Za-z_0-9]*|[0-9]+i(?:32|64)|\S")
PATTERN = """{
 let mut i = 0i64;
 while i < n {
    unsafe { *c_offset(saved, i) = *c_offset(data, src + i); }
    i += 1i64;
 }
 i = 0i64;
 while i < n {
    unsafe { *c_offset(data, TARGET) = *c_offset(saved, i); }
    i += 1i64;
 }
 0i32
}"""


def digest(path):
    """Identify exact input, output or tool bytes."""
    return sha256(path.read_bytes()).hexdigest()


def recognize(body):
    """Check the entire straight-line phase sequence and select the destination mode."""
    words = TOKEN.findall(body)
    for shifted, target in ((False, "dst + i"), (True, "dst + i + 1i64")):
        if words == TOKEN.findall(PATTERN.replace("TARGET", target)):
            return shifted
    raise ValueError("body outside the supported snapshot copy shapes")


def controls(body):
    """Check that a changed phase, bound, address, rank or result does not match."""
    candidates = {
        "wrong_stage_write": ("c_offset(saved, i)", "c_offset(saved, i + 1i64)"),
        "wrong_source_read": ("src + i", "dst + i"),
        "wrong_reset": ("\n    i = 0i64;", "\n    i = 1i64;"),
        "wrong_guard": ("i < n", "i <= n"),
        "wrong_public_read": ("= *c_offset(saved, i);", "= *c_offset(data, i);"),
        "wrong_increment": ("i += 1i64", "i += 2i64"),
        "wrong_status": ("0i32", "1i32"),
    }
    for name, (original, replacement) in candidates.items():
        assert original in body
        try:
            recognize(body.replace(original, replacement, 1))
        except ValueError:
            continue
        raise AssertionError(name)
    return sorted(candidates)


def inspect(client, native, archive, label, body):
    """Check the pinned subject by reading the exact published body and typed signature."""
    package, subject = native["publish"](client, "p01_snapshot_" + label, body)
    assert subject == archive["variants"][label]["subject"]
    impl = subject["identities"]["copy"]
    workspace = client.call("open_workspace", {"snapshot_id": package["snapshot_id"]})
    uri = f"llmlang://workspace/{workspace['workspace_id']}/object"
    read = native["read_object"]
    saved = read(client, f"{uri}/functions/{impl}")["row"]
    signature_hash = saved["function_signature_hash"]
    signature = read(client, f"{uri}/function_signatures/{signature_hash}")["row"]
    assert saved["canonical_body"] == body and signature["function_signature_content"] == SIGNATURE
    shifted = recognize(saved["canonical_body"])
    assert shifted == (label == "shifted")
    return {"implementation": impl, "signature_hash": signature_hash, "shifted": shifted,
            "typed_subject_sha256": subject["body_sha256"], "status": subject["status"],
            "boundary": subject["boundary"], "body_sha256": sha256(body.encode()).hexdigest()}


def specialize(subjects):
    """Generate checked theorem instances tied to the two pinned subject identities."""
    reference, shifted = (subjects[name] for name in ("reference", "shifted"))
    assert not reference["shifted"] and shifted["shifted"]
    return f"""import Snapshot

open LLMLang.DafnyP01.Snapshot

-- Exact inspected implementation {reference["implementation"]}
theorem referenceSubject (data scratch : Memory) (src dst n : Nat) :
    let result := execute {str(reference["shifted"]).lower()} data scratch src dst n
    (∀ i, i < n → result.data (dst + i) = data (src + i)) ∧
    (∀ address, (address < dst ∨ dst + n ≤ address) → result.data address = data address) ∧
    (∀ address, n ≤ address → result.saved address = scratch address) ∧ result.status = 0 :=
  referenceCopy data scratch src dst n

-- Exact inspected implementation {shifted["implementation"]}
theorem shiftedSubject :
    let data : Memory := fun address => if address = 0 then 8 else if address = 1 then 1 else 0
    let result := execute {str(shifted["shifted"]).lower()} data (fun _ => 0) 0 1 1
    result.data 1 = 1 ∧ result.data 1 ≠ data 0 ∧ result.data 2 = 8 ∧ result.data 2 ≠ data 2 :=
  shiftedWitness

#print axioms referenceSubject
#print axioms shiftedSubject
"""


def kernel(lean, work, generated):
    """Check the model, frame and pinned theorem instances with warnings as errors."""
    shutil.copyfile(HERE / "Snapshot.lean", work / "Snapshot.lean")
    (work / "Subjects.lean").write_text(generated)
    output = {}
    for module in ("Snapshot", "Subjects"):
        result = subprocess.run(
            [lean, "-DwarningAsError=true", "-o", f"{module}.olean", f"{module}.lean"],
            cwd=work, env=os.environ | {"LEAN_PATH": str(work)}, text=True, stdout=subprocess.PIPE, timeout=90)
        if result.returncode:
            raise RuntimeError(result.stdout)
        output[module] = result.stdout.splitlines()
    assert {key: len(lines) for key, lines in output.items()} == {"Snapshot": 6, "Subjects": 2}
    assert all("sorryAx" not in line for lines in output.values() for line in lines)
    return output


def main():
    """Generate a reproducible proof and exact source receipt."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "lean"):
        parser.add_argument(name, type=lambda path: Path(path).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    archive_path = NATIVE / "evidence.json"
    archive = json.loads(archive_path.read_bytes())
    tools = {name: digest(getattr(args, name)) for name in ("server", "lean")}
    assert tools["server"] == archive["server_sha256"]
    native = runpy.run_path(str(NATIVE / "run.py"))
    body_path = NATIVE / "copy.body.json"
    source = json.loads(body_path.read_bytes())["canonicalBody"].strip()
    target = "*c_offset(data, dst + i)"
    assert source.count(target) == 1
    shifted = source.replace(target, "*c_offset(data, dst + i + 1i64)")
    with TemporaryDirectory(prefix="llmlang-p01-snapshot-proof-") as folder:
        work = Path(folder)
        try:
            with native["server"](args.server, work / "server") as client:
                subjects = {
                    label: inspect(client, native, archive, label, body)
                    for label, body in (("reference", source), ("shifted", shifted))
                }
        finally:
            native["shutdown_suite_daemons"]()
        assert subjects["reference"]["signature_hash"] == subjects["shifted"]["signature_hash"]
        generated = specialize(subjects)
        proof = kernel(args.lean, work, generated)
    if args.generated is not None:
        args.generated.write_text(generated)
    paths = [Path(__file__), HERE / "Snapshot.lean", body_path, archive_path, NATIVE / "run.py"]
    print(json.dumps({
        "server_revision": "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1",
        "python": platform.python_version(), "lean": subprocess.check_output([args.lean, "--version"],
                                                                            text=True).strip(),
        "tools_sha256": tools, "subjects": subjects, "proof": proof,
        "generated_sha256": sha256(generated.encode()).hexdigest(),
        "declined_source_shapes": controls(source),
        "sources_sha256": {str(path.relative_to(ROOT)): digest(path) for path in paths},
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
