"""Replay synthetic staged judge evidence against separately frozen organizer bytes."""

from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import platform
import runpy
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "7e5c75c5da8b8ff6d0019119804f5dc0eeec5f29"
BRIEF = "agent-test-tasks/examples/T30-longitudinal-maintenance.md"
ASSIGNMENT = "agent-test-tasks/assignment.py"
TRACE = "agent-test-tasks/trace.py"
PREFLIGHT = "research/language-design/RT-01/PUBLIC-ASSIGNMENT-PREFLIGHT-01/evidence.json"
INPUTS = (BRIEF, ASSIGNMENT, TRACE, PREFLIGHT, "agent-test-tasks/TRACE.md",
          "agent-test-tasks/PROTOCOL.md", "agent-test-tasks/CONTRACT-STUDY.md")
LABEL = "invented-T30-archive-v1"


def sha(blob):
    """Identify the exact bytes of a stage artifact."""
    return sha256(blob).hexdigest()


def encode(obj):
    """Encode an invented archive object and define its fixture identity."""
    return json.dumps(obj, sort_keys=True, separators=(",", ":")).encode()


def pin(obj):
    """Digest the fixture's explicitly canonical archive bytes."""
    return sha(encode(obj))


def require(condition, reason):
    """Refuse ambiguous or stale archive joins."""
    if not condition:
        raise ValueError(reason)


def pinned(path):
    """Read the exact public input after comparing its checked-out bytes."""
    data = subprocess.check_output(["git", "show", f"{PIN}:{path}"], cwd=ROOT)
    require(data == (ROOT / path).read_bytes(), f"changed input: {path}")
    return data


def packet_digests(inputs):
    """Re-export all public releases under the same T30 identifier."""
    entry = json.loads(inputs[PREFLIGHT])["records"]["T30"]
    require(entry["source_sha256"] == sha(inputs[BRIEF]), "brief disagrees with preflight")
    renderer = runpy.run_path(str(ROOT / ASSIGNMENT))["brief"]
    releases = [{"release": release, "public_brief_sha256": sha(renderer("T30", release).encode())}
                for release in range(1, 6)]
    require(releases == entry["rendered_releases"], "rendered release digest changed")
    require(len({row["public_brief_sha256"] for row in releases}) == 5, "release identity collision")
    return releases


def schedule(packets):
    """Build the issued start envelope and expected assessment key sets."""
    plan = {"study": LABEL, "arm": "F", "task": "T30",
            "stage_packets": packets, "evaluation": "synthetic-evaluator-release-2",
            "rules": ["synthetic-policy", "synthetic-compatibility"],
            "mutants": ["synthetic-retry-control"]}
    oracle = {"fixture": LABEL, "revision": plan["evaluation"],
              "rules": plan["rules"], "mutants": plan["mutants"]}
    labels = {name: {"fixture": LABEL, "pin": name}
              for name in ("baseline", "prompt", "instructions", "tools", "environment", "pricing")}
    labels.update(task={"task": "T30", "packet_schedule": packets}, plan=plan, oracle=oracle)
    start = {
        "event": "start", "run_id": f"{LABEL}-01", "seq": 0, "elapsed_ms": 0, "schema": 1,
        "study_id": LABEL, "arm": "F", "task_id": "T30", "language": "llmlang", "replicate": 1,
        "manifest": {"model": "fixture-model", "reasoning": "fixture-none", "seed": 11,
                     "limits": {"iterations": 3, "tokens": 200, "elapsed_ms": 600, "cost_usd_micros": 1000},
                     "sha256": {name: pin(value) for name, value in labels.items()}},
    }
    return plan, labels, start


def snapshots(packets, baseline):
    """Build separate invented supervisor receipts for five staged artifacts."""
    stages, archive = [], {}
    previous = baseline
    for packet in packets:
        release = packet["release"]
        first = {"data": "invented first submission", "stage": release, "previous": previous}
        final = {"data": "invented final submission", "stage": release, "previous": previous}
        stage = {**packet, "previous_sha256": previous,
                 "first_sha256": pin(first), "candidate_sha256": pin(final)}
        archive.update({pin(first): first, pin(final): final})
        stages.append(stage)
        previous = stage["candidate_sha256"]
    return stages, archive


