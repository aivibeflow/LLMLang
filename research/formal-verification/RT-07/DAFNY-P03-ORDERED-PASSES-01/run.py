"""Relate exact typed P03 sort subjects to checked ordered stores and pass traces."""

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
NATIVE = HERE.parent / "DAFNY-P03-NATIVE-SORT-01"
SIGNATURE = "(data: CMutPtr<I32>, start: I64, len: I64, budget: I64) -> I64"
TOKEN = re.compile(r"[A-Za-z_][A-Za-z_0-9]*|[0-9]+i64|\S")
PATTERN = """{
 let end = start + len;
 let mut head = start; let mut passes = 0i64;
 while head < end {
  if passes >= budget { return passes; }
  let mut best = head; let mut scan = head + 1i64;
  unsafe {
   while scan < end {
    if *c_offset(data, scan) < *c_offset(data, best) { best = scan; }
    scan += 1i64;
   }
   if best != head {
    let left = *c_offset(data, head); let right = *c_offset(data, best);
    *c_offset(data, head) = right; *c_offset(data, best) = SECOND;
   }
  }
  head += 1i64; passes += 1i64;
 }
 passes
}"""


def digest(path):
    """Pin exact input, tool or result bytes."""
    return sha256(path.read_bytes()).hexdigest()


def recognize(body):
    """Compare the full canonical token sequence and classify the second store."""
    words = TOKEN.findall(body)
    for second in ("left", "right"):
        if words == TOKEN.findall(PATTERN.replace("SECOND", second)):
            return second == "right"
    raise ValueError("body outside the supported selection-loop shape")


def rejected_shapes(body):
    """Decline changes to the scan, comparisons, frame, counters and termination."""
    mutations = {
        "wrong_interval": ("start + len", "start - len"),
        "wrong_budget_guard": ("passes >= budget", "passes > budget"),
        "wrong_scan_start": ("head + 1i64", "head + 2i64"),
        "wrong_scan_guard": ("scan < end", "scan <= end"),
        "wrong_comparison": ("< *c_offset", "<= *c_offset"),
        "wrong_first_store": ("*c_offset(data, head) = right;", "*c_offset(data, scan) = right;"),
        "wrong_head_increment": ("head += 1i64", "head += 2i64"),
        "wrong_pass_increment": ("passes += 1i64", "passes += 2i64"),
    }
    for name, (before, after) in mutations.items():
        assert before in body
        try:
            recognize(body.replace(before, after, 1))
        except ValueError:
            continue
        raise AssertionError(name)
    return sorted(mutations)


def inspect(client, native, archived, label, body):
    """Reopen the published typed subject and inspect its exact stored source."""
    package, recorded = native["publish"](client, "p03_" + label, body)
    assert recorded == archived["variants"][label]["subject"]
    identity = recorded["identities"]["sort_range"]
    workspace = client.call("open_workspace", {"snapshot_id": package["snapshot_id"]})
    base = f"llmlang://workspace/{workspace['workspace_id']}/object"
    read = native["read_object"]
    function = read(client, f"{base}/functions/{identity}")["row"]
    signature_hash = function["function_signature_hash"]
    signature = read(client, f"{base}/function_signatures/{signature_hash}")["row"]
    assert signature["function_signature_content"] == SIGNATURE
    assert function["canonical_body"] == body
    duplicate = recognize(function["canonical_body"])
    assert duplicate == (label == "duplicate_write")
    return {"implementation": identity, "signature_hash": signature_hash, "duplicate_write": duplicate,
            "typed_subject_sha256": recorded["subject_sha256"], "status": recorded["status"],
            "boundary": recorded["boundary"], "body_sha256": sha256(body.encode()).hexdigest()}


