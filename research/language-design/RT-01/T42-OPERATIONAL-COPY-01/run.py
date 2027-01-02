#!/usr/bin/env python3
"""Bind the archived typed copy bodies to a checked operational interpretation."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
RT = HERE.parent
ARCHIVE = RT / "T42-TYPED-COPY-REPLAY-01/evidence.json"
REFERENCE = RT / "T42-RANGE-COPY-QUALIFICATION-01/Copy.lean"
OPERATIONAL = HERE / "Operational.lean"
PIN = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"

# This whitelist is purposefully smaller than LLMLang. Its statement order
# corresponds to the forward recursion in Operational.lean.
TOKEN = re.compile(r"[0-9]+(?:u64|i64)|[A-Za-z_][A-Za-z_0-9]*|-=|[{}*(),;=>]|\S")
BODY = """
{
    let mut remaining = n;
    let mut out = dst;
    let mut input = src;
    while remaining > 0u64 {
        unsafe { WRITE = *input; }
        remaining -= 1u64;
        if remaining > 0u64 {
            unsafe {
                out = c_offset(out, 1i64);
                input = c_offset(input, 1i64);
            }
        }
    }
}
"""


def digest(path):
    """Return an exact source or artifact byte digest."""
    return sha256(path.read_bytes()).hexdigest()


def translate(source):
    """Admit only the proved branch, pointer steps and single byte assignment."""
    tokens = TOKEN.findall(source)
    for displacement, destination in ((0, "*out"), (1, "*c_offset(out, 1i64)")):
        if tokens == TOKEN.findall(BODY.replace("WRITE", destination)):
            return displacement
    raise ValueError("body outside the exact loop grammar")


def refusals(source):
    """Test distinct changes to the access, update, and guard shapes."""
    changes = {
        "missed_zero_guard": ("while remaining > 0u64", "while remaining >= 0u64"),
        "non_unit_decrement": ("remaining -= 1u64", "remaining -= 2u64"),
        "offset_input": ("input = c_offset(input, 1i64)", "input = c_offset(input, 2i64)"),
        "changed_order": ("out = c_offset(out, 1i64);\n                input = c_offset(input, 1i64);",
                          "input = c_offset(input, 1i64);\n                out = c_offset(out, 1i64);"),
        "different_observed_input": ("*out = *input", "*out = *out"),
    }
    result = []
    for name, (before, after) in changes.items():
        assert source.count(before) == 1
        try:
            translate(source.replace(before, after))
        except ValueError:
            result.append(name)
        else:
            raise AssertionError(name)
    assert translate(source.replace("\n", "\r\n")) == 0
    return result


def kernel(lean, module):
    """Check the reference, operational proof and generated exact-subject theorem."""
    with TemporaryDirectory(prefix="llmlang-t42-operational-") as directory:
        work = Path(directory)
        shutil.copyfile(REFERENCE, work / "Copy.lean")
        shutil.copyfile(OPERATIONAL, work / "Operational.lean")
        (work / "Subject.lean").write_text(module)
        env = os.environ | {"LEAN_PATH": str(work)}
        for item in ("Copy", "Operational"):
            subprocess.run([str(lean), "-DwarningAsError=true", "-o", f"{item}.olean", f"{item}.lean"],
                           cwd=work, env=env, check=True, capture_output=True, text=True, timeout=40)
        result = subprocess.check_output([str(lean), "-DwarningAsError=true", "Subject.lean"],
                                         cwd=work, env=env, text=True, timeout=40).splitlines()
        assert len(result) == 7 and all("sorryAx" not in row and "native_decide" not in row for row in result)
        return result


def lean_source(reference, shifted):
    """Emit equivalent theorem inputs only after checking both exact subject bodies."""
    return f"""import Operational

-- Reference ImplHash {reference["impl_hash"]}
-- Reference contract {reference["provided_contract_hash"]}
-- Shifted ImplHash {shifted["impl_hash"]}

open OperationalCopy

def referenceSubject := execute {reference["write_displacement"]}
def shiftedSubject := execute {shifted["write_displacement"]}

theorem referenceTrace (s d : Nat) (m : Memory) (n : Nat) :
    ((referenceSubject s d m n).memory, (referenceSubject s d m n).accesses) =
      run s d m n := by
  simpa [referenceSubject] using projection 0 s d m n

theorem referenceFrame (s d : Nat) (m : Memory) (n : Nat)
    (apart : s + n ≤ d ∨ d + n ≤ s) :
    (∀ i, i < n → (referenceSubject s d m n).memory (d + i) = m (s + i)) ∧
    (∀ i, (i < d ∨ d + n ≤ i) → (referenceSubject s d m n).memory i = m i) ∧
    (∀ event ∈ (referenceSubject s d m n).accesses, legal s d n event) :=
  correct s d m n apart

theorem emptySubject (s d : Nat) (m : Memory) :
    referenceSubject s d m 0 = ⟨m, [], s, d⟩ := rfl

theorem explicitNonempty : (referenceSubject 1 4 (fun i => if i = 1 then 7 else 0) 1).memory 4 = 7 :=
  by decide

theorem shiftedFrameFails :
    (shiftedSubject 1 4 (fun _ => 0) 1).memory 4 = 0 ∧
    Access.write 5 ∈ (shiftedSubject 1 4 (fun _ => 0) 1).accesses ∧
    ¬legal 1 4 1 (Access.write 5) :=
  shifted_same_bytes_outside_write

#print axioms referenceTrace
#print axioms referenceFrame
#print axioms emptySubject
#print axioms explicitNonempty
#print axioms shiftedFrameFails
#print axioms OperationalCopy.final_cursors
#print axioms OperationalCopy.bounded_step
"""


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("lean", type=lambda path: Path(path).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    archive = json.loads(ARCHIVE.read_bytes())
    variants = {}
    for name, row in archive["observations"].items():
        subject = row["subject"]
        assert subject["signature"]["function_signature_content"] == "(dst: CMutPtr<U8>, src: CConstPtr<U8>, n: U64) -> Unit"
        assert translate(subject["ordered_source"]) == subject["write_displacement"]
        variants[name] = {key: subject[key] for key in (
            "impl_hash", "content_hash", "signature_hash", "provided_contract_hash", "write_displacement")}
        variants[name]["body_sha256"] = sha256(subject["ordered_source"].encode()).hexdigest()
        variants[name]["language_version"] = subject["profile"]["language_version"]
        variants[name]["production_premise"] = row["premise"]
    assert variants["reference"]["write_displacement"] == 0
    assert variants["shifted"]["write_displacement"] == 1
    generated = lean_source(*[variants[k] for k in ("reference", "shifted")])
    axioms = kernel(args.lean, generated)
    if args.generated is not None:
        args.generated.write_text(generated)
    print(json.dumps({"source_server_revision": PIN, "python": platform.python_version(),
                      "lean_version": subprocess.check_output([str(args.lean), "--version"], text=True).strip(),
                      "lean_sha256": digest(args.lean), "axioms": axioms, "subjects": variants,
                      "declined": refusals(archive["observations"]["reference"]["subject"]["ordered_source"]),
                      "generated_sha256": sha256(generated.encode()).hexdigest(),
                      "input_sha256": {str(p.relative_to(ROOT)): digest(p) for p in (
                          Path(__file__), ARCHIVE, REFERENCE, OPERATIONAL)}}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