def bind_report(bundle, report):
    """Attach report bytes and their shared digest to the actual trace and assessment."""
    bundle["report"] = report
    bundle["assessment"]["report_sha256"] = pin(report)
    bundle["trace"][-1]["report_sha256"] = pin(report)


def baseline_fixture(start, stamps, archive):
    """Create one conforming invented cumulative F trace; no participant executed."""
    first = stamps[0]["first_sha256"]
    final = stamps[-1]["candidate_sha256"]
    rid = start["run_id"]
    outcome = {
        "run_id": rid, "candidate_sha256": final, "report_sha256": None, "first_sha256": first,
        "initial": "defective", "defects": {"synthetic-early-defect": "caught"},
        "rules": {"synthetic-policy": "aligned", "synthetic-compatibility": "aligned"},
        "mutants": {"synthetic-retry-control": "killed"},
        "repairs": {"synthetic-early-defect": "fixed"}, "regression": "no",
    }
    tokens = {"input": 4, "output": 2, "cached_input": 0, "reasoning": 0}
    trace = [deepcopy(start)]
    for step, phase in enumerate(("author", "fix"), 1):
        trace.append({"event": "model", "phase": phase, "run_id": rid, "seq": step,
                      "elapsed_ms": 10 * step, "latency_ms": 1, "iteration": step,
                      "tokens": tokens, "cost_usd_micros": 40})
    trace.append({"event": "tool", "phase": "judge", "run_id": rid, "seq": 3, "elapsed_ms": 30,
                  "tool": "fixture_evaluator", "outcome": "ok", "diagnostic": None,
                  "latency_ms": 1, "cost_usd_micros": 10})
    trace.append({"event": "end", "status": "accepted", "run_id": rid, "seq": 4, "elapsed_ms": 30,
                  "candidate_sha256": final, "report_sha256": None, "checks": {
                      key: "pass" for key in ("behavior", "regression", "scope", "obligations")}})
    bundle = {"trace": trace, "assessment": outcome, "archive": deepcopy(archive)}
    report = {"scope_sha256": pin(start), "oracle_sha256": start["manifest"]["sha256"]["oracle"],
              "stages": deepcopy(stamps), "assessment": deepcopy({
                  key: value for key, value in outcome.items() if key != "report_sha256"})}
    bind_report(bundle, report)
    return bundle


def summarize(api, bundle):
    """Use the unchanged schema-1 trace reducer for its existing responsibilities."""
    trace, assessment = bundle["trace"], bundle["assessment"]
    run = api["validate"](trace)
    summary, = api["summarize"]([run], {run["run_id"]: assessment})
    return summary["contracts"]


def verify_scope(bundle, issued, plan, stamps):
    """Join actual report and artifact identities to independently recorded scope."""
    trace, assessment, report = (bundle[key] for key in ("trace", "assessment", "report"))
    require(trace[0] == issued, "different issued trial")
    require(pin(report) == trace[-1]["report_sha256"], "different report bytes")
    require(report["scope_sha256"] == pin(issued), "different report scope")
    require(report["oracle_sha256"] == issued["manifest"]["sha256"]["oracle"], "different report oracle")
    require(len(report["stages"]) == len(stamps), "missing or additional stage receipt")
    for observed, frozen in zip(report["stages"], stamps, strict=True):
        require(observed == frozen, "different frozen stage")
        for key in ("first_sha256", "candidate_sha256"):
            digest = frozen[key]
            require(digest in bundle["archive"] and pin(bundle["archive"][digest]) == digest,
                    "missing or changed candidate bytes")
    require(report["assessment"] == {key: value for key, value in assessment.items()
                                     if key != "report_sha256"}, "different assessed outcomes")
    require(assessment["first_sha256"] == stamps[0]["first_sha256"], "different first snapshot")
    require(assessment["candidate_sha256"] == stamps[-1]["candidate_sha256"], "different final snapshot")
    require(set(assessment["rules"]) == set(plan["rules"]) and
            set(assessment["mutants"]) == set(plan["mutants"]), "incomplete issued inventory")


