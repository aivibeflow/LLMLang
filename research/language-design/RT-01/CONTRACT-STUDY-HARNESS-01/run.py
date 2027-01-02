"""Replay public A–F accounting controls without claiming any live trial."""

from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import platform
import runpy

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
TASKS = ROOT / "agent-test-tasks"
TRACE = TASKS / "trace.py"
FORMAT = TASKS / "examples/synthetic.jsonl"
T04 = HERE.parent / "T04-NATIVE-QUALIFICATION-01/evidence.json"
CONTRACT = TASKS / "CONTRACT-STUDY.md"
RATE = {"label": "synthetic-calibration", "author": 400, "fix": 300, "second_role": 200, "judge": 50}


def fingerprint(value):
    """Pin a canonical fixture JSON value."""
    return sha256(json.dumps(value, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def file_pin(path):
    """Pin exact public fixture bytes."""
    return sha256(path.read_bytes()).hexdigest()


def known_cases():
    """Bind actual public mutation observations without reinterpreting proof status."""
    public = json.loads(T04.read_bytes())["rows"]
    projected = {name: {"accepted": row["verification"]["ok"], "identities": row["identities"]}
                 for name, row in public.items()}
    assert projected["reference/exact"]["accepted"]
    for mutant in ("nearest_half_up", "early_cap"):
        assert not projected[f"{mutant}/exact"]["accepted"] and projected[f"{mutant}/weak"]["accepted"]
    return projected


def roster():
    """Specify invented snapshots, feedback treatment and known-outcome controls."""
    return [
        ("A", 1, "defective", "caught", False, None, None, "rejected", False),
        ("B", 1, "clean", None, False, None, None, "accepted", False),
        ("C", 1, "defective", "caught", True, "fixed", "no", "accepted", False),
        ("C", 2, "defective", "unknown", False, None, None, "rejected", True),
        ("D", 1, "defective", "escaped", False, None, None, "rejected", False),
        ("E", 1, "clean", None, False, None, None, "accepted", False),
        ("F-no-feedback", 1, "defective", "caught", False, None, None, "rejected", False),
        ("F-feedback", 1, "defective", "caught", True, "fixed", "yes", "rejected", False),
    ]


def build(row, header, native):
    """Create schema-1 trace and assessment for one deliberately synthetic control."""
    arm, replicate, initial, verdict, feedback, repair, regression, final, missing_price = row
    run_id = f"contract-harness-{arm}-{replicate}"
    start = deepcopy(header)
    start.update(run_id=run_id, study_id="synthetic-contract-a-f", arm=arm, task_id="T04", replicate=replicate)
    start["manifest"]["seed"] = replicate
    start["manifest"]["sha256"]["prompt"] = fingerprint({"arm": arm, "publication": "public synthetic control"})
    lines = [start]

    def event(kind, latency, **fields):
        lines.append({"event": kind, "run_id": run_id, "seq": len(lines),
                      "elapsed_ms": lines[-1]["elapsed_ms"] + latency, "latency_ms": latency, **fields})

    def model(phase, iteration, price):
        event("model", 60, phase=phase, iteration=iteration, cost_usd_micros=price,
              tokens={"input": 110, "output": 40, "cached_input": 20, "reasoning": 7})

    def tool(phase, name, outcome, diagnostic, cost=0):
        event("tool", 25, phase=phase, tool=name, outcome=outcome, diagnostic=diagnostic, cost_usd_micros=cost)

    model("author", 1, None if missing_price else RATE["author"])
    if arm == "E":
        model("author", 2, RATE["second_role"])
    evidence_case = "reference/exact" if initial == "clean" else (
        "early_cap/weak" if arm == "D" else "early_cap/exact")
    first = fingerprint({"scope": "synthetic", "trial": run_id, "native_case": evidence_case})
    if verdict == "unknown":
        tool("verify", "independent_reference_verifier", "timeout", "verification.unknown")
    else:
        tool("verify", "independent_reference_verifier", "ok" if native[evidence_case]["accepted"] else "rejected",
             None if native[evidence_case]["accepted"] else "contract.exact_amount")
    if feedback:
        model("fix", 2, RATE["fix"])
        tool("fix", "verify_workspace", "ok", None)
    candidate = fingerprint({"first": first, "fixed": repair, "synthetic_final": final})
    report = fingerprint({"candidate": candidate, "regression": regression, "cut": arm})
    capability = "unknown" if verdict == "unknown" else "pass"
    checks = {"behavior": "pass" if final == "accepted" else "fail", "scope": "pass",
              "regression": "fail" if regression == "yes" else "pass", "obligations": capability}
    tool("judge", "independent_oracle", "ok", None, RATE["judge"])
    lines.append({"event": "end", "run_id": run_id, "seq": len(lines), "elapsed_ms": lines[-1]["elapsed_ms"],
                  "status": final, "candidate_sha256": candidate, "report_sha256": report, "checks": checks})
    mutant_outcomes = {name.split("/")[0]: "survived" if arm == "D" else "killed"
                       for name in native if name != "reference/exact" and name.endswith("/exact")}
    if verdict == "unknown":
        mutant_outcomes = {name: "unknown" for name in mutant_outcomes}
    return lines, {
        "run_id": run_id, "first_sha256": first, "candidate_sha256": candidate, "report_sha256": report,
        "initial": initial, "defects": {"exact_amount": verdict} if verdict else {},
        "rules": {"amount": "weak" if arm == "D" else "aligned"} if arm in ("D", "E") else {},
        "mutants": mutant_outcomes, "repairs": {"exact_amount": repair} if repair else {}, "regression": regression,
    }


def main():
    """Validate the public accounting schema and verify selected exact expected denominators."""
    native = known_cases()
    validator = runpy.run_path(str(TRACE))
    header = json.loads(FORMAT.read_text().splitlines()[0])
    header["manifest"]["sha256"].update(plan=file_pin(CONTRACT), oracle=file_pin(T04), pricing=fingerprint(RATE))
    generated = [build(row, header, native) for row in roster()]
    runs = [validator["validate"](lines) for lines, _ in generated]
    assessments = {record["run_id"]: record for _, record in generated}
    summary = {cell["arm"]: cell for cell in validator["summarize"](runs, assessments)}
    assert summary["A"]["contracts"]["detection_rate"] == 1
    assert summary["A"]["contracts"]["repair_success_rate"] is None
    assert summary["B"]["contracts"]["detection_rate"] is None
    assert summary["C"]["contracts"]["detection_rate"] == .5
    assert summary["C"]["contracts"]["cost_per_fix_usd_micros"] == RATE["fix"]
    assert summary["C"]["cost_per_accepted_usd_micros"] is None
    assert summary["D"]["contracts"]["escape_rate"] == 1
    assert summary["E"]["cost_per_accepted_usd_micros"] == RATE["author"] + RATE["second_role"] + RATE["judge"]
    assert summary["F-feedback"]["contracts"]["regression_rate"] == 1
    assert summary["F-feedback"]["cost_per_accepted_usd_micros"] is None

    corrupt = deepcopy(assessments)
    corrupt[next(iter(corrupt))]["report_sha256"] = fingerprint("wrong candidate")
    try:
        list(validator["summarize"](runs, corrupt))
    except ValueError as error:
        assert "pins differ" in str(error), error
        negative = str(error)
    else:
        raise AssertionError("accepted detached assessment")
    print(json.dumps({
        "kind": "synthetic_harness_only",
        "python": platform.python_version(),
        "sources": {path.relative_to(ROOT).as_posix(): file_pin(path) for path in (
            Path(__file__), TRACE, FORMAT, T04, CONTRACT,
        )},
        "invented_rates": RATE, "real_t04_inputs": native, "negative_control": negative,
        "traces": [events for events, _ in generated], "assessments": assessments, "summary": summary,
    }, indent=2))


if __name__ == "__main__":
    main()
