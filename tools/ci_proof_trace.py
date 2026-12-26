"""Bounded observations from CI journals. Never used for proof admission."""
from collections import Counter, defaultdict
import re

HEX = re.compile("[0-9a-f]{64}")
ROUTES = {"z3", "boogie_batch", "boogie_receipt", "floating", "sequence",
          "boolean_certificate", "alethe_certificate", "decimal_certificate"}
DECISIONS = {"started", "submitted", "receipt", "public_receipt", "partial", "miss",
             "local", "package", "absent", "unadmitted", "certificate_miss", "stale_premises"}
OUTCOMES = {"sat", "unsat", "error", "unknown", "verified", "rejected", "other",
            "complete", "lookup", "fallback"}
MAX_EVENTS = 8192  # per job, independently of the journal's per-operation cap


def valid(trace):
    if not isinstance(trace, dict) or set(trace) != {"events", "workspace", "intent", "dropped", "unavailable"}:
        return False
    if trace["intent"] not in ("unspecified", "cold", "negative"):
        return False
    if trace["workspace"] is not None and not HEX.fullmatch(trace["workspace"]):
        return False
    if any(type(trace[k]) is not int or not 0 <= trace[k] < 2**64 for k in ("dropped", "unavailable")):
        return False
    if not isinstance(trace["events"], list) or len(trace["events"]) > 32:
        return False
    for e in trace["events"]:
        if not isinstance(e, dict) or set(e) != {"route", "obligation", "context", "toolchain", "decision", "outcome"}:
            return False
        if e["route"] not in ROUTES or e["decision"] not in DECISIONS or e["outcome"] not in OUTCOMES:
            return False
        if not all(HEX.fullmatch(e[k]) for k in ("obligation", "context", "toolchain")):
            return False
    return True


class Observations:
    def __init__(self):
        self.rows = []
        self.counts = Counter()

    def add(self, entry, operation):
        if "trace" not in entry:
            self.counts["legacy"] += 1
            return
        trace = entry["trace"]
        try:
            good = valid(trace)
        except TypeError:
            good = False
        if not good:
            self.counts["invalid"] += 1
            return
        self.counts["reported"] += 1
        for k in ("dropped", "unavailable"):
            self.counts[k] += trace[k]
        for e in trace["events"]:
            if len(self.rows) == MAX_EVENTS:
                self.counts["summary_dropped"] += 1
                continue
            key = (e["route"], e["obligation"], e["context"], e["toolchain"])
            self.rows.append((key, trace["workspace"], trace["intent"], operation,
                              e["decision"], e["outcome"], self.counts["reported"]))


def aggregate(jobs):
    coverage = Counter()
    routes = defaultdict(Counter)
    breakdown = Counter()
    groups = defaultdict(Counter)
    examples = []
    for job, obs in jobs.items():
        coverage.update(obs.counts)
        prior = {}
        for key, workspace, intent, operation, decision, outcome, record in obs.rows:
            route = key[0]
            counts = routes[route]
            counts["events"] += 1
            breakdown[(job, route, intent, operation, decision, outcome)] += 1
            groups[key][job] += 1
            if workspace is not None:
                index = (workspace, key)
                if index in prior and prior[index] != record:
                    counts["same_workspace_later_operation"] += 1
                    # Only count explicit successful verifier decisions.
                    # A backend input match alone never implies a hit.
                    if ((route == "boogie_receipt" and decision == "receipt") or
                            (outcome == "verified" and decision in {"package", "local", "receipt", "public_receipt"})):
                        counts["later_reported_reuse"] += 1
                prior.setdefault(index, record)
    for key, occurrences in sorted(groups.items()):
        counts = routes[key[0]]
        counts["keys"] += 1
        if len(occurrences) > 1:
            counts["cross_job_keys"] += 1
        if occurrences.total() > 1:
            counts["repeated_keys"] += 1
            if len(examples) < 12:
                examples.append(dict(zip(("route", "obligation", "context", "toolchain"), key),
                                     jobs=dict(occurrences)))
    return {
        "coverage": dict(coverage),
        "routes": {k: dict(v) for k, v in routes.items()},
        "breakdown": [dict(zip(("job", "route", "intent", "operation", "decision", "outcome"), k), events=n)
                      for k, n in sorted(breakdown.items())],
        "examples": examples,
    }


def render(result):
    c = Counter(result["coverage"])
    lines = ["", "### Diagnostic proof identities", "",
             f"Reporting operations {c['reported']}, without trace (legacy or disabled) {c['legacy']}, invalid detail {c['invalid']}. "
             f"Dropped events {c['dropped'] + c['summary_dropped']}, unavailable identities {c['unavailable']}.",
             "", "| Route | Events | Keys | Repeated keys | Cross-job keys | Later events in same workspace | Of these, reported reuse |",
             "| --- | ---: | ---: | ---: | ---: | ---: | ---: |"]
    for route, values in sorted(result["routes"].items()):
        v = Counter(values)
        lines.append(f"| {route} | {v['events']} | {v['keys']} | {v['repeated_keys']} | "
                     f"{v['cross_job_keys']} | {v['same_workspace_later_operation']} | {v['later_reported_reuse']} |")
    return lines + ["", "Repeats describe observed inputs only. Admission requires applicable proof evidence. "
                     "The JSON breakdown separates declared cold and negative controls, decisions and outcomes."]
