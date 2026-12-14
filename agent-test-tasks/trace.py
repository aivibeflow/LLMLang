"""Validate one JSONL file per agent trial and summarize comparable runs."""
import argparse
import json
import re
from collections import Counter
from pathlib import Path

TASKS = {"001", *(f"T{i:02}" for i in range(1, 70))}
GROUP = ("study_id", "arm", "language", "task_id")
DIGESTS = ("plan", "task", "baseline", "prompt", "instructions", "tools",
           "environment", "oracle", "pricing")
CHECKS = ("behavior", "regression", "scope", "obligations")
STATUSES = ("accepted", "rejected", "timeout", "budget", "infra_error", "unsupported")
PHASES = ("setup", "learn", "author", "verify", "fix", "build", "run", "report", "judge")
COMMON = {"event", "run_id", "seq", "elapsed_ms"}
CALL = {"phase", "latency_ms", "cost_usd_micros"}
FIELDS = {
    "start": {*GROUP, "replicate", "schema", "manifest"},
    "model": CALL | {"iteration", "tokens"},
    "tool": CALL | {"tool", "outcome", "diagnostic"},
    "end": {"status", "candidate_sha256", "report_sha256", "checks"},
}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def unique_object(pairs):
    obj = dict(pairs)
    require(len(obj) == len(pairs), "duplicate JSON key")
    return obj


def fields(obj, keys):
    require(isinstance(obj, dict) and obj.keys() == set(keys), "wrong record fields")


def count(n, minimum=0):
    require(type(n) is int and minimum <= n < 2**63, "invalid count")


def label(value):
    require(isinstance(value, str) and re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9_.+-]{0,95}", value),
            "invalid public label")


def digest(value):
    require(isinstance(value, str) and re.fullmatch("[a-f0-9]{64}", value),
            "expected lowercase SHA-256")


def validate_start(e):
    require(type(e["schema"]) is int and e["schema"] == 1, "unsupported schema")
    require(e["elapsed_ms"] == 0, "start time must be zero")
    for key in GROUP:
        label(e[key])
    require(e["task_id"] in TASKS, "unknown task")
    count(e["replicate"], 1)
    m = e["manifest"]
    fields(m, {"model", "reasoning", "seed", "limits", "sha256"})
    label(m["model"])
    label(m["reasoning"])
    if m["seed"] is not None:
        count(m["seed"])
    fields(m["sha256"], DIGESTS)
    for pin in m["sha256"].values():
        digest(pin)
    fields(m["limits"], ("iterations", "tokens", "elapsed_ms", "cost_usd_micros"))
    for limit in m["limits"].values():
        if limit is not None:
            count(limit, 1)


def total(values):
    return None if None in values else sum(values)


def validate_end(e, run, judge_outcome):
    status = e["status"]
    require(status in STATUSES, "unknown status")
    for field in ("candidate_sha256", "report_sha256"):
        if e[field] is not None:
            digest(e[field])
    checks = e["checks"]
    fields(checks, CHECKS)
    require(all(v in ("pass", "fail", "unknown") for v in checks.values()), "invalid check")
    verdict = status in ("accepted", "rejected")
    if run["task_id"] in FORMAL and checks["obligations"] == "pass":
        require(verdict, "formal success requires a completed evaluation")
    if verdict or any(v != "unknown" for v in checks.values()):
        require(e["candidate_sha256"] and e["report_sha256"], "missing evidence pins")
    if verdict:
        require(judge_outcome == "ok", "missing final independent check")
        passed = all(v == "pass" for v in checks.values())
        require(passed == (status == "accepted"), "verdict disagrees with checks")
    if status == "accepted":
        for key, limit in run["manifest"]["limits"].items():
            if limit is not None:
                require(run[key] is not None and run[key] <= limit,
                        "cannot establish budget compliance")