def specialize(subjects):
    """Check a separate entry theorem for each exact inspected author's body."""
    good = subjects["reference"]
    bad = subjects["duplicate_write"]
    assert not good["duplicate_write"] and bad["duplicate_write"]
    return f"""import Passes

open LLMLang.DafnyP03.Passes

-- Exact inspected implementation {good["implementation"]}
theorem referenceSubject (budget : Nat) (before input after : List Int) :
    let result := execute {str(good["duplicate_write"]).lower()} budget before input after
    (sort false budget input).Perm input ∧
    result.1.take before.length = before ∧
    result.1.drop (before.length + input.length) = after ∧
    result.2 = min budget input.length ∧
    (input.length ≤ budget → (sort false budget input).Pairwise (· ≤ ·)) := by
  obtain ⟨perm, prefixFrame, suffixFrame, count⟩ := allBudgets budget before input after
  exact ⟨perm, prefixFrame, suffixFrame, count, completeOrder budget input⟩

-- Exact inspected implementation {bad["implementation"]}
theorem duplicateSubject :
    execute {str(bad["duplicate_write"]).lower()} 2 [] [2, 1] [] = ([1, 1], 2) ∧
    ([1, 1] : List Int).Pairwise (· ≤ ·) ∧
    ([1, 1] : List Int).count 2 ≠ ([2, 1] : List Int).count 2 :=
  duplicateWitness

#print axioms referenceSubject
#print axioms duplicateSubject
"""


def kernel(lean, work, generated):
    """Check the abstract invariants, physical stores and pinned subject theorems."""
    shutil.copyfile(NATIVE / "Range.lean", work / "Range.lean")
    shutil.copyfile(HERE / "Passes.lean", work / "Passes.lean")
    (work / "Subjects.lean").write_text(generated)
    output = {}
    for module in ("Range", "Passes", "Subjects"):
        checked = subprocess.run(
            [lean, "-DwarningAsError=true", "-o", f"{module}.olean", f"{module}.lean"],
            cwd=work, env=os.environ | {"LEAN_PATH": str(work)}, text=True,
            stdout=subprocess.PIPE, timeout=90)
        if checked.returncode:
            raise RuntimeError(checked.stdout)
        output[module] = checked.stdout.splitlines()
    assert {key: len(lines) for key, lines in output.items()} == {"Range": 6, "Passes": 10, "Subjects": 2}
    assert all("sorryAx" not in line for lines in output.values() for line in lines)
    return output


def main():
    """Record source shapes, tool digests and checker evidence."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "lean"):
        parser.add_argument(name, type=lambda path: Path(path).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    archive_path = NATIVE / "evidence.json"
    archived = json.loads(archive_path.read_bytes())
    binary = {name: digest(getattr(args, name)) for name in ("server", "lean")}
    assert binary == archived["binary_sha256"]
    native = runpy.run_path(str(NATIVE / "run.py"))
    body_path = NATIVE / "sort.body.json"
    original = json.loads(body_path.read_bytes())["canonicalBody"].strip()
    reference_store = "*c_offset(data, best) = left;"
    assert original.count(reference_store) == 1
    mutant = original.replace(reference_store, "*c_offset(data, best) = right;")
    with TemporaryDirectory(prefix="llmlang-p03-passes-") as folder:
        work = Path(folder)
        try:
            with native["server"](args.server, work / "server") as client:
                subjects = {
                    label: inspect(client, native, archived, label, body)
                    for label, body in (("reference", original), ("duplicate_write", mutant))
                }
        finally:
            native["shutdown_suite_daemons"]()
        assert subjects["reference"]["signature_hash"] == subjects["duplicate_write"]["signature_hash"]
        generated = specialize(subjects)
        proof = kernel(args.lean, work, generated)
    if args.generated is not None:
        args.generated.write_text(generated)
    paths = [Path(__file__), HERE / "Passes.lean", body_path, archive_path, NATIVE / "run.py", NATIVE / "Range.lean"]
    print(json.dumps({
        "server_revision": "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1",
        "python": platform.python_version(),
        "lean": subprocess.check_output([args.lean, "--version"], text=True).strip(),
        "tools_sha256": binary, "subjects": subjects, "proof": proof,
        "generated_sha256": sha256(generated.encode()).hexdigest(),
        "declined_source_shapes": rejected_shapes(original),
        "sources_sha256": {str(path.relative_to(ROOT)): digest(path) for path in paths},
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
