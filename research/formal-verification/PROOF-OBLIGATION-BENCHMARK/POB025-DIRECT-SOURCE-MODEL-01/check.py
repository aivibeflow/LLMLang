"""Derive restricted direct-index models and compare Lean observations against a finite oracle."""

import argparse
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
POLICY = json.loads((HERE / "protocol.json").read_bytes())
CASE = next(p for p in POLICY["inputs"] if p.endswith("/cases/POB-025.json"))
PRIOR = next(p for p in POLICY["inputs"] if p.endswith("/bodies.json"))
VECTORS = (0, 128, 255)
LABELS = ("reference", "alternative", "shifted")

PREFIX = """{
    let length = slice::len(bytes);
    if length > 3usize || i < 0 || i >= (length as I64) { return record::pob_025_record::Result { slot: 255u8, byte: 0u8 }; }
    let index = """
SUFFIX = """;
    if index < 0 || index >= (length as I64) { return record::pob_025_record::Result { slot: 254u8, byte: 0u8 }; }
    record::pob_025_record::Result { slot: index as U8, byte: bytes[index as Usize] }
}"""
INDEX = {
    "i": "request",
    "(length as I64) - ((length as I64) - i)": "_length - (_length - request)",
    "i + 1": "request + 1",
}


def pinned(repo):
    material = {}
    for path, expected in POLICY["inputs"].items():
        body = subprocess.check_output(
            ["git", "-C", repo, "show", f"{POLICY['baseline']}:{path}"], timeout=15
        )
        assert sha256(body).hexdigest() == expected, path
        material[path] = body
    return material


def index_expression(body):
    if not body.startswith(PREFIX) or not body.endswith(SUFFIX):
        raise ValueError("unrecognized guarded record body")
    expr = body[len(PREFIX):-len(SUFFIX)]
    if expr not in INDEX:
        raise ValueError("unrecognized signed index expression")
    return INDEX[expr]


def source_model(bodies):
    reference = bodies["reference"]
    mutations = {
        "omitted_second_guard": reference.replace(SUFFIX.splitlines()[1] + "\n", ""),
        "returned_slot_from_request": reference.replace("slot: index as U8", "slot: i as U8"),
        "load_from_request": reference.replace("bytes[index as Usize]", "bytes[i as Usize]"),
        "new_arithmetic": reference.replace("let index = i;", "let index = i + 2;"),
        "unchecked_trailing_statement": reference + "\nread()",
    }
    refusals = []
    for name, control in mutations.items():
        assert control != reference
        try:
            index_expression(control)
        except ValueError:
            refusals.append(name)
        else:
            raise AssertionError(f"accepted changed source: {name}")
    definitions = []
    for name in LABELS:
        term = index_expression(bodies[name])
        definitions.append(f"def {name} : Index := fun _length request => {term}")
    code = (HERE / "model.lean").read_text() + "\n" + "\n".join(definitions) + "\n"
    return code + (HERE / "proofs.lean").read_text(), refusals


def finite_oracle(label, values, request):
    """Select in Python from the seed specification, independently of the derived Lean source."""
    count = len(values)
    computed = request
    if label == "shifted":
        computed += 1
    if not 0 <= request < count:
        return (computed, 255, 0, None)
    for address, value in enumerate(values):
        if address == computed:
            return (computed, address, value, address)
    return (computed, 254, 0, None)


def analyze(lines):
    seen = {}
    for line in lines:
        label, values, request, computed, slot, byte, actual = line.split("\t")
        key = (label, tuple(json.loads(values)), int(request))
        assert key not in seen
        seen[key] = (int(computed), int(slot), int(byte), None if actual == "-" else int(actual))
    results = {}
    witness = {}
    for label in LABELS:
        stats = dict.fromkeys(("admitted", "outside", "computed_in_range", "guard_refused",
                               "in_range_load", "requested_result", "wrong_address", "equal_byte_wrong_address"), 0)
        for size in range(4):
            for values in product(VECTORS, repeat=size):
                for request in range(-1, 4):
                    row = seen.pop((label, values, request))
                    assert row == finite_oracle(label, values, request), (label, values, request, row)
                    computed, slot, byte, actual = row
                    if not 0 <= request < size:
                        stats["outside"] += 1
                        continue
                    stats["admitted"] += 1
                    stats["computed_in_range"] += 0 <= computed < size
                    if actual is None:
                        stats["guard_refused"] += 1
                        witness.setdefault("no_load_at_tail", [values, request, row])
                        continue
                    assert actual == slot and 0 <= actual < size
                    stats["in_range_load"] += 1
                    stats["requested_result"] += (actual, byte) == (request, values[request])
                    stats["wrong_address"] += actual != request
                    if actual != request and byte == values[request]:
                        stats["equal_byte_wrong_address"] += 1
                        witness.setdefault("equal_byte_wrong_address", [values, request, row])
        results[label] = stats
    assert not seen
    return results, witness


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", type=Path, required=True)
    parser.add_argument("--lean", type=Path, required=True)
    parser.add_argument("--raw", type=Path, required=True)
    args = parser.parse_args()
    files = pinned(args.repo)
    case = json.loads(files[CASE])
    assert [(item["id"], item["dependencies"]) for item in case["obligations"]] == [("O1", []), ("O2", ["O1"])]
    past = json.loads(files[PRIOR])
    bodies = {"reference": past["direct_reference"]["canonicalBody"],
              "shifted": past["direct_shifted"]["canonicalBody"],
              "alternative": json.loads((HERE / "bodies.json").read_bytes())["alternative"]["canonicalBody"]}
    model, refusals = source_model(bodies)
    with TemporaryDirectory(prefix="pob025-lean-") as scratch:
        generated = Path(scratch) / "Generated.lean"
        generated.write_text(model)
        run = subprocess.run([args.lean, "--run", generated], cwd=scratch, text=True,
                             capture_output=True, timeout=90, check=False)
        if run.returncode or run.stderr:
            raise RuntimeError(run.stdout + run.stderr)
    output = run.stdout.splitlines()
    axioms = [line for line in output if "\t" not in line]
    rows = [line for line in output if "\t" in line]
    for name in ("direct_O1", "direct_O2", "alternative_O1", "alternative_O2", "physical_safe",
                 "reached_cast_exact", "signed_intermediates", "invalid_computed_index_has_no_load"):
        assert sum(line.startswith(f"'{name}'") for line in axioms) == 1, axioms
    assert len(axioms) == 8 and "sorryAx" not in "\n".join(axioms), axioms
    results, witnesses = analyze(rows)
    for name in ("reference", "alternative"):
        assert results[name]["admitted"] == results[name]["requested_result"] == 102
    assert results["shifted"]["guard_refused"] > 0 and results["shifted"]["equal_byte_wrong_address"] > 0
    header = "profile\tvalues\trequest\tcomputed\tslot\tbyte\tactual"
    args.raw.write_text("\n".join([header, *rows]) + "\n")
    receipt = {
        "compiled_proof_axioms": axioms,
        "lean_version": subprocess.check_output([args.lean, "--version"], text=True).strip(),
        "lean_executable_sha256": sha256(args.lean.read_bytes()).hexdigest(),
        "bodies_sha256": {name: sha256(body.encode()).hexdigest() for name, body in bodies.items()},
        "generated_lean_sha256": sha256(model.encode()).hexdigest(),
        "row_count": len(rows),
        "raw_sha256": sha256(args.raw.read_bytes()).hexdigest(),
        "observed": results,
        "witnesses": witnesses,
        "translator_refusals": refusals,
    }
    print(json.dumps(receipt, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