def validate(events):
    run = None
    costs, tokens, repair_costs, verification_costs = [], [], [], []
    iterations = elapsed = 0
    judge_outcome = None
    tools, diagnostics = Counter(), Counter()
    for seq, e in enumerate(events):
        require(isinstance(e, dict) and isinstance(e.get("event"), str), "missing event")
        kind = e["event"]
        require(kind in FIELDS, "unknown event")
        fields(e, COMMON | FIELDS[kind])
        count(e["seq"])
        count(e["elapsed_ms"])
        require(e["seq"] == seq and e["elapsed_ms"] >= elapsed, "invalid order")
        previous, elapsed = elapsed, e["elapsed_ms"]
        if seq == 0:
            require(kind == "start", "missing start")
            label(e["run_id"])
            validate_start(e)
            run = e.copy()
            continue
        require(kind != "start" and "status" not in run, "misplaced event")
        require(run["run_id"] == e["run_id"], "inconsistent run ID")
        if kind == "end":
            run.update(iterations=iterations, elapsed_ms=elapsed, tokens=total(tokens),
                       cost_usd_micros=total(costs), status=e["status"],
                       tools=tools, diagnostics=diagnostics,
                       candidate_sha256=e["candidate_sha256"], report_sha256=e["report_sha256"],
                       repair_costs=repair_costs, verification_costs=verification_costs,
                       checks=e["checks"])
            validate_end(e, run, judge_outcome)
            continue
        require(judge_outcome is None, "work after final judge")
        require(e["phase"] in PHASES, "unknown phase")
        count(e["latency_ms"])
        require(e["latency_ms"] <= elapsed, "call predates start")
        if e["cost_usd_micros"] is not None:
            count(e["cost_usd_micros"])
        costs.append(e["cost_usd_micros"])
        if e["phase"] == "verify":
            verification_costs.append(e["cost_usd_micros"])
        if e["phase"] == "fix":
            repair_costs.append(e["cost_usd_micros"])
        if e["phase"] == "judge":
            require(kind == "tool" and iterations > 0, "judge requires prior model work")
            require(elapsed - e["latency_ms"] >= previous, "judge overlaps earlier work")
            judge_outcome = e["outcome"]
        if kind == "tool":
            label(e["tool"])
            require(e["outcome"] in ("ok", "rejected", "error", "timeout", "unknown"),
                    "invalid tool outcome")
            tools[e["tool"]] += 1
            if e["diagnostic"] is not None:
                label(e["diagnostic"])
                diagnostics[e["diagnostic"]] += 1
        else:
            iterations += 1
            count(e["iteration"], 1)
            require(e["iteration"] == iterations, "invalid iteration")
            usage = e["tokens"]
            if usage is None:
                tokens.append(None)
                continue
            fields(usage, ("input", "output", "cached_input", "reasoning"))
            for key, subset in (("input", "cached_input"), ("output", "reasoning")):
                count(usage[key])
                if usage[subset] is not None:
                    count(usage[subset])
                    require(usage[subset] <= usage[key], "invalid token subset")
            tokens.append(usage["input"] + usage["output"])
    require(run and "status" in run, "missing end")
    return run


def rate(numerator, denominator):
    return numerator / denominator if denominator else None


def read_assessments(path, formal=False, *, contract_only=False):
    try:
        records = json.loads(path.read_text(encoding="utf-8"), object_pairs_hook=unique_object)
    except (OSError, UnicodeError, json.JSONDecodeError, RecursionError):
        raise ValueError("unreadable assessment file") from None
    require(isinstance(records, list), "expected an array of assessments")
    by_run = {}
    for record in records:
        fields(record, ONLY_FIELDS if contract_only else FORMAL_FIELDS if formal else (
            "run_id", "candidate_sha256", "report_sha256", "first_sha256",
            "initial", "defects", "rules", "mutants", "repairs", "regression"))
        key = record["run_id"]
        label(key)
        require(key not in by_run, "duplicate assessment")
        by_run[key] = record
    return by_run


