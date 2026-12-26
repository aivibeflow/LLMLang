"""Measure disjoint command phases on two exact stored scalar verification requests."""
import argparse
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import platform
import re
import runpy
from shutil import which
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
RT = Path("research/formal-verification/RT-33")
BASELINE = "e279317eaba866ceb51f742d388fceec832a7ef7"
REGEN = RT / "VCG-REGENERATION-CACHE-01"
PAIRED = RT / "NATIVE-VCG-PAIRED-01/evidence.json"
TIMER = RT / "PROOF-CACHE-BENCHMARK-01/measure.c"
PHASES = ("generation", "encoding", "solving", "proof_assembly", "checker")


def need(condition, message):
    if not condition:
        raise ValueError(message)


def canonical(data):
    return json.dumps(data, sort_keys=True, separators=(",", ":")).encode()


def sha(data):
    return sha256(data).hexdigest()


def digest(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def read_json(path):
    return json.loads(path.read_bytes())


def encode(root, job, source):
    cfg = read_json(job)
    regen = runpy.run_path(str(root / REGEN / "check.py"))
    helpers = {key: runpy.run_path(str(path)) for key, path in regen["HELPERS"].items()
               if key in ("paths", "direct", "reader")}
    source_data = source.read_bytes()
    raw = json.loads(source_data)
    need(raw["case"] == "requested" and set(raw) == {"case", "paths"}, "bad Lean emitter observation")
    emitted = {"compiler_input_sha256": cfg["generator_input"], "emitted_sha256": sha(source_data),
               "paths": raw["paths"]}
    changes = {"bounds": cfg["binding"]["provided_domain"], "renderer": "canonical/1",
               "policy": "scalar-lean/1", "pipeline": cfg["authority"]}
    request = regen["construct"](helpers, cfg["authority"], emitted, cfg["binding"], cfg["tool_sha256"]["lean"],
                                 changes)
    need(sha(request["scope"]["wire"].encode()) == cfg["wire_sha256"], "generated wire differs from archived input")
    print(json.dumps({"request": request, "emitted": emitted}, sort_keys=True))


def assemble(root, job, encoded):
    cfg = read_json(job)
    reader = runpy.run_path(str(root / RT / "NATIVE-VCG-INDEPENDENT-01/check.py"))
    scope = read_json(encoded)["request"]["scope"]
    domain, predicate = reader["validate_binding"](scope["wire"], scope["formula"], scope["lower"], scope["upper"])
    term = reader["lean_term"](domain) + " ∧ " + reader["lean_term"](predicate)
    proof = "import Std\ndef query (n : Int) : Prop := " + term + "\n"
    witness = cfg["expected"]["witness"]
    if witness is None:
        proof += ("theorem fresh_claim (n : Int) : ¬ query n := by\n"
                  "  unfold query\n  intro h\n  simp_all <;> omega\n")
    else:
        proof += f"theorem fresh_claim : query ({witness} : Int) := by\n  unfold query\n  decide\n"
    proof += "#print axioms fresh_claim\n"
    need(sha(proof.encode()) == cfg["proof_sha256"], "assembled proof differs from previous checked artifact")
    print(proof, end="")


def lookup(job, cache):
    cfg = read_json(job)
    record = read_json(cache)
    expected = cfg["expected"]
    need(record["authority"] == cfg["authority"], "refused stale authority")
    need(sha(record["wire"].encode()) == cfg["wire_sha256"], "refused changed wire")
    need(sha(record["artifact"].encode()) == cfg["proof_sha256"], "refused changed proof")
    need(record["solver"] == expected["solver"] and record["evidence"] == expected["proof"]
         and record["witness"] == expected["witness"], "refused evidence-class or witness mutation")
    print(json.dumps({"authority": record["authority"], "solver": record["solver"], "evidence": record["evidence"],
                      "witness": record["witness"], "wire_sha256": sha(record["wire"].encode()),
                      "proof_sha256": sha(record["artifact"].encode())}, sort_keys=True))


def measured(timer, metric, argv, cwd, env=None, limit=35):
    """Measure one complete command through the existing isolated wait4 parent."""
    result = subprocess.run([timer, metric, *argv], cwd=cwd, env=env, capture_output=True, text=True, timeout=limit)
    need(result.returncode == 0 and not result.stderr,
         f"{Path(argv[0]).name} did not succeed: {result.returncode}, {result.stdout!r}, {result.stderr!r}")
    duration, rss = map(int, metric.read_text().split())
    need(duration > 0 and rss > 0, f"invalid Linux time/RSS measurement: {duration}, {rss}")
    return result.stdout, {"wall_ns": duration, "peak_rss_kib": rss}


def pipeline(root, job, work, mode):
    cfg = read_json(job)
    timer = cfg["tools"]["timer"]
    child = [sys.executable, "-B", str(Path(__file__).resolve())]
    phases = {}
    cache = work / "receipt.json"
    if mode == "warm":
        text, phases["lookup"] = measured(timer, work / "lookup.metrics", [*child, "--lookup", job, cache], work)
        print(json.dumps({"phases": phases, "cache_hit": True, "receipt": json.loads(text)}, sort_keys=True))
        return

    need(not cache.exists(), "cold start had an existing local artifact")
    emitter = work / "Requested.lean"
    input_source = ("import Emit\nopen NativeVCGSymbolicEmit\n"
                    f'#eval emitStored "requested" {json.dumps(cfg["binding"]["signature"])} '
                    f'{json.dumps(cfg["binding"]["exact_source"])}\n')
    need(sha(input_source.encode()) == cfg["generator_input"], "Lean generator input identity changed")
    emitter.write_text(input_source)
    text, phases["generation"] = measured(
        timer, work / "generation.metrics", [cfg["tools"]["lean"], "-DwarningAsError=true", emitter.name], work,
        env={**os.environ, "LEAN_PATH": cfg["compiled_modules"]})
    artifact = work / "generated.json"
    artifact.write_text(text)
    encoded_text, phases["encoding"] = measured(
        timer, work / "encoding.metrics", [*child, "--encode", root, job, artifact], work)
    encoded = work / "encoded.json"
    encoded.write_text(encoded_text)
    request = json.loads(encoded_text)["request"]
    wire = request["scope"]["wire"]
    query = work / "request.smt2"
    query.write_text(wire)
    solver_text, phases["solving"] = measured(
        timer, work / "solving.metrics", [cfg["tools"]["cvc5"], *cfg["solver_options"], query.name], work)
    expected = cfg["expected"]
    solver = solver_text.splitlines()[0]
    need(solver == expected["solver"], f"unexpected solver result: {solver_text}")
    if solver == "sat":
        witness = re.search(r"\(define-fun n\s+\(\)\s+Int\s+(\d+)\)", solver_text, flags=re.M)
        need(witness is not None and int(witness[1]) == expected["witness"], f"wrong SAT model: {solver_text}")
        n = int(witness[1])
        lower, upper = cfg["binding"]["provided_domain"]
        need(lower <= n <= upper and n + 2 > (1 << 63) - 1, "independent I64 arithmetic refuses the model")
    else:
        need(solver_text.strip() == "unsat", "unexpected extra output in solved contradiction")
        lower, upper = cfg["binding"]["provided_domain"]
        need(lower + 1 >= -(1 << 63) and upper + 1 <= (1 << 63) - 1,
             "independent bounds do not refute the overflow predicate")
    proof, phases["proof_assembly"] = measured(
        timer, work / "assembly.metrics", [*child, "--assemble", root, job, encoded], work)
    theorem = work / "Check.lean"
    theorem.write_text(proof)
    audit, phases["checker"] = measured(
        timer, work / "checker.metrics", [cfg["tools"]["lean"], "-DwarningAsError=true", theorem.name], work)
    need(audit.strip() == cfg["expected_axioms"] and "sorryAx" not in audit, f"unexpected Lean audit: {audit}")
    record = {"authority": cfg["authority"], "wire": wire, "artifact": proof,
              "solver": solver, "evidence": expected["proof"], "witness": expected["witness"]}
    temporary = cache.with_suffix(".tmp")
    temporary.write_bytes(canonical(record))
    temporary.replace(cache)
    print(json.dumps({"phases": phases, "cache_hit": False,
                      "receipt": {key: record[key] for key in ("authority", "solver", "evidence", "witness")} |
                      {"wire_sha256": sha(wire.encode()), "proof_sha256": sha(proof.encode())},
                      "artifact_sizes": {"emitted": artifact.stat().st_size, "wire": len(wire.encode()),
                                         "proof": len(proof.encode()), "receipt": cache.stat().st_size},
                      "diagnostics": {"solver_stdout": solver_text.strip(), "lean_axioms": audit.strip()}},
                     sort_keys=True))


def compare_pair(root, timer, cfg, out, block):
    out.mkdir()
    job = out / "job.json"
    job.write_bytes(canonical(cfg))
    pair = []
    for mode in ("cold", "warm"):
        raw, total = measured(timer, out / f"{mode}.metrics",
                              [sys.executable, "-B", str(Path(__file__).resolve()),
                               "--pipeline", root, job, out, mode], out, limit=55)
        collected = json.loads(raw)
        phases = collected["phases"]
        expected = set(PHASES if mode == "cold" else ("lookup",))
        need(set(phases) == expected and collected["cache_hit"] == (mode == "warm"), "phase/receipt disposition changed")
        need(sum(value["wall_ns"] for value in phases.values()) <= total["wall_ns"], "stage durations overlap total")
        pair.append({"mode": mode, "block": block, "subject": cfg["name"], "total": total, **collected})
    need(pair[0]["receipt"] == pair[1]["receipt"], "matched warm receipt changed")
    return pair


def model_name():
    fields = Path("/proc/cpuinfo").read_text().splitlines()
    return next(line.split(":", 1)[1].strip() for line in fields if line.startswith("model name"))


def run(args):
    root = args.checkout
    plan = read_json(HERE / "preregister.json")
    regen = runpy.run_path(str(root / REGEN / "check.py"))
    dependencies = [regen["TYPED_IR"] / name for name in ("formal_core.py", "qf_lia_ir.py", "__init__.py")]
    sources = [root / name for name in (PAIRED, TIMER, REGEN / "check.py", REGEN / "evidence.json",
                                       RT / "NATIVE-VCG-REUSE-01/check.py")]
    sources += list(regen["MODULES"].values()) + list(regen["HELPERS"].values()) + dependencies
    relative = [str(path.relative_to(root)) for path in sources]
    need(not subprocess.check_output(["git", "-C", root, "diff", "--name-only", BASELINE, "--", *relative]),
         "pinned benchmark input source drift")
    source_sha = {str(path.relative_to(root)): digest(path) for path in sources}
    archived = read_json(root / REGEN / "evidence.json")["results"]
    paired = read_json(root / PAIRED)["subjects"]
    tools = {"lean": str(args.lean), "cvc5": str(args.cvc5), "python": sys.executable, "cc": which("cc")}
    pins = {name: digest(Path(path)) for name, path in tools.items()}
    runner_sha = digest(Path(__file__))
    protocol_sha = digest(HERE / "preregister.json")
    eligible = sorted(os.sched_getaffinity(0))
    cpu = eligible[0]
    os.sched_setaffinity(0, {cpu})
    versions = {name: subprocess.check_output([path, "--version"], text=True).splitlines()[0]
                for name, path in tools.items()}
    with TemporaryDirectory(prefix="llmlang-vcg-phase-") as scratch:
        work = Path(scratch)
        compiled = work / "compiled"
        compiled.mkdir()
        timer = work / "measure"
        subprocess.run([tools["cc"], "-O2", "-std=c11", str(root / TIMER), "-o", timer], timeout=30, check=True)
        tools["timer"] = str(timer)
        pins["timer"] = digest(timer)
        setup = {}
        for name, source in regen["MODULES"].items():
            (compiled / f"{name}.lean").write_bytes(source.read_bytes())
            _, setup[name] = measured(timer, work / f"{name}.metrics",
                                      [args.lean, "-DwarningAsError=true", "-o", f"{name}.olean", f"{name}.lean"],
                                      compiled, env={**os.environ, "LEAN_PATH": str(compiled)})
        configs = {}
        for label, expected in plan["cases"].items():
            old = archived[expected["stored"]]
            subject = regen["subject"](paired[label]["legacy"])
            need(subject == old["binding"], "benchmark subject differs from archive binding")
            authority = sha(canonical({"subject": subject, "inputs": source_sha, "tools": pins,
                                       "program": {"runner": runner_sha, "protocol": protocol_sha,
                                                   "solver": plan["solver_options"]},
                                       "criterion": "c4-overflow-and-exact-local-receipt"}))
            configs[label] = {"name": label, "authority": authority, "binding": subject, "tools": tools,
                              "tool_sha256": pins, "expected": expected, "compiled_modules": str(compiled),
                              "solver_options": plan["solver_options"],
                              "generator_input": old["emitted"]["compiler_input_sha256"],
                              "wire_sha256": sha(old["request"]["scope"]["wire"].encode()),
                              "proof_sha256": old["proof"]["proof_sha256"], "expected_axioms": old["proof"]["axioms"]}
        for name, config in configs.items():
            compare_pair(root, timer, config, work / f"warmup-{name}", -1)
        rows = []
        for block in range(plan["blocks"]):
            names = list(configs)
            if block % 2:
                names.reverse()
            for name in names:
                rows.extend(compare_pair(root, timer, configs[name], work / f"{block}-{name}", block))
        last = work / f"{plan['blocks'] - 1}-increment_reference"
        unchanged = read_json(last / "receipt.json")
        controls = {}
        variants = {"changed_scope": unchanged | {"authority": "different source authority"},
                    "corrupt_proof": unchanged | {"artifact": unchanged["artifact"] + "\n"}}
        for name, record in variants.items():
            path = work / f"{name}.json"
            path.write_bytes(canonical(record))
            command = [sys.executable, "-B", str(Path(__file__)), "--lookup", last / "job.json", path]
            refusal = subprocess.run(command, text=True, capture_output=True, timeout=15, check=False)
            need(refusal.returncode != 0 and "refused" in refusal.stderr, f"{name}: unchecked reuse admitted")
            controls[name] = refusal.stderr.splitlines()[-1]
    print(json.dumps({"baseline": BASELINE, "host": platform.uname()._asdict(), "cpu": cpu,
                      "allowed_cpus_before": eligible, "cpu_model": model_name(),
                      "pins": pins, "tool_versions": versions, "source_sha256": source_sha,
                      "runner_sha256": runner_sha, "protocol_sha256": protocol_sha,
                      "python_hash_seed": os.environ.get("PYTHONHASHSEED"),
                      "one_time_module_setup": setup, "controls": controls, "samples": rows},
                     sort_keys=True, indent=2))


def main():
    if len(sys.argv) > 1:
        command, *args = sys.argv[1:]
        internal = {"--encode": encode, "--assemble": assemble, "--lookup": lookup}
        if command in internal:
            internal[command](*map(Path, args))
            return
        if command == "--pipeline":
            checkout, job, work, mode = args
            pipeline(Path(checkout), Path(job), Path(work), mode)
            return
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "lean", "cvc5"):
        parser.add_argument(name, type=lambda value: Path(value).resolve(strict=True))
    run(parser.parse_args())


if __name__ == "__main__":
    main()
