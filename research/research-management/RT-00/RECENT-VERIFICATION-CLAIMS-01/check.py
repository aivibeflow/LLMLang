"""Independently reconcile selected native VCG, certificate, provenance and X64 claims."""

from collections import Counter
from functools import cache
import gzip
from hashlib import sha256
import json
from pathlib import Path
import platform
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "bbc4d2efdaea105036ec12b2eee164e3eb0be40c"
RT00 = "research/research-management/RT-00/"
RT07 = "research/formal-verification/RT-07/"
RT33 = "research/formal-verification/RT-33/"
RT38 = "research/runtime-and-systems/RT-38/"
INPUTS = {}


def digest(raw):
    """Identify each immutable audit input."""
    return sha256(raw).hexdigest()


@cache
def archived(path, revision=PIN):
    """Read a pinned artifact independently of the working tree."""
    raw = subprocess.check_output(["git", "show", f"{revision}:{path}"], cwd=ROOT)
    INPUTS[f"{revision}:{path}"] = digest(raw)
    return raw


def receipt(prefix, study):
    """Decode the evidence ledger at the fixed study revision."""
    return json.loads(archived(prefix + study + "/evidence.json"))


def key(row):
    """Index one audited historical field by its receipt and exact label."""
    return row["receipt"], row["field"], row["label"]


def provenance():
    """Prove the audited identities partition the prior candidate set and check every selected blob."""
    origin = receipt(RT00, "RECEIPT-ALL-FILE-TYPES-01")
    tree = origin["review_tree"]
    expected = {key(row): row["sha256"] for row in origin["results"] if row["disposition"] == "content-candidates"}
    counts = Counter()
    actual = {}
    for number in ("01", "02", "03"):
        cohort = receipt(RT00, "RECEIPT-PRODUCER-PATHS-" + number)
        assert cohort["archived_tree"] == tree
        for row in cohort["fields"]:
            identity = key(row)
            assert identity not in actual
            chosen = row["verified_producer_path"]
            assert chosen in row["candidates"]
            material = archived(chosen, row.get("input_revision", tree))
            assert material == archived(chosen, tree)
            actual[identity] = digest(material)
            counts[number] += 1
    assert actual == expected and counts == {"01": 61, "02": 86, "03": 42}
    return {"selected_fields": len(actual), "cohort_fields": counts, "review_tree": tree}


def scalar_certificates():
    """Compare raw CPC streams and query bytes with independently proven UNSAT and Alethe reports."""
    cpc = receipt(RT33, "CPC-SCALAR-CLOSURE-01")
    alethe = receipt(RT33, "ALETHE-CERTIFICATE-SCOPE-01")
    base_bytes = archived(RT33 + "NATIVE-VCG-DIRECT-SMT-01/evidence.json")
    base = json.loads(base_bytes)["cases"]
    assert digest(base_bytes) == cpc["query_source_sha256"] == alethe["direct_query_receipt_sha256"]
    proof_bytes = archived(RT33 + "CPC-SCALAR-CLOSURE-01/proofs.json.gz")
    assert digest(proof_bytes) == cpc["proof_archive_sha256"]
    proofs = json.loads(gzip.decompress(proof_bytes))
    assert proofs.keys() == cpc["results"].keys()
    seen = {}
    for label, record in proofs.items():
        query = record["query"]
        assert record["wire"] == base[query]["wire_smt2"]
        assert record["stdout"] == "unsat\n(\n" + record["proof"] + ")\n" and record["stderr"] == ""
        assert cpc["results"][label]["proof_sha256"] == digest(record["proof"].encode())
        assert cpc["results"][label]["status"] == "checked-runtime"
        if query in seen:
            assert record["proof"] == seen[query]
        seen[query] = record["proof"]
    assert set(seen) == set(alethe["cases"]) and len(seen) == 12 and len(proofs) == 24
    results = Counter()
    for case in alethe["cases"].values():
        for export in case["exports"].values():
            assert not export["strictly_checked"]
            results[export["checker_status"]] += 1
    assert results == {"holey": 30, "invalid": 18}
    upstream = receipt(RT07, "LOGOS-VERDICT-PROOF-01")
    theorem = upstream["theorems"]["correct___logos_check_proof"]
    assert theorem["total_axioms"] == 2121 and theorem["native_decide_axioms"] == 2118
    return {"queries": len(seen), "cpc_runtime_checks": len(proofs), "alethe_unclosed_checks": results,
            "upstream_verdict_axiom_counts": {"total": theorem["total_axioms"], "native": theorem["native_decide_axioms"]},
            "bound_refusal_controls": len(cpc["negative_controls"])}