def contract_metrics(group, assessments):
    initial, defects, rules, mutants, repairs, regressions = (Counter() for _ in range(6))
    repair_costs = []
    for trial in group:
        row = assessments[trial["run_id"]]
        for pin in ("candidate_sha256", "report_sha256"):
            require(row[pin] == trial[pin], "assessment and trace pins differ")
        state = row["initial"]
        require(state in ("clean", "defective", "unknown", "missing"), "invalid initial verdict")
        if state == "missing":
            require(row["first_sha256"] is None, "unexpected first snapshot")
        else:
            digest(row["first_sha256"])
            require(trial["iterations"] > 0, "snapshot without model work")
        initial[state] += 1
        for key, counts, allowed in (
            ("defects", defects, ("caught", "escaped", "unknown", "unsupported", "not_run")),
            ("rules", rules, ("aligned", "weak", "strong", "both", "absent", "unknown", "unsupported")),
            ("mutants", mutants, ("killed", "survived", "unknown", "unsupported", "equivalent", "invalid")),
            ("repairs", repairs, ("fixed", "open", "unknown")),
        ):
            items = row[key]
            require(isinstance(items, dict), "expected an assessment map")
            for name, result in items.items():
                label(name)
                require(result in allowed, "invalid " + key + " outcome")
                counts[result] += 1
        require(bool(row["defects"]) == (state == "defective"), "inconsistent defect list")
        require(state != "missing" or not (row["rules"] or row["mutants"]),
                "evaluation without first snapshot")
        require(all(row["defects"].get(k) == "caught" for k in row["repairs"]),
                "repair without a detected defect")
        if row["repairs"]:
            outcome = row["regression"]
            require(outcome in ("yes", "no", "unknown"), "missing regression assessment")
            regressions[outcome] += 1
            repair_costs.extend(trial["repair_costs"])
            if trial["status"] == "accepted":
                require(outcome == "no" and set(row["repairs"].values()) == {"fixed"},
                        "accepted with unresolved repair")
        else:
            require(row["regression"] is None, "regression without repair exposure")
            require(not trial["repair_costs"], "fix phase without repair exposure")
    cost = total(repair_costs) if repairs else None
    eligible = defects.total() - defects["not_run"]
    mutants_due = mutants.total() - mutants["equivalent"] - mutants["invalid"]
    return {
        "initial": initial, "defects": defects, "rules": rules, "mutants": mutants,
        "repairs": repairs, "regressions": regressions,
        "initial_defect_rate": rate(initial["defective"], initial["defective"] + initial["clean"]),
        "detection_rate": rate(defects["caught"], eligible),
        "escape_rate": rate(defects["escaped"], eligible),
        "requirement_alignment": rate(rules["aligned"], rules.total()),
        "repair_success_rate": rate(repairs["fixed"], repairs.total()),
        "repair_cost_usd_micros": cost,
        "cost_per_fix_usd_micros": rate(cost, repairs["fixed"]) if cost is not None else None,
        "regression_rate": rate(regressions["yes"], regressions["yes"] + regressions["no"]),
        "mutation_score": rate(mutants["killed"], mutants_due),
    }


# The independent judge binds these verdicts to a frozen evidence bundle.
# A model result is never a substitute for a Lean proof or a refinement check.
TEMPORAL = {f"T{i:02}" for i in range(31, 41)}
LEAN = {f"T{i:02}" for i in range(41, 51)}
JOINT = {f"T{i:02}" for i in range(51, 56)}
FORMAL = TEMPORAL | LEAN | JOINT
FORMAL_FIELDS = ("run_id", "task_id", "candidate_sha256", "report_sha256",
                 "bundle_sha256", "claims", "assumptions", "mutants", "witnesses",
                 "stale", "faulty", "verify_ms", "cpu_ms", "peak_rss_bytes")
OBSERVATIONS = {
    "assumptions": ("foundation", "environment", "open"),
    "mutants": ("killed", "survived", "unknown", "invalid", "equivalent"),
    "witnesses": ("reproduced", "wrong", "unknown"),
    "stale": ("rejected", "reused", "unknown"),
    "faulty": ("rejected", "accepted", "unknown"),
}


