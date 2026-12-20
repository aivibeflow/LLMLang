"""Compare exact scalar checker cache reuse with clean Lean replay on changed obligations."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import platform
import runpy
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
RT = HERE.parent
DIRECT = RT / "NATIVE-VCG-DIRECT-SMT-01"
CHECK = RT / "NATIVE-VCG-INDEPENDENT-01"
PIN = "ebee7f6e4886527ea8682be3cb4711ded4517bf9"
HIGH = (1 << 63) - 1


def sha(raw):
    """Identify exact artifacts with bytes carried separately from the result."""
    return sha256(raw).hexdigest()


def canonical(value):
    """Encode an exact request identity independent of dictionary key order."""
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def replay(request, tool, script_check, folder, witness):
    """Freshly check a quantified refutation or a concrete refuting witness."""
    scope = request["scope"]
    domain, predicate = script_check["validate_binding"](
        scope["wire"], scope["formula"], scope["lower"], scope["upper"])
    expression = script_check["lean_term"](domain) + " ∧ " + script_check["lean_term"](predicate)
    proof = "import Std\ndef query (n : Int) : Prop := " + expression + "\n"
    if witness is None:
        proof += ("theorem fresh_claim (n : Int) : ¬ query n := by\n"
                  "  unfold query\n  intro h\n  simp_all <;> omega\n")
        outcome = "checked-refutation"
    else:
        proof += f"theorem fresh_claim : query ({witness} : Int) := by\n  unfold query\n  decide\n"
        outcome = "checked-witness"
    proof += "#print axioms fresh_claim\n"
    source = folder / "Check.lean"
    source.write_text(proof)
    raw = subprocess.run([str(tool), "-DwarningAsError=true", source.name], cwd=folder,
                         check=True, capture_output=True, text=True, timeout=30)
    assert not raw.stderr and raw.stdout.startswith("'fresh_claim' ") and "sorryAx" not in raw.stdout
    assert sha(tool.read_bytes()) == request["checker_sha256"]
    return {"status": outcome, "proof_sha256": sha(proof.encode()), "proof": proof, "axioms": raw.stdout.strip()}


def lookup(stored, request):
    """Reapply exact equality and immutable proof integrity at retrieval."""
    identity = sha(canonical(request))
    if stored["request_sha256"] != identity:
        return None
    if sha(stored["evidence"]["proof"].encode()) != stored["evidence"]["proof_sha256"]:
        return None
    return stored["evidence"]


def request_variants(source, lean, alternate, lower):
    """Make a small transition corpus with only the declared field changed per row."""
    typed = source["typed_query"]
    base = {
        "schema": "research-vcg-checked-cache/1", "checker_sha256": sha(lean.read_bytes()),
        "generator": "research-vir/1", "renderer": "qf-lia-scalar/1",
        "source_subject": typed["subject"], "target": "linux-x86_64-sysv", "policy": "independent-lean/1",
        "scope": {"lower": typed["lower"], "upper": typed["upper"],
                  "polarity": typed["question"], "formula": typed["formula"], "wire": source["wire_smt2"]},
    }
    broad = lower["Query"]("wide-domain", typed["subject"], typed["lower"], HIGH, typed["question"],
                           lower["paths"]({"kind": "checked-add-return", "slot": "input",
                                           "rhs_i64": 1, "overflow": "ArithmeticOverflow", "type": "I64"})[-1].guard,
                           "sat", HIGH)
    assert asdict_term(broad.formula) == typed["formula"]
    inverse = lower["Query"]("inverted-property", typed["subject"], typed["lower"], typed["upper"],
                             "negated overflow witness", lower["predicate"]("not", broad.formula), "sat", 0)

    def changed_scope(query):
        """Create a freshly rendered scope for a semantic request mutation."""
        return base | {"scope": {"lower": query.lower, "upper": query.upper, "polarity": query.question,
                                 "formula": asdict_term(query.formula), "wire": lower["compile_query"](query)}}

    return base, {
        "exact-repeat": (base, lean, None),
        "domain-widened": (changed_scope(broad), lean, HIGH),
        "polarity-reversed": (changed_scope(inverse), lean, 0),
        "different-source-envelope": (base | {"source_subject": sha(b"different research subject binding")}, lean, None),
        "different-generator-revision": (base | {"generator": "research-vir/2"}, lean, None),
        "different-target-premise": (base | {"target": "x86_64-model-only"}, lean, None),
        "different-evidence-policy": (base | {"policy": "independent-lean/2"}, lean, None),
        "different-actual-transport": (base | {"renderer": "qf-lia-scalar-spaced/1",
                                                "scope": base["scope"] | {"wire": "\n" + base["scope"]["wire"]}},
                                       lean, None),
        "different-actual-checker": (base | {"checker_sha256": sha(alternate.read_bytes())}, alternate, None),
    }


def asdict_term(term):
    """Convert typed term data to the same wire-independent JSON representation."""
    return {"op": term.op, "sort": term.sort, "atom": term.atom,
            "args": [asdict_term(argument) for argument in term.args]}


def checked_cache(base, variants, check, work):
    """Compare the cached path with a clean replay and preserve false reuse controls."""
    reference, lean, _ = variants["exact-repeat"]
    assert reference == base
    original = replay(base, lean, check, work, None)
    cached = {"request_sha256": sha(canonical(base)), "evidence": original}
    result = {}
    for name, (request, tool, witness) in variants.items():
        fresh = replay(request, tool, check, work, witness)
        available = lookup(cached, request)
        incremental = available if available is not None else replay(request, tool, check, work, witness)
        assert incremental == fresh
        assert (available is not None) == (name == "exact-repeat")
        formula_only_hit = request["scope"]["formula"] == base["scope"]["formula"]
        wire_only_hit = request["scope"]["wire"] == base["scope"]["wire"]
        result[name] = {
            "request": request, "exact_cache_hit": available is not None, "formula_only_hit": formula_only_hit,
            "wire_only_hit": wire_only_hit, "fresh": fresh, "incremental_agrees_with_fresh": True,
            "formula_only_retains_wrong_verdict": formula_only_hit and original["status"] != fresh["status"],
            "scope_witness": witness,
        }
    assert result["domain-widened"]["formula_only_retains_wrong_verdict"]
    assert all(not row["formula_only_retains_wrong_verdict"] for name, row in result.items() if name != "domain-widened")
    assert result["different-actual-transport"]["fresh"] == original
    assert result["different-actual-checker"]["fresh"]["proof"] == original["proof"]
    corrupt = cached | {"evidence": original | {"proof": original["proof"] + "\n"}}
    assert lookup(corrupt, base) is None
    return result, {"proof_integrity_rejected": True, "changed_proof_sha256": sha(corrupt["evidence"]["proof"].encode())}


def main():
    """Check each controlled request mutation under the applicable pinned tool and cache key."""
    cli = argparse.ArgumentParser(description=__doc__)
    for name in ("lean", "alternate_lean"):
        cli.add_argument(name, type=lambda value: Path(value).resolve(strict=True))
    tools = cli.parse_args()
    frozen = {}
    for folder in (DIRECT, CHECK):
        path = folder / "evidence.json"
        raw = path.read_bytes()
        assert raw == subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
        frozen[folder.name] = raw
    checked = json.loads(frozen[CHECK.name])
    assert sha(tools.lean.read_bytes()) == checked["lean_sha256"]
    alternate_version = subprocess.check_output([str(tools.alternate_lean), "--version"], text=True).strip()
    assert "version 4.34.0," in alternate_version and sha(tools.alternate_lean.read_bytes()) != checked["lean_sha256"]
    formulas = json.loads(frozen[DIRECT.name])
    lower = runpy.run_path(str(DIRECT / "check.py"))
    script_check = runpy.run_path(str(CHECK / "check.py"))
    base, mutations = request_variants(formulas["cases"]["increment.admitted-overflow"],
                                       tools.lean, tools.alternate_lean, lower)
    with TemporaryDirectory(prefix="llmlang-vcg-reuse-") as temporary:
        results, integrity = checked_cache(base, mutations, script_check, Path(temporary))
    print(json.dumps({
        "source_revision": PIN, "python": platform.python_version(), "alternate_lean_version": alternate_version,
        "scope": "candidate arithmetic theorem cache; no production policy or source admission",
        "predecessor_sha256": {name: sha(raw) for name, raw in frozen.items()},
        "cases": results, "stored_proof_integrity_control": integrity,
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
