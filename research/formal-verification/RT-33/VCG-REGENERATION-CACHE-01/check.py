"""Compare exact versioned generation and proof reuse with clean replay of actual stored bodies."""

import argparse
from dataclasses import asdict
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
PIN = "f6dabf6839f72244d7ce09399fa4e6919a17e073"
HIGH = 2**63 - 1
SYMBOLIC = RT / "NATIVE-VCG-SYMBOLIC-PATHS-01"
PAIRED = RT / "NATIVE-VCG-PAIRED-01/evidence.json"
MODULES = {
    "Paths": RT / "NATIVE-VCG-PATHS-01/Paths.lean",
    "Decoder": RT / "NATIVE-VIR-LEAN-DECODER-01/Decoder.lean",
    "Symbolic": SYMBOLIC / "Symbolic.lean",
    "Emit": SYMBOLIC / "Emit.lean",
}
HELPERS = {
    "emit": SYMBOLIC / "check.py",
    "paths": RT / "NATIVE-VCG-SYMBOLIC-SMT-01/check.py",
    "direct": RT / "NATIVE-VCG-DIRECT-SMT-01/check.py",
    "reader": RT / "NATIVE-VCG-INDEPENDENT-01/check.py",
    "proof": RT / "NATIVE-VCG-REUSE-01/check.py",
}
TYPED_IR = ROOT / "research/PROTOTYPES/DEPENDENCY-GRAPH-01/src"


def sha(data):
    """Identify immutable exact bytes."""
    return sha256(data).hexdigest()


def canonical(value):
    """Serialize versioned research keys without dictionary insertion order."""
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def exact(path):
    """Read previous research bytes at the pinned version."""
    data = subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    assert data == path.read_bytes()
    return data


def subject(row):
    """Retain the exact stored implementation, contract and source identity."""
    return {key: row[key] for key in ("exact_source", "signature", "identities", "row_content_hash",
                                     "contract_ir_sha256", "provided_domain")}


def regenerate(lean, runner, root, binding):
    """Run the actual Lean emitter against the exact archived body and signature."""
    signature = json.dumps(binding["signature"])
    source = json.dumps(binding["exact_source"])
    script = ("import Emit\nopen NativeVCGSymbolicEmit\n"
              f'#eval emitStored "requested" {signature} {source}\n')
    (root / "Requested.lean").write_text(script)
    text = runner(lean, root, "Requested.lean")
    record = json.loads(text)
    assert record["case"] == "requested" and set(record) == {"case", "paths"}
    return {"compiler_input_sha256": sha(script.encode()), "emitted_sha256": sha(text.encode()),
            "paths": record["paths"]}


def construct(helpers, generation_key, emitted, binding, tool_identity, request_changes):
    """Bind the emitted overflow guards to current scope, checker and policy."""
    direct, typed = helpers["direct"], helpers["paths"]
    conditions = [typed["guard"](direct, path) for path in emitted["paths"] if path["exit"] == "overflow"]
    formula = direct["chain"]("or", conditions, False)
    lower, upper = request_changes["bounds"]
    question = direct["Query"]("admitted-overflow", sha(canonical(binding)), lower, upper,
                               "exists permitted input with overflow", formula, "unchecked")
    wire = direct["compile_query"](question)
    if request_changes["renderer"] == "spaced/1":
        wire = "\n" + wire
    return {
        "schema": "generated-proof-applicability/1", "checker_sha256": tool_identity,
        "generation_key": generation_key, "generated_artifact_sha256": sha(canonical(emitted)),
        "request_subject": question.subject,
        "target": "linux-x86_64-sysv", "renderer": request_changes["renderer"],
        "policy": request_changes["policy"], "query_pipeline_sha256": request_changes["pipeline"],
        "scope": {"lower": lower, "upper": upper, "polarity": question.question,
                  "formula": json.loads(canonical(asdict(formula))), "wire": wire},
    }


def scenario(stored):
    """Keep repeat, exact stored rebinding and controlled proof-context variations ordered."""
    narrow = subject(stored["increment_reference"]["legacy"])
    wide = subject(stored["saturating_fault"]["legacy"])
    changed = subject(stored["increment_fault"]["legacy"])
    guarded = subject(stored["guarded_reference"]["legacy"])
    assert narrow["exact_source"] == wide["exact_source"] and narrow["identities"]["goal"] != wide["identities"]["goal"]
    assert narrow["provided_domain"][1] == HIGH - 1 and wide["provided_domain"][1] == HIGH
    assert narrow["identities"]["goal"] == changed["identities"]["goal"]
    return [
        ("first", narrow, "native", "canonical/1", "scalar-lean/1", None, False, False),
        ("exact-repeat", narrow, "native", "canonical/1", "scalar-lean/1", None, True, True),
        ("real-wider-contract", wide, "native", "canonical/1", "scalar-lean/1", HIGH, False, False),
        ("real-body-edit", changed, "native", "canonical/1", "scalar-lean/1", HIGH - 1, False, False),
        ("restored-exact", narrow, "native", "canonical/1", "scalar-lean/1", None, True, True),
        ("alternate-renderer", narrow, "native", "spaced/1", "scalar-lean/1", None, True, False),
        ("alternate-checker", narrow, "alternate", "canonical/1", "scalar-lean/1", None, True, False),
        ("alternate-policy", narrow, "native", "canonical/1", "scalar-lean/2", None, True, False),
        ("real-other-source", guarded, "native", "canonical/1", "scalar-lean/1", None, False, False),
        ("restore-wider", wide, "native", "canonical/1", "scalar-lean/1", HIGH, True, True),
    ]