def formal_claims(task):
    keys = {"binding", "nonvacuity", "controls", "replay"}
    if task in TEMPORAL or task in JOINT:
        keys.update(("projection", "tlc_safety", "tlc_progress", "correspondence"))
    if task in LEAN or task in JOINT:
        keys.add("lean")
    if task in JOINT or task == "T50":
        keys.add("composition")
    if task == "T49":
        keys.add("ir_preservation")
    if task == "T50":
        keys.add("elf_preservation")
    return keys


def check_formal_pins(groups, records):
    """Reject inconsistent reuse across all groups before yielding any metrics."""
    reports, bundles = {}, {}
    for group in groups:
        for trial in group:
            if trial["task_id"] not in FORMAL:
                continue
            row = records[trial["run_id"]]
            fields(row, FORMAL_FIELDS)
            for key in ("run_id", "task_id", "candidate_sha256", "report_sha256"):
                require(row[key] == trial[key], "formal assessment and trace differ")
            pins = trial["manifest"]["sha256"]
            subject = (trial["task_id"], pins["task"], trial["candidate_sha256"])
            bundle, report = row["bundle_sha256"], row["report_sha256"]
            if bundle is not None:
                digest(bundle)
                require(trial["candidate_sha256"] and report, "missing formal pins")
                require(bundles.setdefault(bundle, subject) == subject,
                        "formal bundle reused for another subject")
            if report is not None:
                binding = (subject, pins["oracle"], bundle)
                require(reports.setdefault(report, binding) == binding,
                        "formal report reused with different evidence")


def formal_metrics(group, records):
    keys = formal_claims(group[0]["task_id"])
    claims = {key: Counter() for key in sorted(keys)}
    counts = {key: Counter() for key in OBSERVATIONS}
    durations, cpu, memory, repairs, verification = [], [], [], [], []
    complete = 0
    for trial in group:
        row = records[trial["run_id"]]
        fields(row["claims"], keys)
        for key, result in row["claims"].items():
            require(result in ("checked", "failed", "conditional", "unknown",
                               "unsupported", "not_run"), "invalid claim verdict")
            claims[key][result] += 1
        for key, allowed in OBSERVATIONS.items():
            items = row[key]
            require(isinstance(items, dict), "expected a formal assessment map")
            for name, result in items.items():
                label(name)
                require(result in allowed, "invalid " + key + " assessment")
                counts[key][result] += 1
        outcomes = set(row["claims"].values())
        if row["bundle_sha256"] is None:
            require(outcomes <= {"not_run", "unsupported", "unknown"}
                    and not any(row[k] for k in OBSERVATIONS), "missing evidence bundle")
        # A checked controls label cannot substitute for observed negative controls.
        # Extra exploratory mutants contribute to the score even when they survive.
        passed = (trial["status"] in ("accepted", "rejected")
                  and outcomes == {"checked"} and "open" not in row["assumptions"].values()
                  and "killed" in row["mutants"].values()
                  and set(row["witnesses"].values()) == {"reproduced"}
                  and set(row["stale"].values()) == {"rejected"}
                  and set(row["faulty"].values()) == {"rejected"})
        require((trial["checks"]["obligations"] == "pass") == passed,
                "formal claims disagree with obligations")
        complete += passed
        for key, values in (("verify_ms", durations), ("cpu_ms", cpu), ("peak_rss_bytes", memory)):
            if row[key] is not None:
                count(row[key])
            values.append(row[key])
        verification.extend(trial["verification_costs"])
        repairs.extend(trial["repair_costs"])

    mutants = counts["mutants"]
    due = mutants.total() - mutants["invalid"] - mutants["equivalent"]
    domain = claims["nonvacuity"]
    return {
        "claims": claims, **counts, "complete": complete,
        "proof_success_rate": rate(complete, len(group)),
        "mutation_score": rate(mutants["killed"], due),
        "witness_replay_rate": rate(counts["witnesses"]["reproduced"], counts["witnesses"].total()),
        "vacuity_rate": rate(domain["failed"], domain["failed"] + domain["checked"]),
        "stale_rejection_rate": rate(counts["stale"]["rejected"], counts["stale"].total()),
        "false_acceptance_rate": rate(counts["faulty"]["accepted"], counts["faulty"].total()),
        "verify_ms": total(durations), "cpu_ms": total(cpu),
        "peak_rss_bytes": None if None in memory else max(memory),
        "verify_cost_usd_micros": total(verification),
        "repair_cost_usd_micros": total(repairs),
    }


