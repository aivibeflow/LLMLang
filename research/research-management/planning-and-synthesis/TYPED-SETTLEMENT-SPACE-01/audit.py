"""Independently reconstruct the exact finite roster, row relation and controls."""

import argparse
from collections import Counter
import gzip
from itertools import chain
import json
from math import prod
from pathlib import Path
import subprocess


PERMITTED_ROUTES = {
    "os-thread": {"sync-inline"},
    "stackless": {"sync-inline", "cooperative-offload"},
    "stackful": {"sync-inline", "suspending-inline", "cooperative-offload"},
}
CROSS_THREAD = {
    "owned-send": True, "owned-affine": False,
    "shared-sync": True, "shared-nonsync": False,
    "exclusive-send": True, "exclusive-nonsend": False,
}
SELECTED = {
    "normal": "Completed(normal)",
    "domain-error": "Completed(domain-error)",
    "body-cancel": "Cancelled",
    "cleanup-cancel": "Completed(normal)",
}
DISPOSITIONS = {
    "success-consumes": ("consumed", "model-admitted", "settled", "settle:consumed"),
    "error-consumes": ("consumed", "model-admitted", "settled", "settle:consumed"),
    "error-unknown": ("quarantined", "unavailable", "release-disposition-unknown", "quarantine:owner"),
}
WAIT = ["coroutine_switch", "coroutine_wait"]
KNOWN_IMPLEMENTATION = {"no-scheduling": [], "thread-block": ["thread_block"], "unknown": None}


def require(condition, explanation):
    if not condition:
        raise ValueError(explanation)


def oracle(coordinate):
    (context, route, capture, lifetime, provider, bound,
     exit_kind, release, channel, publication) = coordinate
    remote = route == "cooperative-offload"
    loan = capture in {"shared-sync", "shared-nonsync", "exclusive-send", "exclusive-nonsend"}
    permitted = context in PERMITTED_ROUTES and route in PERMITTED_ROUTES[context]
    worker_effect = KNOWN_IMPLEMENTATION[provider]
    waits = route in {"cooperative-offload", "suspending-inline"}
    blocking_inline = worker_effect == ["thread_block"] and not remote
    known = (WAIT if waits else []) + (["thread_block"] if blocking_inline else [])
    caller = known if remote or worker_effect is not None else None
    helper = worker_effect if remote else []
    rejection = [
        (context == "os-thread" and (remote or exit_kind in {"body-cancel", "cleanup-cancel"}),
         "outside-fixture", "thread-outside-cooperative-fixture"),
        (not permitted, "conflict", "stackful-call-required"),
        (loan and lifetime == "ends-before-settlement", "conflict", "loan-expires"),
        (remote and not CROSS_THREAD[capture], "conflict", "transfer-property-missing"),
        (blocking_inline and context in {"stackless", "stackful"}, "conflict", "inline-thread-block"),
        ((blocking_inline and bound != "all") or (waits and bound == "none"),
         "conflict", "caller-bound-exceeded"),
        (worker_effect is None, "unavailable", "provider-effect-unknown"),
    ]
    evidence = {"caller_known": known, "caller_effects": caller, "helper_effects": helper}
    for rejected, status, reason in rejection:
        if rejected:
            return {**evidence, "status": status, "reason": reason, "events": [],
                    "terminal": None, "owner": "not-executed"}

    early = publication == "on-cancel-request" and exit_kind in {"body-cancel", "cleanup-cancel"}
    disposition = DISPOSITIONS.get(release)
    if release == "error-retains":
        exports_owner = channel == "typed-owner" and exit_kind != "body-cancel" and not early
        disposition = (
            ("result", "model-admitted", "settled", "forward:owner") if exports_owner
            else ("cleanup", "conflict", "retained-owner-unrouted", "retain:owner")
        )
    owner, status, reason, owner_event = disposition
    selected = SELECTED[exit_kind]
    publish = f"publish:{selected}"
    before_dispatch = ["cancel-request"] if exit_kind == "body-cancel" else []
    after_dispatch = ["cancel-request"] if exit_kind == "cleanup-cancel" else []
    if early:
        (before_dispatch or after_dispatch).append(publish)
        status, reason = "conflict", "premature-publication"
    late_publication = [publish] if status == "model-admitted" else []
    return {**evidence, "status": status, "reason": reason, "owner": owner,
            "terminal": selected if early or late_publication else None,
            "events": [f"select:{selected}", *before_dispatch, f"dispatch:{route}", *after_dispatch,
                       f"release:{release}", owner_event, *late_publication]}


