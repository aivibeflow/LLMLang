"""Independently reconcile the source receipts and named proof-reference lines."""

import argparse
from collections import Counter
from hashlib import sha1, sha256
import json
from pathlib import Path
import re
import tarfile

HERE = Path(__file__).resolve().parent
ANCHORS = {
    "proof/crefine/X64/Init_C.thy": {17: "axiomatization where init_refinement_C"},
    "proof/crefine/X64/Refine_C.thy": {
        11: "Init_C", 905: "lemma refinement2_both:", 918: "init_refinement_C",
        992: "theorem refinement2:", 995: "by (rule refinement2_both)",
        1004: "theorem seL4_refinement:", 1006: "refinement refinement2 refinement_trans",
        1108: "theorem true_refinement:", 1111: "refinement_trans[OF _ refinement2]",
    },
    "proof/refine/KernelInit_R.thy": {17: "axiomatization where", 18: "init_refinement:"},
    "proof/refine/Refine.thy": {
        13: "KernelInit_R", 652: "lemma ckernel_invariant:",
        663: "init_refinement", 665: "akernel_init_invs",
        769: "lemma fw_sim_A_H:", 777: "rule init_refinement",
        842: "theorem refinement:", 847: "rule ckernel_invariant", 848: "rule fw_sim_A_H",
    },
    "proof/invariant-abstract/KernelInit_AI.thy": {15: "axiomatization where", 16: "akernel_init_invs:"},
    "lib/Eisbach_Tools/Apply_Trace.thy": {51: 'Thm.add_oracle (Binding.name "count_cheat"', 188: "raw_primitive_text (clear_deps)"},
    "lib/crunch-cmd.ML": {472: "Goal.skip_proofs_enabled", 473: "Skip_Proof.cheat_tac"},
    "tools/c-parser/modifies_proofs.ML": {206: "sorry_modifies_proofs", 207: "quick_and_dirty", 208: "Skip_Proof.cheat_tac"},
}


def rows(folder, report, name):
    data = (folder / name).read_bytes()
    assert sha256(data).hexdigest() == report["raw_receipts_sha256"][name]
    return [json.loads(line) for line in data.splitlines()]


def summarize(folder, report):
    roots = rows(folder, report, "root-entries.jsonl")
    edges = rows(folder, report, "theory-edges.jsonl")
    ml = rows(folder, report, "ml-edges.jsonl")
    files = rows(folder, report, "files.jsonl")
    summary = report["summary"]
    by_marker = Counter()
    by_placement = Counter()
    for row in files:
        for marker in row["markers"]:
            by_marker[marker["kind"]] += 1
            by_placement[f"{row['placement']}/{marker['kind']}"] += 1
    contextual = Counter()
    for edge in edges:
        assert len(set(edge["contexts"])) == len(edge["contexts"])
        contextual[edge["resolution"]] += len(edge["contexts"])
    assert by_marker == summary["markers"] and by_placement == summary["marker_placement"]
    assert Counter(f"{file['origin']}/{file['placement']}" for file in files) == summary["distinct_scanned_files"]
    assert Counter(edge["resolution"] for edge in edges) == summary["distinct_theory_source_edges"]
    assert contextual == summary["theory_edge_resolutions_by_session_context"]
    assert Counter(edge["resolution"] for edge in ml) == summary["distinct_ml_edge_resolutions"]
    assert Counter(row["resolution"] for row in roots if not row["condition"]) == summary["active_root_entry_resolutions"]
    assert sum(1 for row in roots if row["condition"]) == summary["inactive_root_entries"]
    assert len({row["session"] for row in roots}) == summary["root_declarations"]
    assert len({row["path"] for row in files}) == len(files)
    assert summary["proof_sessions_executed"] == 0
    assert {"sorry", "oracle", "cheat"}.isdisjoint(by_marker)
    return {row["path"]: row for row in files}


def check_source(archive, report, files):
    assert sha256(archive.read_bytes()).hexdigest() == report["inputs"]["archive_sha256"]
    prefix = "l4v-" + report["inputs"]["l4v"]
    expected = ANCHORS | {
        "tools/autocorres/experiments/alloc-proof/Alloc_Simp.thy": {109: "sorry"},
        "tools/autocorres/Auto_Separation_Algebra.thy": {391: "Skip_Proof.cheat_tac"},
    }
    recorded = files | report["nearby_source_controls"]
    with tarfile.open(archive) as tar:
        for path, checks in expected.items():
            data = tar.extractfile(f"{prefix}/{path}").read()
            digest = sha1(f"blob {len(data)}\0".encode() + data).hexdigest()
            assert digest == recorded[path].get("git_blob", recorded[path].get("digest")), path
            text = data.decode().splitlines()
            assert all(anchor in text[line - 1] for line, anchor in checks.items()), path
        # Independent line-anchored extraction of actual outer axiom command sites
        # from the pinned byte streams for all files with recorded candidates.
        for path, row in files.items():
            axioms = {marker["line"] for marker in row["markers"] if marker["kind"] == "axiomatization"}
            if axioms:
                assert row["origin"] == "tracked"
                lines = tar.extractfile(f"{prefix}/{path}").read().decode().splitlines()
                expected = {line for line, text in enumerate(lines, 1) if re.match(r"^\s*axiomatization\b", text)}
                assert axioms == expected, path


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("receipts", type=Path, nargs="?", default=HERE)
    args = parser.parse_args()
    report = json.loads((args.receipts / "evidence.json").read_bytes())
    files = summarize(args.receipts, report)
    check_source(args.archive, report, files)
    print("Independent totals and pinned named proof-reference lines verified")


if __name__ == "__main__":
    main()
