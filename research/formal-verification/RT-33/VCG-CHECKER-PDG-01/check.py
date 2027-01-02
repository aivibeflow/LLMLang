"""Bind exact scalar checker routes to a proof dependency graph with explicit trust premises."""

from dataclasses import asdict, replace
from gzip import decompress
from hashlib import sha256
import json
from pathlib import Path
import platform
import re
import runpy
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "3c466b87024d55702f542a4009dad6679b88213b"
RT = HERE.parent
INPUTS = {
    "direct": RT / "NATIVE-VCG-DIRECT-SMT-01/evidence.json",
    "kernel": RT / "NATIVE-VCG-INDEPENDENT-01/evidence.json",
    "reader": RT / "NATIVE-VCG-INDEPENDENT-01/check.py",
    "stored": RT / "NATIVE-VIR-SPG-01/evidence.json",
    "cpc": RT / "CPC-SCALAR-CLOSURE-01/evidence.json",
    "raw_cpc": RT / "CPC-SCALAR-CLOSURE-01/proofs.json.gz",
    "audit": RT.parent / "RT-07/LOGOS-VERDICT-PROOF-01/rebuild-evidence.json",
    "closure": RT.parent / "RT-32/TRANSITIVE-CLOSURE-01/closure.py",
}
PROFILE = "typed-integer-refutation/1"
PRODUCER = "scoped-checker-receipt-assembly/1"


def bytes_at_pin(path):
    """Read immutable checker, query and provenance inputs."""
    blob = subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    assert blob == path.read_bytes()
    return blob


def sha(blob):
    """Identify the exact archived bytes of one artifact."""
    return sha256(blob).hexdigest()


def observations(data, calc, reader, label, row):
    """Link the typed subject, wire, kernel theorem and both genuine CPC exports."""
    typed = row["typed_query"]
    wire = row["wire_smt2"]
    wire_sha = sha(wire.encode())
    assert wire_sha == row["wire_sha256"]
    reader["validate_binding"](wire, typed["formula"], typed["lower"], typed["upper"])
    subject = data["stored"]["subjects"][label.split(".")[0]]
    assert subject["identity"] == typed["subject"] == calc(subject["binding"])
    theorem = "checked_" + re.sub(r"[-.]", "_", label) + "_unsat"
    kernel = data["kernel"]
    axioms = kernel["kernel_axioms"][theorem]
    assert set(axioms) <= {"propext", "Classical.choice", "Quot.sound"}
    assert f"theorem {theorem} (n : Int)" in kernel["generated_lean"]
    certificates = {}
    for mode in ("dsl", "no-trust"):
        export_key = f"{mode}-{label}".replace(".", "-")
        result = data["cpc"]["results"][export_key]
        raw = data["raw_cpc"][export_key]
        assert result["query"] == raw["query"] == label and raw["mode"] == result["mode"] == mode
        assert raw["wire"] == wire and result["status"] == "checked-runtime"
        assert result["proof_sha256"] == sha(raw["proof"].encode())
        assert raw["exit"] == 0 and not raw["stderr"] and raw["stdout"].startswith("unsat\n")
        certificates[mode] = result["proof_sha256"]
    assert certificates["dsl"] == certificates["no-trust"]
    return {
        "typed_sha": calc(typed), "wire_sha": wire_sha, "subject_sha": typed["subject"],
        "theorem": theorem, "axioms": axioms, "cpc_proofs": certificates,
        "kernel_source_sha": kernel["generated_lean_sha256"],
    }


def graph(lib, key, observed, modules_sha, assumption_tag):
    """Derive expected obligations before accepting either kind of checker receipt."""
    claim = lib["Claim"]
    binding = claim("exact-query-binding", observed["typed_sha"], observed["wire_sha"], PROFILE)
    subject = claim("stored-subject", observed["subject_sha"], "typed-scalar-envelope", PROFILE)
    kernel = claim("kernel-refutation", observed["typed_sha"], observed["theorem"], PROFILE)
    foreign = claim("external-runtime-refutation", observed["typed_sha"], "Logos-runtime", PROFILE)
    authority = claim("assumption", modules_sha, assumption_tag, PROFILE)
    roots = {route: claim("query-refutation", observed["typed_sha"], f"{key}/{route}", PROFILE)
             for route in ("kernel", "external")}
    return roots, {
        subject: (), binding: (subject,), kernel: (binding,), foreign: (binding, authority), authority: (),
        roots["kernel"]: (binding, kernel), roots["external"]: (binding, foreign),
    }, {"binding": binding, "subject": subject, "foreign": foreign, "kernel": kernel, "authority": authority}


def close(lib, root, inventory, receipts, toolchain):
    """Summarize the closure status without confusing an external check with a verdict."""
    report = lib["evaluate"](root, inventory, receipts, producer=PRODUCER, toolchain=toolchain)
    return {"digest": report.evidence_digest, "visited_checked_claims": len(report.evidence),
            "blockers": [{"claim": asdict(claim), "reason": reason} for claim, reason in report.blockers]}