def coordinate_at(index, axes):
    digits = []
    for values in reversed(axes):
        index, digit = divmod(index, len(values))
        digits.append(values[digit])
    require(index == 0, "coordinate index outside roster")
    return list(reversed(digits))


def verify_sources(protocol):
    baseline = protocol["baseline"]

    def pinned(path):
        return subprocess.check_output(["git", "show", f"{baseline}:{path}"])

    for path, expected in protocol["source_blobs"].items():
        blob = subprocess.check_output(["git", "rev-parse", f"{baseline}:{path}"], text=True).strip()
        require(blob == expected, f"wrong source object: {path}")
    registry = json.loads(pinned("research/research-management/registry/synthesis.json"))
    study = next(study for study in registry["studies"] if study["id"] == protocol["study"])
    criterion = next(item for item in study["criteria"] if item["id"] == protocol["criterion"])
    require(criterion["test"] == protocol["test"] and criterion["status"] == "open", "wrong registry test")
    for path in protocol["source_blobs"]:
        if path.startswith("draft/adr/"):
            require("**Status** — Accepted" in pinned(path).decode(), f"wrong ADR authority: {path}")


def validate(lines, protocol, summarize=False):
    header = json.loads(next(lines, "null"))
    axes = protocol["axes"]
    require(header == {key: protocol[key] for key in ("experiment", "baseline", "axes")}, "wrong roster header")
    require(list(header["axes"]) == list(axes), "wrong axis order")
    dimensions = list(axes.values())
    count = prod(map(len, dimensions))
    totals, reasons, contexts, effects, owners, status_by_route, projection = (Counter() for _ in range(7))
    witnesses = {}
    first_policy = None
    seen = 0
    for index, line in enumerate(lines):
        require(index < count, "extra roster row")
        row = json.loads(line)
        seen += 1
        expected = coordinate_at(index, dimensions)
        require(row.pop("coordinate") == expected, f"wrong coordinate at {index}")
        require(row == oracle(expected), f"wrong observation at {index}")
        if not summarize:
            continue
        status = row["status"]
        context, route, *_, exit_kind, release, channel, publication = expected
        totals[status] += 1
        reasons[row["reason"]] += 1
        contexts[(context, status)] += 1
        status_by_route[(route, status)] += 1
        owners[(row["owner"], status)] += 1
        effects[(route, str(row["caller_effects"]), str(row["helper_effects"]))] += 1
        if publication == "after-settlement":
            first_policy = row
        else:
            matches = row == first_policy
            projection[(exit_kind, "full_equal" if matches else "full_differs")] += 1
            if not matches and row["terminal"] is not None and row["terminal"] == first_policy["terminal"]:
                projection[(exit_kind, "same_terminal_different_full")] += 1
        if row["reason"] not in witnesses:
            witnesses[row["reason"]] = {"coordinate": expected, **row}
    require(seen == count, "missing roster rows")
    return {
        "rows": count,
        "by_status": dict(totals),
        "by_reason": dict(reasons),
        "by_context_status": table(contexts),
        "by_route_status": table(status_by_route),
        "by_owner_status": table(owners),
        "effect_projections": table(effects),
        "paired_publication": table(projection),
        "first_witness_by_reason": witnesses,
    }


def table(counter):
    return [[*columns, count] for columns, count in sorted(counter.items())]


def mutation_controls(path, protocol):
    with gzip.open(path, "rt", encoding="utf-8") as stream:
        header, first, second, third = (json.loads(next(stream)) for _ in range(4))
    wrong_baseline = {**header, "baseline": "0" * 40}
    wrong_verdict = {**first, "reason": "wrong-verdict"}
    wrong_trace = {**first, "events": list(reversed(first["events"]))}
    require(wrong_trace != first, "ineffective trace mutation")
    changes = {
        "omitted": [header, second, third],
        "duplicate": [header, first, first, second, third],
        "reordered": [header, second, first, third],
        "wrong-baseline": [wrong_baseline, first, second, third],
        "same-input-wrong-verdict": [header, wrong_verdict, second, third],
        "same-input-changed-trace": [header, wrong_trace, second, third],
    }
    results = {}
    for name, payload in changes.items():
        with gzip.open(path, "rt", encoding="utf-8") as stream:
            for _ in range(4):
                next(stream)
            try:
                validate(chain(map(json.dumps, payload), stream), protocol)
            except ValueError as error:
                results[name] = str(error)
            else:
                raise ValueError(f"audit accepted planted mutation {name}")
    return results


