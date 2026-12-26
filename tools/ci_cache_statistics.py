#!/usr/bin/env python3
"""Aggregate the current CI run's verification cache journals."""
import argparse
import collections
import json
import os
from pathlib import Path

if __package__:
    from . import ci_proof_trace
else:
    import ci_proof_trace

FIELDS = {
    "generation_hits": ("generation", "hits"),
    "generation_misses": ("generation", "misses"),
    "verdict_hits": ("verdicts", "hits"),
    "verdict_misses": ("verdicts", "misses"),
    "certificates_generated": ("certificates", "generated"),
    "certificates_replayed": ("certificates", "replayed"),
    "package_rows": ("verification_runs", "package_rows"),
    "local_rows": ("verification_runs", "local_rows"),
    "certificates_rechecked": ("verification_runs", "certificates_rechecked"),
    "history_checks_avoided": ("verification_runs", "solver_checks_avoided"),
    "package_checks_avoided": ("verification_runs", "package_solver_checks_avoided"),
    "history_hits": ("verification_runs", "lookups", "hits"),
    "history_misses": ("verification_runs", "lookups", "misses"),
    "z3_started": ("direct_z3_checks_started",),
}


# Optional journal-only details. Trace truncation never affects these counts.
BACKEND = """
prepared_hits prepared_misses missing_backend boogie_version_started z3_version_started
version_reused fingerprint_reused fingerprint_derived receipt_full receipt_partial
receipt_miss receipt_unavailable procedures_restored procedures_fresh
scalar_batches_requested refinement_batches_requested batch_process_complete
z3_sat z3_unsat z3_unknown z3_error package_certificates local_certificates local_verdicts
""".split()


def optional_counts(entry, values):
    disk = entry["cache_stats"].get("generation_disk")
    if disk is not None:
        if isinstance(disk, dict) and all(type(disk.get(k)) is int and disk[k] >= 0 for k in ("hits", "misses")):
            values.update(generation_disk_records=1, generation_disk_hits=disk["hits"],
                          generation_disk_misses=disk["misses"])
        else:
            values["generation_disk_invalid"] = 1
    if "backend" not in entry:
        return
    b = entry["backend"]
    starts = values.get("boogie_batches_started")
    if (not isinstance(b, dict) or starts is None
            or not all(type(b.get(k)) is int and b[k] >= 0 for k in BACKEND)
            or sum(b[k] for k in ("z3_sat", "z3_unsat", "z3_unknown", "z3_error")) != values["z3_started"]
            or not b["batch_process_complete"] <= starts <= (
                b["scalar_batches_requested"] + b["refinement_batches_requested"])
            or b["package_certificates"] + b["local_certificates"] + b["local_verdicts"] != values["history_hits"]):
        values["backend_invalid"] = 1
        return
    values.update({k: b[k] for k in BACKEND})
    values.update(backend_records=1, backend_batches_started=starts)


