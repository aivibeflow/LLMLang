"""Rebind the two P04 typed source subjects to checked flat-store observations."""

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
NATIVE = HERE.parent / "DAFNY-P04-NATIVE-LINK-01"
SIGNATURE = "(arena: CMutPtr<I64>, left: I64, right: I64, unrelated: I64) -> I32"
TOKEN = re.compile(r"[A-Za-z_][A-Za-z_0-9]*|[0-9]+i(?:32|64)|\S")
FORWARD = "*c_offset(arena, left * 2i64 + 1i64) = right;"
REVERSE = "*c_offset(arena, right * 2i64) = left;"


def digest(path):
    """Identify exact source, evidence, or tool bytes."""
    return sha256(path.read_bytes()).hexdigest()


def recognize(body):
    """Read the complete straight-line body, including store order and return."""
    words = TOKEN.findall(body)
    for reverse in (True, False):
        stores = FORWARD + (REVERSE if reverse else "")
        if words == TOKEN.findall("{ unsafe {" + stores + "} 0i32 }"):
            return reverse
    raise ValueError("body outside the two admitted source shapes")


def rejected_shapes(body):
    """Check that materially changed bodies do not receive either interpretation."""
    replacements = {
        "wrong_stride": ("left * 2i64", "left * 3i64"),
        "wrong_cell": ("+ 1i64", "+ 0i64"),
        "wrong_written_value": ("= right;", "= unrelated;"),
        "wrong_base_pointer": ("c_offset(arena", "c_offset(other"),
        "wrong_result": ("0i32", "1i32"),
    }
    candidates = {name: body.replace(old, new, 1) for name, (old, new) in replacements.items()}
    candidates["reversed_stores"] = "{ unsafe {" + REVERSE + FORWARD + "} 0i32 }"
    candidates["extra_store"] = body.replace(REVERSE, REVERSE + FORWARD)
    for name, candidate in candidates.items():
        assert candidate != body
        try:
            recognize(candidate)
        except ValueError:
            continue
        raise AssertionError(name)
    return sorted(candidates)


def inspect(client, native, archived, label, body):
    """Reopen a published snapshot and inspect its exact body, signature and proof status."""
    published, observed = native["publish"](client, "p04_" + label, body)
    assert observed == archived["variants"][label]["subject"]
    implementation = observed["identities"]["connect"]
    workspace = client.call("open_workspace", {"snapshot_id": published["snapshot_id"]})
    uri = f"llmlang://workspace/{workspace['workspace_id']}/object"
    read = native["read_object"]
    row = read(client, f"{uri}/functions/{implementation}")["row"]
    signature_hash = row["function_signature_hash"]
    signature = read(client, f"{uri}/function_signatures/{signature_hash}")["row"]
    assert signature["function_signature_content"] == SIGNATURE
    assert row["canonical_body"] == body
    return {"implementation": implementation, "signature": signature_hash,
            "canonical_body_sha256": sha256(body.encode()).hexdigest(),
            "reported_source_sha256": observed["source_sha256"],
            "adds_reverse_store": recognize(row["canonical_body"]),
            "status": observed["status"], "boundary": observed["boundary"]}


def specialize(subjects):
    """Create a separate checked theorem instance for each inspected implementation."""
    assert subjects["reference"]["adds_reverse_store"]
    assert not subjects["unilateral"]["adds_reverse_store"]
    return f"""import Arena

open LLMLang.DafnyP04
open LLMLang.DafnyP04.Arena

-- Exact inspected implementation {subjects["reference"]["implementation"]}
theorem referenceSubject {{n : Nat}} {{m : Memory}} {{links : Links (Fin n)}}
    (layout : Represents m links) (left right : Fin n) (valid : Reciprocal links)
    (leftVacant : links.next left = none) (rightVacant : links.prev right = none) :
    Represents (execute m left right) (attach links left right) ∧
    Reciprocal (attach links left right) :=
  exactReciprocal layout left right valid leftVacant rightVacant

-- Exact inspected implementation {subjects["unilateral"]["implementation"]}
theorem unilateralSubject {{n : Nat}} {{m : Memory}} {{links : Links (Fin n)}}
    (layout : Represents m links) (left right : Fin n) (rightVacant : links.prev right = none) :
    ¬ ∃ after : Links (Fin n), Represents (firstStore m left right) after ∧ Reciprocal after :=
  firstNotReciprocal layout left right rightVacant

#print axioms referenceSubject
#print axioms unilateralSubject
"""


def kernel(lean, directory, source):
    """Compile the logical link module and check the flat model and subject instances."""
    for path in (NATIVE / "Links.lean", HERE / "Arena.lean"):
        shutil.copyfile(path, directory / path.name)
    (directory / "Subjects.lean").write_text(source)
    env = os.environ | {"LEAN_PATH": str(directory)}
    output = {}
    for module in ("Links", "Arena", "Subjects"):
        output[module] = subprocess.check_output(
            [lean, "-DwarningAsError=true", "-o", f"{module}.olean", f"{module}.lean"],
            cwd=directory, env=env, text=True, timeout=90).splitlines()
    assert {key: len(lines) for key, lines in output.items()} == {"Links": 6, "Arena": 4, "Subjects": 2}
    assert all("sorryAx" not in line for lines in output.values() for line in lines)
    return output


def main():
    """Produce a deterministic receipt using the same Toolchain build as the native study."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "lean"):
        parser.add_argument(name, type=lambda path: Path(path).resolve(strict=True))
    parser.add_argument("--generated", type=Path)
    args = parser.parse_args()
    archive = NATIVE / "evidence.json"
    archived = json.loads(archive.read_bytes())
    tools = {name: digest(getattr(args, name)) for name in ("server", "lean")}
    assert tools == archived["tools_sha256"]
    native = runpy.run_path(str(NATIVE / "run.py"))
    body_path = NATIVE / "connect.body.json"
    reference = json.loads(body_path.read_bytes())["canonicalBody"].strip()
    assert reference.count(REVERSE) == 1
    unilateral = reference.replace("        " + REVERSE + "\n", "")
    with TemporaryDirectory(prefix="llmlang-p04-arena-") as temp:
        directory = Path(temp)
        try:
            with native["server"](args.server, directory / "server") as client:
                subjects = {
                    label: inspect(client, native, archived, label, body)
                    for label, body in (("reference", reference), ("unilateral", unilateral))
                }
        finally:
            native["shutdown_suite_daemons"]()
        assert subjects["reference"]["signature"] == subjects["unilateral"]["signature"]
        source = specialize(subjects)
        proof = kernel(args.lean, directory, source)
    if args.generated is not None:
        args.generated.write_text(source)
    paths = [Path(__file__), HERE / "Arena.lean", body_path, archive, NATIVE / "run.py", NATIVE / "Links.lean"]
    print(json.dumps({
        "server_revision": "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1",
        "python": platform.python_version(),
        "lean": subprocess.check_output([args.lean, "--version"], text=True).strip(),
        "tools_sha256": tools, "subjects": subjects, "proof": proof,
        "generated_sha256": sha256(source.encode()).hexdigest(),
        "declined_source_shapes": rejected_shapes(reference),
        "sources_sha256": {str(path.relative_to(ROOT)): digest(path) for path in paths},
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