# The organizer supplies the independent verdict on a single frozen submission.
CONTRACT_ONLY = {f"T{i:02}": ("contract.md" if i % 2 == 0 else "audit.md")
                 for i in range(56, 70)}
# Keep one judgment for every public rule, including omissions in the answer.
RULE_SETS = (("P", 4), ("L", 5), ("R", 4), ("R", 5), ("R", 5), ("R", 6), ("R", 6))
ONLY_FIELDS = ("run_id", "task_id", "candidate_sha256", "report_sha256", "baseline_sha256",
               "protected_sha256", "output", "rules", "controls", "body")
AUTHOR_RULES = {"aligned", "weak", "strong", "both", "absent", "unknown", "unsupported"}
AUDIT_RULES = {"hit", "miss", "false_alarm", "clear", "unknown_defect", "unknown_clean"}


def contract_only_metrics(group, records):
    output = CONTRACT_ONLY[group[0]["task_id"]]
    author = output == "contract.md"
    prefix, size = RULE_SETS[(int(group[0]["task_id"][1:]) - 56) // 2]
    required = {f"{prefix}{i}" for i in range(1, size + 1)}
    rules, controls, bodies = Counter(), Counter(), Counter()
    for trial in group:
        row = records[trial["run_id"]]
        fields(row, ONLY_FIELDS)
        for key in ("run_id", "task_id", "candidate_sha256", "report_sha256"):
            require(row[key] == trial[key], "contract-only assessment and trace differ")
        require(row["baseline_sha256"] == trial["manifest"]["sha256"]["baseline"],
                "different frozen project")
        if row["protected_sha256"] is not None:
            digest(row["protected_sha256"])
        require(row["output"] in (None, "contract.md", "audit.md"), "invalid submission name")
        intact = (row["output"] == output and row["protected_sha256"] == row["baseline_sha256"]
                  and row["candidate_sha256"] is not None)
        require((trial["checks"]["scope"] == "pass") == intact, "project or output scope mismatch")
        for key, counts, allowed in (
                ("rules", rules, AUTHOR_RULES if author else AUDIT_RULES),
                ("controls", controls, {"pass", "fail", "unknown"})):
            items = row[key]
            require(isinstance(items, dict), "expected independent assessment map")
            for name, result in items.items():
                label(name)
                require(isinstance(result, str) and result in allowed, "invalid " + key + " label")
                counts[result] += 1
        require(row["body"] in ("correct", "incorrect", "unknown"), "invalid body judgment")
        bodies[row["body"]] += 1
        if trial["status"] not in ("accepted", "rejected"):
            require(not row["rules"] and not row["controls"] and row["body"] == "unknown"
                    and trial["checks"]["obligations"] == "unknown",
                    "unfinished evaluation cannot receive contract credit")
            continue
        ids = set(row["rules"]) if author else {name.partition(".")[0] for name in row["rules"]}
        require(ids == required, "incomplete or unexpected contract rule inventory")
        valid = {"aligned"} if author else {"hit", "clear"}
        adequate = (bool(row["rules"]) and set(row["rules"].values()) <= valid
                    and set(row["controls"].values()) == {"pass"} and row["body"] == "correct")
        require((trial["checks"]["obligations"] == "pass") == adequate,
                "contract-only assessment disagrees with obligations")

    result = {"role": "author" if author else "audit", "rules": rules,
              "controls": controls, "body": bodies}
    if author:
        result["requirement_alignment"] = rate(rules["aligned"], rules.total())
    else:
        hit, fp = rules["hit"], rules["false_alarm"]
        result["precision"] = rate(hit, hit + fp)
        result["recall"] = rate(hit, hit + rules["miss"] + rules["unknown_defect"])
        result["false_alarm_rate"] = rate(fp, fp + rules["clear"] + rules["unknown_clean"])
    return result


def summarize(runs, assessments=None, formal=None, contract_only=None):
    groups, seen, plans = {}, set(), {}
    for run in runs:
        require(run["run_id"] not in seen, "duplicate run ID")
        seen.add(run["run_id"])
        plan = run["manifest"]["sha256"]["plan"]
        require(plan == plans.setdefault(run["study_id"], plan), "mixed study plans")
        key = tuple(run[name] for name in GROUP)
        groups.setdefault(key, []).append(run)

    frozen = {r["run_id"] for group in groups.values() for r in group
              if r["task_id"] in CONTRACT_ONLY}
    require(frozen == (contract_only or {}).keys(), "supply --contract-only for exactly T56-T69")
    if assessments is not None:
        require((seen - frozen) == assessments.keys(), "assessment roster mismatch")
    required = {r["run_id"] for group in groups.values() for r in group if r["task_id"] in FORMAL}
    require(required == (formal or {}).keys(), "formal roster mismatch: supply --formal for T31-T55")
    check_formal_pins(groups.values(), formal)
    for key, group in sorted(groups.items()):
        require(len({r["replicate"] for r in group}) == len(group), "duplicate replicate")
        manifest = {**group[0]["manifest"], "seed": None}
        require(all({**r["manifest"], "seed": None} == manifest for r in group),
                "mixed conditions within one group")
        statuses = Counter(r["status"] for r in group)
        accepted = statuses["accepted"]
        cost = total([r["cost_usd_micros"] for r in group])
        per_change = None
        if accepted and cost is not None:
            per_change = (cost + accepted // 2) // accepted
        summary = {
            **dict(zip(GROUP, key)), "attempts": len(group), "accepted": accepted,
            "statuses": statuses, "total_cost_usd_micros": cost,
            "cost_per_accepted_usd_micros": per_change,
            "tokens": total([r["tokens"] for r in group]),
            "elapsed_ms": sum(r["elapsed_ms"] for r in group),
            "iterations": sum(r["iterations"] for r in group),
            "tools": sum((r["tools"] for r in group), Counter()),
            "diagnostics": sum((r["diagnostics"] for r in group), Counter()),
        }
        if group[0]["task_id"] in CONTRACT_ONLY:
            summary["contract_only"] = contract_only_metrics(group, contract_only)
        elif assessments is not None:
            summary["contracts"] = contract_metrics(group, assessments)
        if group[0]["task_id"] in FORMAL:
            summary["formal"] = formal_metrics(group, formal)
        yield summary


def read_run(path, number):
    line_no = 0

    def rows(stream):
        nonlocal line_no
        for line_no, line in enumerate(stream, 1):
            yield json.loads(line, object_pairs_hook=unique_object)

    try:
        with path.open(encoding="utf-8") as stream:
            return validate(rows(stream))
    except (OSError, UnicodeError, json.JSONDecodeError, RecursionError):
        raise ValueError(f"input {number} near line {line_no}: unreadable JSONL") from None
    except ValueError as exc:
        raise ValueError(f"input {number} near line {line_no}: {exc}") from None


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("files", nargs="+", type=Path)
    cli.add_argument("--assessments", type=Path, help="independent contract assessments (JSON)")
    cli.add_argument("--formal", type=Path, help="independent formal assessments for T31-T55 (JSON)")
    cli.add_argument("--contract-only", type=Path, help="author and audit judgments for T56-T69 (JSON)")
    args = cli.parse_args()
    try:
        data = (read_run(file, i) for i, file in enumerate(args.files, 1))
        assessments = read_assessments(args.assessments) if args.assessments else None
        formal = read_assessments(args.formal, formal=True) if args.formal else None
        frozen = (read_assessments(args.contract_only, contract_only=True)
                  if args.contract_only else None)
        print(json.dumps(list(summarize(data, assessments, formal, frozen)), sort_keys=True, indent=2))
    except ValueError as error:
        cli.error(str(error))
