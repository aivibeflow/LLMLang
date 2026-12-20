"""Audit context sufficiency and task binding against immutable project source lines."""

from dataclasses import replace
from hashlib import sha256
import json
from pathlib import Path
import platform
import runpy
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
ASSEMBLER = HERE.parent / "KNOWLEDGE-CONTEXT-01/run.py"
COMPLETION = HERE.parent / "TASK-CONTEXT-COMPLETION-01/run.py"
KNOWLEDGE = runpy.run_path(str(ASSEMBLER))
TASK = runpy.run_path(str(COMPLETION))
Entry = KNOWLEDGE["Entry"]
Scope = KNOWLEDGE["Scope"]


def git(*args):
    """Read an exact repository object without depending on the working tree."""
    return subprocess.check_output(["git", *args], cwd=ROOT)


def fact(revision, role, source, snapshot):
    """Resolve one independently listed fact and retain its exact Git provenance."""
    path, anchor = source
    key = f"{revision}:{path}"
    raw = git("show", key)
    matches = [(number, line) for number, line in enumerate(raw.decode().splitlines(), 1)
               if line.startswith(anchor)]
    assert len(matches) == 1, (source, matches)
    (number, content), = matches
    blob = git("rev-parse", key).decode().strip()
    record = Entry(role, f"{key}#L{number}", snapshot, content, 50 if role == "note" else 10)
    return record, {"blob": blob, "blob_sha256": sha256(raw).hexdigest(), "reference": record.reference()}


def score(desired, bindings):
    """Count relevant, stale or irrelevant and missing bound facts."""
    expected = {(role, ref["source"], ref["sha256"]) for role, ref in desired.items()}
    actual = {(role, ref["source"], ref["sha256"]) for role, ref in bindings}
    return {"true_positive": len(expected & actual), "false_positive": len(actual - expected),
            "false_negative": len(expected - actual)}


def completion(task_id, revision_number, git_revision, manifest, previous=None):
    """Bind mocked obligation receipts to the real Git baseline and exact context identity."""
    binding = TASK["Binding"](task_id=task_id, task_revision=revision_number, baseline=git_revision,
                              knowledge_manifest=manifest["manifest_sha256"], candidate="reviewed-fixture")
    scope = TASK["TaskState"](binding=binding, live_baseline=git_revision)
    reports = tuple(TASK["Observation"](binding, role, issuer, "pass")
                    for role, issuer in TASK["AUTHORITY"].items())
    check = TASK["exact_completion"]
    results = {
        "exact": check(scope, reports)[0],
        "missing_receipt": check(scope, reports[:-1])[0],
        "cancelled": check(replace(scope, active=False), reports)[0],
    }
    if previous:
        results["previous_revision_receipts"] = check(scope, previous)[0]
    assert results == {"exact": "ready", "missing_receipt": "unsatisfied", "cancelled": "inactive",
                       **({"previous_revision_receipts": "unsatisfied"} if previous else {})}
    return results, reports


def evaluate(task, revision, older, sources, revision_number, previous):
    """Compare full, budgeted and incomplete contexts for one independent roster."""
    resolved = {role: fact(revision, role, sources[role], "snap-7") for role in ("contract", "test", "note")}
    records = {role: row for role, (row, _) in resolved.items()}
    provenance = {role: pin for role, (_, pin) in resolved.items()}
    stale_source = sources.get("legacy_test", sources["test"]) if revision_number == 1 else sources["test"]
    stale, stale_pin = fact(older, "test", stale_source, "older-snapshot")
    contract, test, note = (records[role] for role in ("contract", "test", "note"))
    unrelated = Entry("unrelated", "fixture:unrelated", "snap-7", "Unrelated work item", 100)
    allowed = {row.source for row in (*records.values(), stale)}
    scopes = {
        "full": Scope("current-full", frozenset(allowed)),
        "limited": Scope("current-limited", frozenset(allowed - {test.source})),
    }
    full = contract.cost + test.cost + note.cost
    mandatory = contract.cost + test.cost
    expected_required = {role: provenance[role]["reference"] for role in ("contract", "test")}
    expected_full = {role: pin["reference"] for role, pin in provenance.items()}
    cases = {
        "full": ((*records.values(), unrelated), scopes["full"], full, "ready"),
        "bounded": ((*records.values(), unrelated), scopes["full"], mandatory, "ready"),
        "too_small": ((*records.values(),), scopes["full"], mandatory - 1, "required-over-budget"),
        "missing": ((contract, note), scopes["full"], full, "unavailable"),
        "stale_replacement": ((contract, note, stale), scopes["full"], full, "unavailable"),
        "mixed_fresh_and_stale": ((*records.values(), stale), scopes["full"], full, "ready"),
        "required_denied": ((*records.values(),), scopes["limited"], full, "unavailable"),
    }
    output = {}
    for name, (entries, scope, budget, expected_status) in cases.items():
        exact = KNOWLEDGE["exact"](entries, scope, budget, expected_required, {"note"})
        assert exact["status"] == expected_status, (name, exact)
        rank = KNOWLEDGE["ranked"](entries, scope, budget)
        selected = exact.get("manifest", {}).get("bindings", {})
        desired = expected_required if name == "bounded" else expected_full
        ranked_bindings = [(entry.role, entry.reference()) for entry in rank]
        counts = {"exact": score(desired, selected.items()), "ranked": score(desired, ranked_bindings)}
        output[name] = {
            "budget_bytes": budget, "status": exact["status"], "exact_bindings": selected,
            "ranked_bindings": ranked_bindings, "fact_counts": counts,
        }
        if name == "full":
            complete, reports = completion(task, revision_number, revision, exact, previous)
            output[name]["completion"] = complete
            original = exact
        elif name == "bounded":
            complete, _ = completion(task, revision_number, revision, exact, reports)
            output[name]["completion"] = complete
            assert exact["manifest_sha256"] != original["manifest_sha256"]
        elif name in ("too_small", "missing", "stale_replacement", "required_denied"):
            recovered = KNOWLEDGE["exact"]((*records.values(),), scope, full, expected_required, {"note"})
            output[name]["retry"] = recovered["status"]
            assert recovered["status"] == ("unavailable" if name == "required_denied" else "ready")
    return {"sources": provenance, "stale_test": stale_pin, "cases": output}, reports


def main():
    """Run all pinned task revisions and emit a deterministic evidence ledger."""
    config = json.loads((HERE / "tasks.json").read_text())
    revisions = config["snapshots"]
    observed = {}
    for name, sources in config["tasks"].items():
        previous = None
        observed[name] = {}
        for index, revision in enumerate(revisions):
            if index == 0:
                older = git("rev-parse", revision + "^").decode().strip()
            else:
                older = revisions[index - 1]
            ledger, previous = evaluate(name, revision, older, sources, index + 1, previous)
            observed[name][revision] = ledger
    pins = {str(path.relative_to(ROOT)): sha256(path.read_bytes()).hexdigest()
            for path in (ASSEMBLER, COMPLETION, HERE / "tasks.json", Path(__file__).resolve())}
    print(json.dumps({"python": platform.python_version(), "source_sha256": pins, "tasks": observed}, indent=2))


if __name__ == "__main__":
    main()
