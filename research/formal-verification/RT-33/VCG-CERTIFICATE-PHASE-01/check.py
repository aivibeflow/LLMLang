"""Measure cvc5-issued evidence and exact Carcara admission for two stored scalar points."""
import argparse
import csv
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
BASELINE = "bd87b16ad9690f912fdb02d22f63f78a082d2fdb"
BASE = RT / "VCG-PHASE-BENCHMARK-01"
PRIOR_WIRE = RT / "VCG-REGENERATION-CACHE-01/evidence.json"
OLD_CACHE = RT / "PROOF-CACHE-BENCHMARK-01"
OBS = Path("research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB039-FINITE-JOINT-DISTRIBUTION-01")
CARCARA_SHA = "37fa4204911ea77c9a450fd4585cf9c434fc479b4b7cb572fae496102e6c9773"
COLD = ("obligation_generation", "encoding", "solve_and_export", "proof_unwrap", "certificate_check")


def require(condition, message):
    if not condition:
        raise ValueError(message)


def identity(value):
    return sha256(json.dumps(value, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def sha(data):
    return sha256(data).hexdigest()


def digest(path):
    with path.open("rb") as file:
        return file_digest(file, "sha256").hexdigest()


def read(path):
    return json.loads(path.read_bytes())


def write(path, data):
    path.write_text(json.dumps(data, sort_keys=True, separators=(",", ":")) + "\n")


def derive(job):
    cfg = read(job)
    n = cfg["input"]
    source = cfg["selected"]["function"]["canonicalBody"]
    if source == "{ return n; }":
        actual = n
        required = "result == n"
    elif source == "{ if n >= 2 { return 1; } if n == 1 { return 1; } return 0; }":
        actual = int(n >= 2 or n == 1)
        required = "(n == 0 and result == 0) or (n > 0 and result == 1)"
    else:
        raise ValueError("outside the two exact source body shapes")
    clauses = {row["kind"]: row["predicate"]["expression"] for row in cfg["selected"]["rules"]}
    require(clauses == {"requires": "0 <= n <= 3", "ensures": required} and 0 <= n <= 3,
            "point or exact archived claim differs")
    require(actual == cfg["expected"] == cfg["archived_observation"], "independent source-point observation differs")
    print(json.dumps({"scope": cfg["scope"], "input": n, "observed": actual, "required": cfg["expected"]}))


def exact_wire(value):
    return (f"(set-logic QF_LIA)\n(declare-const result Int)\n(assert (= result {value}))\n"
            f"(assert (not (= result {value})))\n(check-sat)\n(exit)\n")


def encode(job, typed_file):
    cfg = read(job)
    typed = read(typed_file)
    require(typed == {"scope": cfg["scope"], "input": cfg["input"], "observed": cfg["expected"],
                      "required": cfg["expected"]}, "typed point obligation differs")
    result = exact_wire(typed["observed"])
    require(sha(result.encode()) == cfg["query_sha256"], "wire cannot be bound to expected point")
    print(result, end="")


def unwrap(source_bytes):
    lines = source_bytes.splitlines(keepends=True)
    require(len(lines) > 3 and lines[0].strip() == b"unsat" and lines[1].strip() == b"(" and
            lines[-1].strip() == b")", "unexpected status or proof envelope")
    return b"".join(lines[2:-1])


def transport(raw_proof):
    sys.stdout.buffer.write(unwrap(raw_proof.read_bytes()))


def reuse(job, cached):
    cfg = read(job)
    receipt = read(cached)
    require(receipt["scope"] == cfg["scope"], "stale receipt scope")
    require(sha(receipt["wire"].encode()) == cfg["query_sha256"], "wrong receipt query")
    require(sha(receipt["proof"].encode()) == receipt["proof_sha256"], "changed proof bytes")
    require(receipt["solver"] == "unsat" and receipt["checker"] == "valid" and receipt["checker_exit"] == 0,
            "unchecked evidence cannot be reused")
    print(json.dumps({key: receipt[key] for key in ("scope", "proof_sha256", "solver", "checker", "checker_exit")} |
                     {"query_sha256": cfg["query_sha256"]}, sort_keys=True))


def measured(timer, path, cmd, location, timeout=30):
    result = subprocess.run([timer, path, *cmd], cwd=location, capture_output=True, timeout=timeout)
    require(result.returncode == 0 and not result.stderr,
            f"measured command failed: {cmd}, {result.returncode}, {result.stdout!r}, {result.stderr!r}")
    wall, rss = map(int, path.read_text().split())
    require(wall > 0 and rss > 0, "invalid measured child time/RSS")
    return result.stdout, {"wall_ns": wall, "peak_rss_kib": rss}


def phase(job, work, mode):
    cfg = read(job)
    timer = cfg["tools"]["timer"]
    child = [sys.executable, "-B", Path(__file__).resolve()]
    metrics = {}
    cached = work / "receipt.json"
    if mode == "warm":
        text, metrics["lookup"] = measured(timer, work / "lookup.metrics", [*child, "--reuse", job, cached], work)
        print(json.dumps({"mode": mode, "hit": True, "phases": metrics, "receipt": json.loads(text)}))
        return
    require(not cached.exists(), "cold command saw an existing receipt")
    typed = work / "typed.json"
    text, metrics["obligation_generation"] = measured(timer, work / "generation.metrics",
                                                       [*child, "--derive", job], work)
    typed.write_bytes(text)
    problem = work / "point.smt2"
    wire, metrics["encoding"] = measured(timer, work / "encoding.metrics", [*child, "--encode", job, typed], work)
    problem.write_bytes(wire)
    output, metrics["solve_and_export"] = measured(timer, work / "solver.metrics",
                                                    [cfg["tools"]["cvc5"], *cfg["solver_options"], problem.name], work)
    raw = work / "raw-producer.txt"
    raw.write_bytes(output)
    proof, metrics["proof_unwrap"] = measured(timer, work / "unwrap.metrics", [*child, "--unwrap", raw], work)
    artifact = work / "point.alethe"
    artifact.write_bytes(proof)
    checked, metrics["certificate_check"] = measured(timer, work / "checker.metrics",
                                                      [cfg["tools"]["carcara"], "check", artifact.name, problem.name],
                                                      work)
    require(checked.strip() == b"valid", "strict closure unavailable")
    stored = {"scope": cfg["scope"], "solver": "unsat", "checker": "valid", "checker_exit": 0,
              "wire": wire.decode(), "proof": proof.decode(), "proof_sha256": sha(proof)}
    write(cached, stored)
    print(json.dumps({"mode": mode, "hit": False, "phases": metrics,
                      "artifact_bytes": {"wire": len(wire), "proof": len(proof),
                                         "solver_output": len(output), "receipt": cached.stat().st_size},
                      "receipt": {key: stored[key] for key in ("scope", "solver", "checker", "checker_exit", "proof_sha256")}
                      | {"query_sha256": sha(wire)}}))


def controlled_pair(root, timer, directory, cfg, block):
    directory.mkdir()
    job = directory / "job.json"
    write(job, cfg)
    data = []
    for mode in ("cold", "warm"):
        text, total = measured(timer, directory / f"{mode}.metrics",
                               [sys.executable, "-B", Path(__file__).resolve(), "--phase", job, directory, mode],
                               directory)
        collected = json.loads(text)
        require(set(collected["phases"]) == set(COLD if mode == "cold" else ("lookup",)) and
                collected["hit"] == (mode == "warm") and
                sum(row["wall_ns"] for row in collected["phases"].values()) <= total["wall_ns"],
                "phase overlap or wrong local-cache disposition")
        data.append({"block": block, "case": cfg["case"], "total": total, **collected})
    require(data[0]["receipt"] == data[1]["receipt"], "warm changed checked evidence")
    return data


def checker_outcome(carcara, proof, query):
    result = subprocess.run([carcara, "check", proof.name, query.name], cwd=proof.parent,
                            text=True, capture_output=True, timeout=20)
    require(result.stdout.strip() in {"valid", "holey", "invalid"}, "unknown Carcara outcome")
    return {"stdout": result.stdout.strip(), "stderr": result.stderr, "exit": result.returncode}


def controls(root, work, tools, options, left, right):
    original = read(root / PRIOR_WIRE)["results"]["first"]["request"]["scope"]["wire"]
    previous = work / "prior-overflow.smt2"
    previous.write_text(original)
    out = subprocess.check_output([tools["cvc5"], *options, previous.name], cwd=work, timeout=20)
    baseline_proof = work / "prior-overflow.alethe"
    baseline_proof.write_bytes(unwrap(out))
    tested = checker_outcome(tools["carcara"], baseline_proof, previous)
    tested.update({"wire_sha256": digest(previous), "proof_sha256": digest(baseline_proof),
                   "proof_bytes": baseline_proof.stat().st_size,
                   "eligible_for_receipt": tested["stdout"] == "valid" and tested["exit"] == 0})
    same = read(left / "receipt.json")
    wrong_scope = work / "wrong-scope.json"
    damaged = work / "damaged.json"
    write(wrong_scope, same | {"scope": "other-subject"})
    write(damaged, same | {"proof": same["proof"] + "\n"})
    diagnostics = {}
    for label, record in (("stale_scope", wrong_scope), ("proof_integrity", damaged)):
        refusal = subprocess.run([sys.executable, "-B", Path(__file__).resolve(), "--reuse", left / "job.json", record],
                                 text=True, capture_output=True, timeout=15)
        require(refusal.returncode != 0, "corrupted receipt admitted")
        diagnostics[label] = refusal.stderr.splitlines()[-1]
    wrong_query = work / "different-point.smt2"
    wrong_proof = work / "wrong-point.alethe"
    wrong_query.write_bytes((right / "point.smt2").read_bytes())
    wrong_proof.write_bytes((left / "point.alethe").read_bytes())
    diagnostic = checker_outcome(tools["carcara"], wrong_proof, wrong_query)
    require(diagnostic["stdout"] == "invalid", f"swapped valid proof admitted to another subject: {diagnostic}")
    return {"prior_overflow": tested, "swapped_positive_proof": diagnostic, "cache_refusals": diagnostics}


def audit(root):
    summary = runpy.run_path(str(root / BASE / "analyze.py"))["summarize"]
    prior = read(root / BASE / "raw.json")
    require(summary(prior, read(root / BASE / "preregister.json")) == read(root / BASE / "summary.json"),
            "prior phase measurement summary differs from raw records")
    with (root / OLD_CACHE / "raw.csv").open() as source:
        rows = list(csv.DictReader(source))
    return {"prior_phase_pipeline_count": len(prior["samples"]),
            "prior_phase_cold_stages": list(prior["samples"][0]["phases"]),
            "prior_effective_cold_digest": digest(root / BASE / "raw.json"),
            "prior_cache_rows": len(rows),
            "prior_cache_measured_checks": sum(int(row["check_ns"]) > 0 for row in rows),
            "prior_cache_raw_sha256": digest(root / OLD_CACHE / "raw.csv")}


def main():
    option = sys.argv[1] if len(sys.argv) > 1 else ""
    internal = {"--derive": derive, "--encode": encode, "--unwrap": transport, "--reuse": reuse}
    if option in internal:
        internal[option](*map(Path, sys.argv[2:]))
        return
    if option == "--phase":
        phase(Path(sys.argv[2]), Path(sys.argv[3]), sys.argv[4])
        return
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "cvc5", "carcara"):
        parser.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    args = parser.parse_args()
    root = args.checkout
    pins = (PRIOR_WIRE, BASE / "preregister.json", BASE / "raw.json", BASE / "summary.json", BASE / "analyze.py",
            OLD_CACHE / "raw.csv", OLD_CACHE / "measure.c", OBS / "raw-37.json", OBS / "raw-91.json")
    require(not subprocess.check_output(["git", "-C", root, "diff", "--name-only", BASELINE, "--", *map(str, pins)]),
            "pinned archived source or benchmark data changed")
    require(digest(args.carcara) == CARCARA_SHA, "wrong cached Carcara binary")
    previous = audit(root)
    archived = [read(root / OBS / f"raw-{seed}.json")["ordinary"]["truthful_tables"] for seed in (37, 91)]
    require(archived[0]["source"] == archived[1]["source"] and
            archived[0]["native"]["values"] == archived[1]["native"]["values"], "archived scopes do not match")
    plan = read(HERE / "preregister.json")
    tools = {"cvc5": str(args.cvc5), "carcara": str(args.carcara),
             "python": sys.executable, "cc": which("cc")}
    binary = {label: digest(Path(path)) for label, path in tools.items()}
    cpu = min(os.sched_getaffinity(0))
    os.sched_setaffinity(0, {cpu})
    os.environ["LC_ALL"] = "C"
    with TemporaryDirectory(prefix="llmlang-cert-phase-") as name:
        work = Path(name)
        timer = work / "measure"
        subprocess.run([tools["cc"], "-std=c11", "-O2", root / OLD_CACHE / "measure.c", "-o", timer],
                       timeout=15, check=True)
        tools["timer"] = str(timer)
        binary["timer"] = digest(timer)
        cases = {}
        for label, spec in plan["cases"].items():
            selection = archived[0]["source"][spec["source"]]
            observed = archived[0]["native"]["values"][spec["source"]][spec["input"]]
            require(observed == spec["expected"], "archived observation differs from independent prediction")
            cfg = {"case": label, "input": spec["input"], "expected": spec["expected"],
                   "archived_observation": observed, "selected": selection, "query_sha256": sha(exact_wire(observed).encode()),
                   "solver_options": plan["solver_options"], "tools": tools}
            cfg["scope"] = identity({key: value for key, value in cfg.items() if key != "tools"} |
                                    {"tool_sha256": binary, "runner": digest(Path(__file__)),
                                     "policy": "strict-valid-source-point/1"})
            cases[label] = cfg
            controlled_pair(root, timer, work / f"warmup-{label}", cfg, -1)
        samples = []
        for block in range(plan["blocks"]):
            names = list(cases)
            if block % 2:
                names.reverse()
            for label in names:
                samples.extend(controlled_pair(root, timer, work / f"{block}-{label}", cases[label], block))
        negative = controls(root, work, tools, plan["solver_options"], work / "0-identity_point", work / "0-decision_point")
        bytes_used = sum(item.stat().st_size for item in work.rglob("*") if item.is_file())
        require(bytes_used < 2 * 1024**2, "scratch exceeded the declared two MiB budget")
    print(json.dumps({"baseline": BASELINE, "python": platform.python_version(), "host": platform.uname()._asdict(),
                      "cpu": cpu, "tool_sha256": binary, "input_sha256": {str(path): digest(root / path) for path in pins},
                      "benchmark_sha256": digest(Path(__file__)), "preregistration_sha256": digest(HERE / "preregister.json"),
                      "previous_evidence": previous, "controls": negative, "samples": samples,
                      "scratch_regular_file_bytes": bytes_used}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
