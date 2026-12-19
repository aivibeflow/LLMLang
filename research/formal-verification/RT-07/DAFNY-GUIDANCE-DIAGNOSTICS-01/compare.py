"""Check exact per-hint deletions and compare Dafny and Toolchain diagnostic evidence."""

from collections import Counter
from hashlib import sha256
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
CORPUS = HERE.parent / "DAFNY-ACCEPTANCE-01"
CASE_LINES = {
    "P01": (12, 13, 14, 15),
    "P02": (35, 36, 37, 41, 44, 50),
    "P03": (65, 66, 67, 68, 69, 70, 74, 75, 76, 86, 88, 90, 94),
    "P04": (),
    "P05": (137,),
}
FAULT_LABEL = {"P01": "shifted", "P02": "stalled_lower", "P03": "duplicate_write",
               "P04": "unilateral", "P05": "wrong_child"}


def read(name):
    """Read exact experiment evidence from its archived fixture."""
    path = HERE / name
    return json.loads(path.read_bytes()), sha256(path.read_bytes()).hexdigest()


def ablations(document):
    """Independently check removed line spans and align solver outcomes by exact clause."""
    source = (CORPUS / "Cases.dfy").read_bytes()
    lines = source.splitlines(keepends=True)
    assert sha256(source).hexdigest() == document["sources_sha256"]["Cases.dfy"]
    compared = {}
    for solver, rows in document["outcomes"].items():
        seen = {case: [] for case in CASE_LINES}
        for row in rows:
            if row["variant"] != "single-hint-deletion":
                continue
            case, first, end = (row[key] for key in ("case", "line", "end_line"))
            seen[case].append(first)
            assert end == (89 if first == 88 else first)
            assert source.splitlines()[first - 1].lstrip().startswith(row["kind"].encode() + b" ")
            assert b"".join(lines[first - 1:end]).decode().strip() == row["text"]
            modified = b"".join(lines[:first - 1]) + (b"\n" * (end - first + 1)) + b"".join(lines[end:])
            assert sha256(modified).hexdigest() == row["source_sha256"]
            key = f"{case}:{first}"
            pair = compared.setdefault(key, {"case": case, "line": first, "kind": row["kind"],
                                              "source_sha256": row["source_sha256"], "profiles": {}})
            assert pair["source_sha256"] == row["source_sha256"] and solver not in pair["profiles"]
            pair["profiles"][solver] = {"verdict": row["verdict"], "errors": row["errors"], "issues": row["issues"]}
        assert {case: tuple(numbers) for case, numbers in seen.items()} == CASE_LINES
    assert all(set(row["profiles"]) == set(document["outcomes"]) for row in compared.values())
    return compared


def routes(dafny, toolchain):
    """Record exact Toolchain primitive scope alongside the archived Dafny fault diagnostics."""
    result = {}
    for case, fault in FAULT_LABEL.items():
        profiles = {}
        for solver, rows in dafny["outcomes"].items():
            reference, = (row for row in rows if row["case"] == case and row["variant"] == "reference")
            mutant, = (row for row in rows if row["case"] == case and row["variant"] == "fault")
            assert reference["verdict"] == "verified" and mutant["verdict"] == "unproved-obligation"
            assert len(mutant["issues"]) == mutant["errors"]
            profiles[solver] = {"reference_verified_units": reference["verified"], "fault_issues": mutant["issues"]}
        native = {}
        for label in ("reference", fault):
            entry = toolchain["cases"][case][label]
            report = entry["report"]
            primitive, = report["primitive_boundaries"]
            assert report["status"] == "ASSUMPTIONS_RECORDED" and not report["checks"]
            assert not report["no_behavioral_obligations"]
            assert primitive["primitive"] == "unsafe_source" and primitive["status"] == "ASSUMED"
            assert primitive == entry["subject"]["boundary"]
            native[label] = {"implementation": primitive["implementation_hash"], "status": report["status"],
                             "behavioral_checks": len(report["checks"]), "boundary": primitive["primitive"],
                             "boundary_status": primitive["status"]}
        assert native[fault]["implementation"] != native["reference"]["implementation"]
        result[case] = {"dafny": profiles, "toolchain": native}
    return result


def main():
    """Write the deterministic cross-tool comparison and exact ablation witness ledger."""
    dafny, dafny_sha = read("evidence.json")
    toolchain, toolchain_sha = read("toolchain.json")
    clauses = ablations(dafny)
    classification = Counter()
    per_case = {case: Counter() for case in CASE_LINES}
    for row in clauses.values():
        verdicts = {profile["verdict"] for profile in row["profiles"].values()}
        outcome = verdicts.pop() if len(verdicts) == 1 else "profiles-differ"
        classification[outcome] += 1
        per_case[row["case"]][outcome] += 1
    print(json.dumps({"dafny_receipt_sha256": dafny_sha, "toolchain_receipt_sha256": toolchain_sha,
                      "classification": classification, "counts_by_case": per_case,
                      "single_deletions": clauses, "routes": routes(dafny, toolchain)}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