def semantic_controls():
    # Ordered axes are explicit here so these predictions also exercise the coordinate contract.
    base = ["stackless", "cooperative-offload", "owned-send", "through-settlement",
            "thread-block", "task-wait", "body-cancel", "error-consumes", "no-owner", "after-settlement"]

    def check(expected_reason, **changes):
        case = base.copy()
        for index, value in changes.items():
            case[POSITIONS[index]] = value
        result = oracle(case)
        require(result["reason"] == expected_reason, f"control failed: {case}")
        return result

    result = check("settled")
    require(result["caller_effects"] == WAIT and result["helper_effects"] == ["thread_block"],
            "wrong context attribution")
    require(result["events"] == ["select:Cancelled", "cancel-request", "dispatch:cooperative-offload",
                                  "release:error-consumes", "settle:consumed", "publish:Cancelled"],
            "wrong positive cancellation trace")
    check("inline-thread-block", route="sync-inline", bound="all")
    check("inline-thread-block", context="stackful", route="sync-inline", bound="all")
    check("settled", context="os-thread", route="sync-inline", bound="all", exit="normal")
    for capture in ("shared-nonsync", "exclusive-nonsend"):
        check("transfer-property-missing", capture=capture)
        check("settled", capture=capture, route="sync-inline", provider_effect="no-scheduling")
    for capture in ("shared-sync", "exclusive-send"):
        check("settled", capture=capture)
        check("loan-expires", capture=capture, lifetime="ends-before-settlement")
    require(check("settled", lifetime="ends-before-settlement") == result, "owned lifetime changed")
    check("caller-bound-exceeded", provider_effect="no-scheduling", bound="none")
    check("stackful-call-required", route="suspending-inline", bound="all")
    check("provider-effect-unknown", provider_effect="unknown")
    check("caller-bound-exceeded", provider_effect="unknown", bound="none")
    require(check("settled", release="error-retains", exit="normal",
                  result_channel="typed-owner")["owner"] == "result", "retention not forwarded")
    check("retained-owner-unrouted", release="error-retains", exit="normal")
    check("retained-owner-unrouted", release="error-retains", result_channel="typed-owner")
    unknown = check("release-disposition-unknown", release="error-unknown")
    require(unknown["owner"] == "quarantined" and unknown["terminal"] is None, "quarantine observable")
    late = check("settled", exit="cleanup-cancel")
    require(late["terminal"] == "Completed(normal)" and late["events"][-1] == "publish:Completed(normal)",
            "late cancellation replaced the outcome")
    early = check("premature-publication", publication="on-cancel-request")
    require(early["terminal"] == result["terminal"] and early["events"] != result["events"], "scalar control")
    late_owner = check("premature-publication", exit="cleanup-cancel", release="error-retains",
                       result_channel="typed-owner", publication="on-cancel-request")
    require(late_owner["owner"] == "cleanup", "late owner forwarded to an already published result")
    normal = check("settled", exit="normal")
    require(normal == check("settled", exit="normal", publication="on-cancel-request"), "no-request control")
    return "all preregistered semantic control groups passed"


POSITIONS = {name: index for index, name in enumerate(
    ("context", "route", "capture", "lifetime", "provider_effect", "bound", "exit",
     "release", "result_channel", "publication")
)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path)
    args = parser.parse_args()
    protocol = json.loads(Path(__file__).with_name("protocol.json").read_text())
    require(list(protocol["axes"]) == list(POSITIONS), "unexpected protocol axis names")
    verify_sources(protocol)
    with gzip.open(args.raw, "rt", encoding="utf-8") as stream:
        summary = validate(stream, protocol, summarize=True)
    summary["controls"] = semantic_controls()
    summary["mutations"] = mutation_controls(args.raw, protocol)
    print(json.dumps(summary, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
