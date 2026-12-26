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
            if "native_cleanup_proofs" in stats:
                lookups = stats["native_cleanup_proofs"]
                for key in ("hits", "misses"):
                    value = lookups[key]
                    if type(value) is not int or value < 0:
                        raise ValueError(f"invalid counter: native_cleanup_proofs.{key}")
                    native[key] += value
                native["reported_records"] += 1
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
        "| CI suite | Operations | Direct Z3 starts | Package rows | Local rows | Certificates rechecked | Z3 checks avoided by history | By package rows | History hit rate | Package share of direct Z3 starts + history savings |",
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
        "Scope: instrumented LLMLang workspace verify/commit and native build verification in these suites. "
        "Other CI jobs do not use this runtime cache. Direct Z3 checks exclude Boogie subprocesses; "
        "the history hit rate is admitted lookups divided by attempted history lookups, "
        "not a percentage of every CI check. Missing journals are not zeros.",
    ]
    if "proof_identities" in summary:
        lines.extend(ci_proof_trace.render(summary["proof_identities"]))
    if summary["total"].get("boogie_records"):
        total = summary["total"]
        lines += ["", f"Boogie batches started (separate from direct Z3): {total['boogie_batches_started']} "
                  f"across {total['boogie_records']}/{total['records']} recorded operations with batch counters."]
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
            "Older records have no breakdown.",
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