def backend_markdown(total):
    if not total:
        return []
    c = collections.Counter(total)
    def rate(name):
        return ratio(c[name + "_hits"], c[name + "_hits"] + c[name + "_misses"])

    lines = ["", "### Cache lookup coverage", "",
             f"Generation hits {rate('generation')}, including disk restores. "
             f"Disk hits {rate('generation_disk')} across {c['generation_disk_records']}/{c['records']} operations. "
             f"Verdict hits {rate('verdict')}. Each denominator is hits plus misses for that lookup family.",
             f"Reported certificates generated {c['certificates_generated']}, replayed {c['certificates_replayed']}. "
             "Certificate evidence may overlap history rechecks. A recheck alone is never a verdict hit.",
             "", f"Backend detail covers {c['backend_records']}/{c['records']} recorded operations "
             f"({c['backend_invalid']} invalid backend details, {c['generation_disk_invalid']} invalid disk details)."]
    if not c["backend_records"]:
        return lines

    lookups = c["receipt_full"] + c["receipt_partial"] + c["receipt_miss"]
    requested = c["scalar_batches_requested"] + c["refinement_batches_requested"]
    started = c["backend_batches_started"]
    lines += [
        "", "### Backend detail for covered operations", "",
        "| Measurement | Count or hit rate |", "| --- | --- |",
        f"| Scalar preparation hits / attempts | {rate('prepared')} |",
        f"| Missing scalar backend before version probes | {c['missing_backend']} |",
        f"| Version processes started by scalar verification, Boogie / Z3 | {c['boogie_version_started']} / {c['z3_version_started']} |",
        f"| Boogie version observations reused | {c['version_reused']} |",
        f"| Proof scope digest hits / attempts | {ratio(c['fingerprint_reused'], c['fingerprint_reused'] + c['fingerprint_derived'])} |",
        f"| Full receipt hits / attempted function lookups | {ratio(c['receipt_full'], lookups)} |",
        f"| Partial receipts / misses / functions without key | {c['receipt_partial']} / {c['receipt_miss']} / {c['receipt_unavailable']} |",
        f"| Restored / fresh scalar procedures | {c['procedures_restored']} / {c['procedures_fresh']} |",
        f"| Requested proof batches, scalar / dependency refinement | {c['scalar_batches_requested']} / {c['refinement_batches_requested']} |",
        f"| Proof processes started / completed | {started} / {c['batch_process_complete']} |",
        f"| Unstarted / started without completion | {requested - started} / {started - c['batch_process_complete']} |",
        f"| Direct Z3 checks, SAT / UNSAT / unknown / error | {c['z3_sat']} / {c['z3_unsat']} / {c['z3_unknown']} / {c['z3_error']} |",
        f"| History hits, package recheck / local recheck / local verdict | {c['package_certificates']} / {c['local_certificates']} / {c['local_verdicts']} |",
        "",
        "Direct Z3 counts check attempts, including transport errors. Z3 work inside Boogie is unobserved. "
        "Process completion includes unsuccessful proofs. Procedures include domain probes. "
        "Full and partial receipts overlap verdict hits. Unavailable keys are outside the lookup denominator. "
        "History hits count admissions, while rows above count reported evidence.",
    ]
    return lines


def journal(path, observations=None):
    counts = collections.Counter()
    native = collections.Counter()
    operations = collections.defaultdict(collections.Counter)
    with path.open(encoding="utf-8") as stream:
        for line in stream:
            entry = json.loads(line)
            if entry["schema"] != "llmlang-ci-cache-stats/v1":
                raise ValueError("unexpected journal schema")
            op = entry["operation"]
            if op not in ("verify_workspace", "commit_workspace", "build_verification"):
                raise ValueError("unexpected verification operation")
            stats = entry["cache_stats"]
            values = {}
            for name, keys in FIELDS.items():
                value = stats
                for key in keys:
                    value = value[key]
                if type(value) is not int or value < 0:
                    raise ValueError(f"invalid counter: {name}")
                values[name] = value
            if "boogie_batches_started" in stats:
                batches = stats["boogie_batches_started"]
                if type(batches) is not int or batches < 0:
                    raise ValueError("invalid counter: boogie_batches_started")
                values["boogie_batches_started"] = batches
                values["boogie_records"] = 1
            if "history_misses" in entry:
                detail = entry["history_misses"]
                for key in ("no_candidate", "unadmitted_candidate", "secondary_hits"):
                    value = detail[key]
                    if type(value) is not int or value < 0:
                        raise ValueError(f"invalid counter: history_misses.{key}")
                    values[f"history_{key}"] = value
                misses = values["history_misses"]
                if (detail["no_candidate"] + detail["unadmitted_candidate"] != misses
                        or detail["secondary_hits"] > misses):
                    raise ValueError("inconsistent history miss counters")
                values["history_detail_records"] = 1
                values["history_unresolved"] = misses - detail["secondary_hits"]
            if "native_cleanup_proofs" in stats:
                lookups = stats["native_cleanup_proofs"]
                for key in ("hits", "misses"):
                    value = lookups[key]
                    if type(value) is not int or value < 0:
                        raise ValueError(f"invalid counter: native_cleanup_proofs.{key}")
                    native[key] += value
                native["reported_records"] += 1
            optional_counts(entry, values)
            if observations is not None:
                observations.add(entry, op)
            values["records"] = 1
            counts.update(values)
            operations[op].update(values)
    if not counts["records"]:
        raise ValueError("empty journal")
    return counts, operations, native


