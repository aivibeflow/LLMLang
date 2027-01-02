"""Enumerate the preregistered typed settlement model as ordered JSON Lines."""

import itertools
import json
from pathlib import Path


WAIT = {"coroutine_switch", "coroutine_wait"}
BLOCK = {"thread_block"}
FULL = WAIT | BLOCK | {"kernel_entry", "thread_switch"}
BOUNDS = {"none": set(), "task-wait": WAIT, "all": FULL}


def preflight(case, caller_known):
    context = case["context"]
    route = case["route"]
    capture = case["capture"]
    offloaded = route == "cooperative-offload"
    if context == "os-thread" and (offloaded or case["exit"].endswith("-cancel")):
        return "outside-fixture", "thread-outside-cooperative-fixture"
    if route == "suspending-inline" and context != "stackful":
        return "conflict", "stackful-call-required"
    if not capture.startswith("owned-") and case["lifetime"] != "through-settlement":
        return "conflict", "loan-expires"
    if offloaded and capture in {"owned-affine", "shared-nonsync", "exclusive-nonsend"}:
        return "conflict", "transfer-property-missing"
    if context != "os-thread" and caller_known & BLOCK:
        return "conflict", "inline-thread-block"
    if caller_known - BOUNDS[case["bound"]]:
        return "conflict", "caller-bound-exceeded"
    if case["provider_effect"] == "unknown":
        return "unavailable", "provider-effect-unknown"
    return None


def model(case):
    route = case["route"]
    offloaded = route == "cooperative-offload"
    effects = BLOCK if case["provider_effect"] == "thread-block" else set()
    known = set() if route == "sync-inline" else set(WAIT)
    if not offloaded:
        known.update(effects)
    unresolved_effect = case["provider_effect"] == "unknown"
    row = {
        "caller_known": sorted(known),
        "caller_effects": None if unresolved_effect and not offloaded else sorted(known),
        "helper_effects": sorted(effects) if offloaded else [],
        "events": [],
        "terminal": None,
        "owner": "not-executed",
    }
    if unresolved_effect and offloaded:
        row["helper_effects"] = None
    rejection = preflight(case, known)
    if rejection:
        row["status"], row["reason"] = rejection
        return row

    events = row["events"]
    exit_kind = case["exit"]
    body_cancel = exit_kind == "body-cancel"
    cleanup_cancel = exit_kind == "cleanup-cancel"
    if body_cancel:
        selected = "Cancelled"
    elif exit_kind == "domain-error":
        selected = "Completed(domain-error)"
    else:
        selected = "Completed(normal)"
    events.append(f"select:{selected}")

    def request_cancellation():
        events.append("cancel-request")
        if case["publication"] == "on-cancel-request":
            events.append(f"publish:{selected}")
            row["terminal"] = selected

    if body_cancel:
        request_cancellation()
    events.append(f"dispatch:{route}")
    if cleanup_cancel:
        request_cancellation()
    release = case["release"]
    events.append(f"release:{release}")

    if release.endswith("-consumes"):
        row.update(owner="consumed", status="model-admitted", reason="settled")
        events.append("settle:consumed")
    elif release == "error-unknown":
        row.update(owner="quarantined", status="unavailable", reason="release-disposition-unknown")
        events.append("quarantine:owner")
    elif case["result_channel"] == "typed-owner" and not body_cancel and row["terminal"] is None:
        row.update(owner="result", status="model-admitted", reason="settled")
        events.append("forward:owner")
    else:
        row.update(owner="cleanup", status="conflict", reason="retained-owner-unrouted")
        events.append("retain:owner")

    if row["terminal"] is not None:
        row.update(status="conflict", reason="premature-publication")
    elif row["status"] == "model-admitted":
        row["terminal"] = selected
        events.append(f"publish:{selected}")
    return row


def main():
    protocol = json.loads(Path(__file__).with_name("protocol.json").read_text())
    axes = protocol["axes"]
    print(json.dumps({
        "experiment": protocol["experiment"],
        "baseline": protocol["baseline"],
        "axes": axes,
    }, separators=(",", ":")))
    for coordinate in itertools.product(*axes.values()):
        payload = model(dict(zip(axes, coordinate, strict=True)))
        print(json.dumps({"coordinate": coordinate, **payload}, separators=(",", ":")))


if __name__ == "__main__":
    main()