def drat_endings():
    """Recompute which raw proof bodies need cleanup removal and compare DRAT and LRAT identities."""
    drat = receipt(RT33, "DRAT-MATCHED-SCOPE-01")
    raw_lrat = archived(RT33 + "LRAT-CHECKER-BASELINE-01/evidence.json")
    assert digest(raw_lrat) == drat["lrat_receipt_sha256"]
    original = json.loads(raw_lrat)["positive_inputs"]
    cleanup = {}
    for name, record in drat["checks"].items():
        assert record["query"] == original[name]["cnf"]
        assert digest(record["drat"].encode()) == record["drat_sha256"]
        assert original[name]["certificate_sha256"] == record["lrat_sha256"]
        before, delimiter, after = record["drat"].partition("\n0\n")
        prefix = before + delimiter if delimiter else "0\n"
        if not delimiter:
            assert record["drat"].startswith(prefix)
            after = record["drat"][len(prefix):]
        assert record["strict_prefix"] == prefix
        cleanup[name] = len(after.splitlines())
        assert all(line.startswith("d ") for line in after.splitlines())
        assert record["reference_checker"]["exit"] == record["strict_prefix_checker"]["exit"] == 0
    assert cleanup == {"unit": 1, "implication": 1, "four": 0}
    no_final = [name for name, row in drat["controls"].items() if row["profile"] != "eligible"
                and (row["reference_checker"] or {}).get("verdict") == "VERIFIED"]
    assert sorted(no_final) == ["four_without_final", "unit_without_bytes"]
    return {"cleanup_rows_after_first_empty": cleanup, "checker_success_without_final": no_final}


def x64_layout():
    """Recompute range arithmetic and compare the attached independent readelf view."""
    layout = receipt(RT38, "X64-ELF-CLOSURE-01")
    code, data = layout["segments"]
    for segment, material in zip((code, data), layout["file_material_hex"], strict=True):
        assert len(bytes.fromhex(material)) == segment["file_size"]
        assert segment["offset"] + segment["file_size"] <= layout["size_bytes"]
        assert segment["virtual"] >= (1 << 64) - (1 << 47)
        assert (segment["virtual"] - segment["physical"]) == code["virtual"] - code["physical"]
        assert f"{segment['virtual']:016x}" in layout["readelf_view"]
    padding = data["memory_size"] - data["file_size"]
    assert padding == 40 and layout["entry"] == code["virtual"]
    assert (code["flags"], data["flags"]) == (5, 6)
    assert code["virtual"] + code["memory_size"] <= data["virtual"]
    assert code["physical"] + code["memory_size"] <= data["physical"]
    source = receipt(RT38, "X64-MODEL-SOURCE-SCOPE-01")
    assert source["replayed_simulation_or_theorems"] == 0
    assert any("application-level view" in anchor for anchor in source["sources"]["sail-validation"]["anchors"])
    return {"zero_fill_bytes": padding, "metadata_controls": len(layout["refused_mutation_sha256"]),
            "theorem_reports": len(layout["lean"]["axioms"]), "model_source_blobs": len(source["sources"])}


def processes():
    """Reconcile process status independently using preserved exit codes and output bytes."""
    runtime = receipt(RT33, "NATIVE-VCG-PROCESS-01")
    failures = runtime["fault_controls"]
    for label in ("deadline", "signal", "error"):
        result = failures[label]
        assert bytes.fromhex(result["stdout_hex"]) == b"unsat\n" and result["exit"] in (-9, 3)
    assert failures["deadline"]["status"] != failures["signal"]["status"]
    for row in runtime["solver_limits"].values():
        assert row["exit"] == 0 and bytes.fromhex(row["stdout_hex"]) == b"unknown\n"
    assert runtime["cold"] == runtime["recovery"]
    migration = receipt(RT33, "NATIVE-VCG-CLEAN-01")
    limited = migration["production"]["discovery_limited"]
    legacy = migration["production"]["explicit_legacy"]
    assert limited.keys() == legacy.keys()
    for name, row in limited.items():
        assert row["boogie_sha256"] == legacy[name]["boogie_sha256"]
        assert row["identities"] == legacy[name]["identities"]
        assert not row["published"] and row["status"] == "ERROR"
    count = Counter(row["status"] for row in legacy.values())
    assert count == {"VERIFIED": 4, "REJECTED": 3}
    return {"worker_faults": len(failures), "identical_recovery": len(runtime["recovery"]),
            "limited_production": len(limited), "legacy_statuses": count,
            "detached_theorems": migration["independent"]["theorems"]}


def model_proofs():
    """Match exact subject files and retained theorem assumptions for the loop and call rules."""
    loop = receipt(RT33, "NATIVE-VCG-LOOP-01")
    recursion = receipt(RT33, "NATIVE-VCG-RECURSION-01")
    for evidence in (loop, recursion):
        assert all(digest(archived(path)) == expected for path, expected in evidence["sources_sha256"].items())
    term_names = [line.split("'")[1] for line in loop["axiom_reports"]["CopyCase"]]
    assert {"CopyLoopVC.direct_obligations", "CopyLoopVC.terminating", "CopyLoopVC.stutter_never_exits"} <= set(term_names)
    edges = {name: [row["operand"] for row in subject["occurrences"]] for name, subject in recursion["subjects"].items()}
    assert edges == {"reference": ["left", "right"], "wrong_child": ["left", "left"]}
    assert len(recursion["axioms"]["Recursion"]) == 7
    return {"loop_generic_theorems": len(loop["axiom_reports"]["Rules"]), "loop_instance_theorems": len(term_names),
            "recursive_occurrences": edges, "recursion_theorems": len(recursion["axioms"]["Recursion"])}


def main():
    """Serialize the independent assertions and every read input with exact provenance."""
    claims = {"provenance": provenance(), "scalar_certificates": scalar_certificates(), "drat_endings": drat_endings(),
              "x64_layout": x64_layout(), "processes": processes(), "model_proofs": model_proofs()}
    print(json.dumps({"source_revision": PIN, "claims": claims, "inputs": INPUTS, "python": platform.python_version(),
                      "git": subprocess.check_output(["git", "--version"], text=True, cwd=ROOT).strip()},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