def native_metrics(native, records):
    result = {**native, "recorded_operations": records}
    lookups = native["hits"] + native["misses"]
    if lookups:
        result["hit_rate"] = native["hits"] / lookups
    return result


def summarise(jobs, results):
    summary = {}
    traces = {}
    total = collections.Counter()
    native_total = collections.Counter()
    for name, path in jobs:
        # Matrix shards are reported separately but the required gate sees
        # the aggregate reusable workflow result, not its child jobs.
        conclusion = results.get(name, results.get(name.split("/", 1)[0], {}))
        if isinstance(conclusion, dict):
            conclusion = conclusion.get("result")
        try:
            observations = ci_proof_trace.Observations()
            counts, operations, native = journal(path, observations)
            traces[name] = observations
        except (OSError, ValueError, UnicodeError, KeyError, TypeError) as error:
            summary[name] = {"coverage": "missing", "reason": str(error)}
            continue
        summary[name] = {
            "coverage": "partial" if conclusion not in (None, "success") else "recorded",
            "counts": dict(counts),
            "operations": {op: dict(items) for op, items in operations.items()},
        }
        total.update(counts)
        if native["reported_records"]:
            summary[name]["native_cleanup_proofs"] = native_metrics(native, counts["records"])
            native_total.update(native)
    complete = bool(summary) and all(j["coverage"] == "recorded" for j in summary.values())
    result = {"schema": "llmlang-ci-cache-summary/v1", "complete": complete,
              "jobs": summary, "total": dict(total)}
    if native_total["reported_records"]:
        result["native_cleanup_proofs"] = native_metrics(native_total, total["records"])
    result["proof_identities"] = ci_proof_trace.aggregate(traces)
    return result


def ratio(left, right):
    return f"{left}/{right} ({left / right:.1%})" if right else "n/a"


def metrics(c):
    return (
        c.get("records", 0), c.get("z3_started", 0),
        c.get("package_rows", 0), c.get("local_rows", 0),
        c.get("certificates_rechecked", 0), c.get("history_checks_avoided", 0),
        c.get("package_checks_avoided", 0),
        ratio(c.get("history_hits", 0), c.get("history_hits", 0) + c.get("history_misses", 0)),
        ratio(c.get("package_checks_avoided", 0),
              c.get("z3_started", 0) + c.get("history_checks_avoided", 0)),
    )