def compare(lib, label, observed, modules_sha, assumption_tag, toolchain):
    """Accept the exact kernel route and challenge independent foreign-route closure."""
    roots, inventory, nodes = graph(lib, label, observed, modules_sha, assumption_tag)
    artifacts = {nodes["subject"]: observed["subject_sha"],
                 nodes["binding"]: observed["wire_sha"],
                 nodes["kernel"]: observed["kernel_source_sha"],
                 nodes["foreign"]: observed["cpc_proofs"]["no-trust"]}
    receipt = lib["Receipt"]
    receipts = {node: receipt(node, tuple(sorted(expected)), PRODUCER, toolchain, "checked",
                              artifacts.get(node, lib["digest"](asdict(node))))
                for node, expected in inventory.items() if node != nodes["authority"]}
    result = {route: close(lib, root, inventory, receipts, toolchain) for route, root in roots.items()}
    assert result["kernel"]["digest"] is not None and result["kernel"]["visited_checked_claims"] == 4
    assert result["external"]["digest"] is None
    assert [r["reason"] for r in result["external"]["blockers"]] == ["unresolved-assumption"]
    alternatives = {
        "dropped-foreign-trust-edge": ("external", nodes["foreign"],
                                       replace(receipts[nodes["foreign"]], requires=(nodes["binding"],)),
                                       "incomplete-or-different-dependencies"),
        "missing-transitive-query-binding": ("kernel", nodes["binding"], None, "pending-receipt"),
        "wrong-lean-provenance": ("kernel", nodes["kernel"],
                                 replace(receipts[nodes["kernel"]], toolchain="unrecognized"), "wrong-provenance"),
        "unsupported-binding": ("kernel", nodes["binding"],
                                replace(receipts[nodes["binding"]], result="unsupported"), "unsupported"),
        "solver-only-foreign": ("external", nodes["foreign"],
                                replace(receipts[nodes["foreign"]], result="solver-only-unsat"), "solver-only-unsat"),
    }
    for control, (route, node, changed, expected) in alternatives.items():
        modified = dict(receipts)
        if changed is None:
            modified.pop(node)
        else:
            modified[node] = changed
        replay = close(lib, roots[route], inventory, modified, toolchain)
        assert replay["digest"] is None and [r["reason"] for r in replay["blockers"]] == [expected]
        result[control] = replay
    result["inventory"] = [{"claim": asdict(node), "requires": [asdict(dep) for dep in deps]}
                           for node, deps in sorted(inventory.items())]
    return result


def main():
    """Separate 12 kernel closures and 24 external observations under the exact query profile."""
    inputs = {name: bytes_at_pin(path) for name, path in INPUTS.items()}
    data = {key: json.loads(blob) for key, blob in inputs.items() if key not in {"raw_cpc", "closure", "reader"}}
    data["raw_cpc"] = json.loads(decompress(inputs["raw_cpc"]))
    reader = runpy.run_path(str(INPUTS["reader"]))
    lib = runpy.run_path(str(INPUTS["closure"]))
    calc = lib["digest"]
    cpc, audit, kernel = (data[name] for name in ("cpc", "audit", "kernel"))
    exact_links = {"query_source_sha256": "direct", "upstream_axiom_receipt_sha256": "audit",
                   "independent_receipt_sha256": "kernel", "proof_archive_sha256": "raw_cpc"}
    assert all(cpc[field] == sha(inputs[label]) for field, label in exact_links.items())
    assert kernel["generated_lean_sha256"] == sha(kernel["generated_lean"].encode())
    assert kernel["direct_query_receipt_sha256"] == sha(inputs["direct"])
    modules = cpc["logos_modules_sha256"]
    assert audit["api_correct_olean_sha256"] == modules["verification/.lake/build/lib/lean/Cpc/ApiCorrect.olean"]
    assert audit["logos_revision"] == cpc["logos_revision"]
    native = audit["theorems"]["correct___logos_verdict"]
    assert native["native_decide_axioms"] == 2118 and native["total_axioms"] == 2121
    toolchain = calc({"lean": kernel["lean_sha256"], "logos": modules, "closure": sha(inputs["closure"])})
    cases = {name: row for name, row in data["direct"]["cases"].items()
             if row["typed_query"]["expected_search_result"] == "unsat"}
    assert len(cases) == 12 and len(cpc["results"]) == 2 * len(cases)
    results = {}
    for name, row in cases.items():
        bound = observations(data, calc, reader, name, row)
        results[name] = {"evidence": bound, "closures": compare(
            lib, name, bound, calc(modules), native["set_sha256"], toolchain)}
    print(json.dumps({"pin": PIN, "python": platform.python_version(), "profile": PROFILE,
                      "inputs": {str(INPUTS[name].relative_to(ROOT)): sha(blob) for name, blob in inputs.items()},
                      "foreign_verdict_boundary": native, "toolchain_profile_sha256": toolchain,
                      "externally_observed_verdicts": len(cpc["results"]),
                      "independent_kernel_closures": len(results), "cases": results},
                     sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
