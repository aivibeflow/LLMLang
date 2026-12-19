"""Check the five Dafny cases against eleven typed source abstracts and their exact receipts."""

from hashlib import sha256
import json
from pathlib import Path
import re
import runpy

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
CASES = {
    "P01": ("SNAPSHOT-PROOF", "SNAPSHOT-FAULT", "variants", "copy"),
    "P02": ("SIGNED-LOOP", "NATIVE-SEARCH", "cases", "search"),
    "P03": ("ORDERED-PASSES", "NATIVE-SORT", "variants", "sort_range"),
    "P04": ("ARENA-PROOF", "NATIVE-LINK", "variants", "connect"),
    "P05": ("ARENA-PROOF", "NATIVE-TREE", "runs", "count"),
}
METHODS = {"Copy": "P01", "Search": "P02", "Sort": "P03", "Link": "P04", "CountNodes": "P05"}
CLAUSE = re.compile(r"^\s*(requires|ensures|modifies|invariant|decreases)\b")
METHOD = re.compile(r"^method\s+(?:\{:[^}]+\}\s+)?(\w+)\b")


def digest(path):
    """Hash the exact artifact under review."""
    return sha256(path.read_bytes()).hexdigest()


def clauses(path):
    """Extract exact clause lines and reset the owner at each top-level declaration."""
    result = {case: [] for case in CASES}
    active = None
    for number, text in enumerate(path.read_text().splitlines(), 1):
        if match := METHOD.match(text):
            active = METHODS.get(match[1])
        elif text and not text[0].isspace() and text[0] not in "{}":
            active = None
        if active and (kind := CLAUSE.match(text)):
            result[active].append({"line": number, "kind": kind[1], "source": text.strip()})
    return result


def row(case, config):
    """Cross-check the proof artifact and its typed subjects against the native records."""
    proof_slug, native_slug, native_key, name = config
    proof = HERE.parent / f"DAFNY-{case}-{proof_slug}-01"
    native = HERE.parent / f"DAFNY-{case}-{native_slug}-01"
    proof_file, native_file = proof / "evidence.json", native / "evidence.json"
    receipt = json.loads(proof_file.read_bytes())
    native_receipt = json.loads(native_file.read_bytes())
    generated = proof / "Subjects.lean"
    assert digest(generated) == receipt["generated_sha256"]
    assert receipt["server_revision"] == "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
    assert all(digest(ROOT / path) == value for path, value in receipt["sources_sha256"].items())
    source = generated.read_text()
    named = [line.rsplit(" ", 1)[-1] for line in source.splitlines() if line.startswith("-- Exact inspected implementation ")]
    axioms = receipt["proof"].get("Subjects") or receipt["proof"]["pinned_instances"]
    assert len(named) == len(axioms) == len(receipt["subjects"])
    assert all("sorryAx" not in line for lines in receipt["proof"].values() for line in lines)
    checked = {}
    for label, subject in receipt["subjects"].items():
        predecessor = native_receipt[native_key][label]["subject"]
        identity = subject["implementation"]
        assert identity == predecessor["identities"][name] and named.count(identity) == 1
        status = subject.get("status") or subject["conditional_status"]
        assert status == predecessor["status"] == "ASSUMPTIONS_RECORDED"
        boundary = predecessor["boundary"]
        assert boundary["implementation_hash"] == identity
        assert boundary["primitive"] == "unsafe_source" and boundary["status"] == "ASSUMED"
        if "boundary" in subject:
            assert subject["boundary"] == boundary
        else:
            assert subject["self_callee"] == predecessor["callee_edge"] == identity
            assert subject["contract"] == predecessor["required_contract"]
        expected = (predecessor.get("source_sha256") or predecessor.get("subject_sha256")
                    or predecessor["body_sha256"])
        assert (subject.get("typed_subject_sha256") or subject["reported_source_sha256"]) == expected
        checked[label] = {
            "implementation": identity,
            "signature_hash": subject.get("signature_hash") or subject["signature"],
            "reported_subject_sha256": expected,
            "status": status,
        }
    assert len({record["signature_hash"] for record in checked.values()}) == 1
    return {
        "native_receipt_sha256": digest(native_file), "proof_receipt_sha256": digest(proof_file),
        "generated_source_sha256": digest(generated), "subjects": checked,
        "declined_shapes": len(receipt["declined_source_shapes"]), "lean_instances": axioms,
    }


def main():
    """Record a reproducible independent cross-reference without re-running native programs."""
    source = HERE.parent / "DAFNY-ACCEPTANCE-01/Cases.dfy"
    previous = HERE.parent / "DAFNY-NATIVE-TRANSFER-01"
    native_audit = runpy.run_path(str(previous / "check.py"))
    dafny, _ = native_audit["read"]("Dafny")
    outcomes = native_audit["check_dafny"](dafny)
    clauses_by_case = clauses(source)
    rows = {}
    for case, config in CASES.items():
        contract = clauses_by_case[case]
        assert any(clause["kind"] == "requires" for clause in contract)
        assert any(clause["kind"] == "ensures" for clause in contract)
        assert any(clause["kind"] == "decreases" for clause in contract) == (case != "P04")
        rows[case] = row(case, config) | {"dafny_clauses": contract}
    count = sum(len(case["subjects"]) for case in rows.values())
    assert count == len({subject["implementation"] for case in rows.values()
                         for subject in case["subjects"].values()}) == 11
    print(json.dumps({
        "dafny_source_sha256": digest(source), "dafny_outcomes": outcomes,
        "prior_native_audit_sha256": digest(previous / "evidence.json"), "subjects": count, "cases": rows,
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