def markdown(summary):
    lines = [
        "## LLMLang verification cache",
        "",
        "| CI suite | Operations | Direct Z3 checks | Package rows | Local rows | Certificates rechecked | Z3 checks avoided by history | By package rows | History hit rate | Package share of direct Z3 checks + history savings |",
        "| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |",
    ]
    for name, row in summary["jobs"].items():
        if row["coverage"] == "missing":
            lines.append(f"| {name} | No journal | | | | | | | | |")
        else:
            label = name + (" (partial)" if row["coverage"] == "partial" else "")
            lines.append("| " + " | ".join(map(str, (label, *metrics(row["counts"])))) + " |")
    if summary["total"]:
        label = "Total" if summary["complete"] else "Recorded subtotal (incomplete)"
        lines.append("| " + " | ".join(map(str, (label, *metrics(summary["total"])))) + " |")
    lines += [
        "",
        "Coverage includes recorded workspace verify and commit verification passes and independent "
        "backend verification during builds or imports. Direct Z3 checks exclude Boogie subprocesses. "
        "The history hit rate divides admissions by attempted history lookups. Missing journals are excluded.",
    ]
    if "proof_identities" in summary:
        lines.extend(ci_proof_trace.render(summary["proof_identities"]))
    if summary["total"].get("boogie_records"):
        total = summary["total"]
        lines += ["", f"Boogie batches started (separate from direct Z3): {total['boogie_batches_started']} "
                  f"across {total['boogie_records']}/{total['records']} recorded operations with batch counters."]
    lines.extend(backend_markdown(summary["total"]))
    if summary["total"].get("history_detail_records"):
        lines += [
            "",
            "### Verification history misses",
            "",
            "| CI suite | Reporting operations | No candidate | Candidates unadmitted | Secondary hits among misses |",
            "| --- | ---: | ---: | ---: | ---: |",
        ]
        for name, row in summary["jobs"].items():
            if row["coverage"] != "missing":
                label = name + (" (partial)" if row["coverage"] == "partial" else "")
                lines.append(misses_markdown_row(label, row["counts"]))
        label = "Total" if summary["complete"] else "Recorded subtotal (incomplete)"
        lines.append(misses_markdown_row(label, summary["total"]))
        lines += [
            "",
            "The two candidate columns partition reported history misses. Secondary hits are the "
            "subset discharged by local receipt or certificate replay before the solver path. "
            f"Remaining misses in covered records {summary['total']['history_unresolved']}. "
            "These may reach a solver. Older records have no breakdown.",
        ]
    if native := summary.get("native_cleanup_proofs"):
        lines += [
            "",
            "### Native cleanup proof cache",
            "",
            "| CI suite | Records with native counters | Hits | Misses | Hit rate |",
            "| --- | ---: | ---: | ---: | ---: |",
        ]
        for name, row in summary["jobs"].items():
            if row["coverage"] == "missing":
                lines.append(f"| {name} | No journal | | | |")
                continue
            label = name + (" (partial)" if row["coverage"] == "partial" else "")
            if stats := row.get("native_cleanup_proofs"):
                lines.append(native_markdown_row(label, stats))
            else:
                lines.append(f"| {label} | 0/{row['counts']['records']} | | | n/a |")
        label = "Total" if summary["complete"] else "Recorded subtotal (incomplete)"
        lines.append(native_markdown_row(label, native))
        lines += [
            "",
            "Coverage is records reporting native counters divided by recorded operations. "
            "The hit rate uses only reported native proof lookups. Older and ineligible "
            "records can omit these counters.",
        ]
    else:
        lines += ["", "Native cleanup proof lookups were unmeasured in the supplied journals."]
    return "\n".join(lines) + "\n"


def misses_markdown_row(label, counts):
    coverage = f"{counts.get('history_detail_records', 0)}/{counts['records']}"
    if not counts.get("history_detail_records"):
        return f"| {label} | {coverage} | | | |"
    return (f"| {label} | {coverage} | {counts['history_no_candidate']} | "
            f"{counts['history_unadmitted_candidate']} | {counts['history_secondary_hits']} |")


def native_markdown_row(label, stats):
    hits, misses = stats["hits"], stats["misses"]
    coverage = f"{stats['reported_records']}/{stats['recorded_operations']}"
    return f"| {label} | {coverage} | {hits} | {misses} | {ratio(hits, hits + misses)} |"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--job", action="append", required=True, metavar="NAME=JOURNAL")
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    jobs = [(name, Path(path)) for name, path in (job.split("=", 1) for job in args.job)]
    result = summarise(jobs, json.loads(os.environ.get("CI_JOB_RESULTS", "{}")))
    args.output.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    print(markdown(result), end="")
    if summary_path := os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(summary_path, "a", encoding="utf-8") as stream:
            stream.write(markdown(result))


if __name__ == "__main__":
    main()