def kernel_check(helpers, request, tool, directory, witness, emitted):
    """Replay the actual Lean proposition and independently check witness path selection."""
    if witness is not None:
        chosen = helpers["emit"]["selected"](emitted["paths"], witness, 17)
        assert chosen == [("overflow", 0, 17)]
    return helpers["proof"]["replay"](request, tool, helpers["reader"], directory, witness)


def generation_lookup(cache, key):
    """Read an exact generated artifact only when its immutable content digest agrees."""
    entry = cache.get(key)
    if entry is None or sha(canonical(entry["artifact"])) != entry["sha256"]:
        return None
    return entry["artifact"]


def compare(work, archived, helpers, tools, tool_ids, modules_sha, pipeline):
    """Run every clean route, probe both caches, and refuse changed proof bytes."""
    generator_fields = {"modules": modules_sha, "lean": tool_ids["native"], "schema": "scalar-path-generator/1"}
    generated_cache, proof_cache, outcomes = {}, {}, {}
    lean_run = helpers["emit"]["lean_run"]
    for label, binding, checker, renderer, policy, witness, gen_hit, proof_hit in scenario(archived):
        generation_key = sha(canonical(generator_fields | {"subject": binding}))
        clean_paths = regenerate(tools["native"], lean_run, work, binding)
        cached_paths = generation_lookup(generated_cache, generation_key)
        assert (cached_paths is not None) == gen_hit
        incremental_paths = cached_paths if cached_paths is not None else regenerate(tools["native"], lean_run, work, binding)
        assert incremental_paths == clean_paths
        generated_cache[generation_key] = {"artifact": incremental_paths, "sha256": sha(canonical(incremental_paths))}
        changes = {"bounds": binding["provided_domain"], "renderer": renderer, "policy": policy, "pipeline": pipeline}
        request = construct(helpers, generation_key, incremental_paths, binding, tool_ids[checker], changes)
        clean_request = construct(helpers, generation_key, clean_paths, binding, tool_ids[checker], changes)
        assert request == clean_request
        identity = sha(canonical(request))
        immutable = proof_cache.get(identity)
        cached_proof = None if immutable is None else helpers["proof"]["lookup"](immutable, request)
        assert (cached_proof is not None) == proof_hit
        clean_proof = kernel_check(helpers, clean_request, tools[checker], work, witness, clean_paths)
        proof = cached_proof if proof_hit else kernel_check(helpers, request, tools[checker], work, witness, incremental_paths)
        assert proof == clean_proof
        proof_cache[identity] = {"request_sha256": identity, "evidence": proof}
        outcomes[label] = {"binding": binding, "generation_key": generation_key, "generation_hit": gen_hit,
                           "emitted": clean_paths, "request_sha256": identity, "request": request,
                           "proof_hit": proof_hit, "proof": proof, "witness": witness}
    reference, widened = (outcomes[name] for name in ("first", "real-wider-contract"))
    assert reference["emitted"] == widened["emitted"]
    assert reference["request"]["scope"]["formula"] == widened["request"]["scope"]["formula"]
    assert reference["proof"]["status"] == "checked-refutation" and widened["proof"]["status"] == "checked-witness"
    cached = proof_cache[reference["request_sha256"]]
    changed = cached | {"evidence": cached["evidence"] | {"proof": cached["evidence"]["proof"] + "\n"}}
    assert helpers["proof"]["lookup"](changed, reference["request"]) is None
    key = reference["generation_key"]
    generated_cache[key]["artifact"] = reference["emitted"] | {"paths": []}
    assert generation_lookup(generated_cache, key) is None
    assert outcomes["alternate-renderer"]["request"]["scope"]["wire"] != reference["request"]["scope"]["wire"]
    return outcomes


def main():
    """Compile the actual generator and compare environment-bound reuse against clean checks."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("native", "alternate"):
        parser.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    tools = vars(parser.parse_args())
    tool_ids = {name: sha(tool.read_bytes()) for name, tool in tools.items()}
    versions = {name: subprocess.check_output([tool, "--version"], text=True).strip() for name, tool in tools.items()}
    assert "version 4.36.0," in versions["native"] and "version 4.34.0," in versions["alternate"]
    dependencies = [TYPED_IR / name for name in ("formal_core.py", "qf_lia_ir.py")]
    inputs = {path: exact(path) for path in (*MODULES.values(), *HELPERS.values(), PAIRED, *dependencies)}
    pipeline = sha(canonical([sha(inputs[path]) for path in (*HELPERS.values(), *dependencies)]))
    helpers = {name: runpy.run_path(str(path)) for name, path in HELPERS.items()}
    modules_sha = {name: sha(inputs[path]) for name, path in MODULES.items()}
    with TemporaryDirectory(prefix="llmlang-vcg-cache-") as scratch:
        work = Path(scratch)
        for name, path in MODULES.items():
            (work / f"{name}.lean").write_bytes(inputs[path])
            helpers["emit"]["lean_run"](tools["native"], work, f"{name}.lean", ("-o", f"{name}.olean"))
        results = compare(work, json.loads(inputs[PAIRED])["subjects"], helpers, tools, tool_ids, modules_sha, pipeline)
    print(json.dumps({"pin": PIN, "python": platform.python_version(), "tool_sha256": tool_ids,
                      "tool_versions": versions,
                      "source_sha256": {str(path.relative_to(ROOT)): sha(blob) for path, blob in inputs.items()},
                      "results": results, "generation_hits": sum(row["generation_hit"] for row in results.values()),
                      "proof_hits": sum(row["proof_hit"] for row in results.values()),
                      "controls": {"changed_proof_bytes": "refused", "changed_generation_bytes": "refused",
                                   "formula_only_after_widening": "false-refutation"}},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