def controls(good, api, issued, plan, stamps):
    """Exercise coherent but different inputs that a structural reducer cannot resolve."""
    variants = {}

    def case(name, reason):
        """Allocate a new independent copy and turn the expected failure into data."""
        bundle = deepcopy(good)
        variants[name] = bundle, reason
        return bundle

    model = case("different_model_settings", "different issued trial")
    model["trace"][0]["manifest"]["reasoning"] = "fixture-other"
    wrong_release = case("same_task_earlier_packet_in_stage_five", "different frozen stage")
    wrong_release["report"]["stages"][4]["public_brief_sha256"] = stamps[0]["public_brief_sha256"]
    bind_report(wrong_release, wrong_release["report"])
    oracle = case("stale_oracle_and_matching_report_pin", "different report oracle")
    oracle["report"]["oracle_sha256"] = pin({"revision": "synthetic-evaluator-release-1"})
    bind_report(oracle, oracle["report"])
    report_scope = case("stale_report_scope", "different report scope")
    report_scope["report"]["scope_sha256"] = pin({"run": "different-frozen-scope"})
    bind_report(report_scope, report_scope["report"])
    truncated = case("omitted_release_receipt", "missing or additional stage receipt")
    truncated["report"]["stages"].pop(2)
    bind_report(truncated, truncated["report"])
    first = case("later_snapshot_in_first_assessment", "different first snapshot")
    first["assessment"]["first_sha256"] = first["report"]["assessment"]["first_sha256"] = (
        stamps[4]["first_sha256"])
    bind_report(first, first["report"])
    incomplete = case("missing_rule_inventory_entry", "incomplete issued inventory")
    del incomplete["assessment"]["rules"]["synthetic-compatibility"]
    del incomplete["report"]["assessment"]["rules"]["synthetic-compatibility"]
    bind_report(incomplete, incomplete["report"])
    report_text = case("changed_report_bytes_without_pin_update", "different report bytes")
    report_text["report"]["scope_sha256"] = "0" * 64
    snapshot = case("changed_bytes_at_same_candidate_address", "missing or changed candidate bytes")
    snapshot["archive"][stamps[-1]["candidate_sha256"]]["data"] = "different invented candidate"
    detached_outcome = case("reclassified_rule_in_assessment_only", "different assessed outcomes")
    detached_outcome["assessment"]["rules"]["synthetic-compatibility"] = "unknown"
    final = case("older_candidate_in_final_trace_and_assessment", "different final snapshot")
    final["trace"][-1]["candidate_sha256"] = final["assessment"]["candidate_sha256"] = (
        stamps[-2]["candidate_sha256"])
    final["report"]["assessment"]["candidate_sha256"] = final["assessment"]["candidate_sha256"]
    bind_report(final, final["report"])

    evidence = {}
    for name, (bundle, reason) in variants.items():
        baseline = summarize(api, bundle)
        try:
            verify_scope(bundle, issued, plan, stamps)
        except ValueError as exc:
            require(str(exc) == reason, f"unexpected refusal for {name}: {exc}")
        else:
            raise ValueError(f"archive gate admitted changed bundle: {name}")
        evidence[name] = {"ordinary_contract_projection": baseline, "archive_refusal": reason,
                          "mutant_bundle_sha256": pin(bundle)}
    return evidence


def main():
    """Emit inputs, invented cumulative trial receipts and all refusal outcomes."""
    inputs = {path: pinned(path) for path in INPUTS}
    packets = packet_digests(inputs)
    plan, labels, issued = schedule(packets)
    stamps, archive = snapshots(packets, issued["manifest"]["sha256"]["baseline"])
    good = baseline_fixture(issued, stamps, archive)
    api = runpy.run_path(str(ROOT / TRACE))
    projection = summarize(api, good)
    verify_scope(good, issued, plan, stamps)
    evidence = {"pin": PIN, "python": platform.python_version(), "live_trials": 0,
                "checker_sha256": sha(Path(__file__).read_bytes()),
                "sources_sha256": {path: sha(value) for path, value in inputs.items()},
                "issued_objects": labels, "issued_start": issued, "frozen_stage_receipts": stamps,
                "baseline": good, "ordinary_contract_projection": projection,
                "archive_controls": controls(good, api, issued, plan, stamps)}
    print(json.dumps(evidence, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
