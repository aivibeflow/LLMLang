"""Independently check selected continuation claims against their pinned source receipts."""

from collections import Counter
from hashlib import sha256
from itertools import product
import json
from pathlib import Path, PurePosixPath
import re
import subprocess

ROOT = Path(__file__).resolve().parents[4]
PIN = "2cbf37d6c45490dec0537d5b76289c5399f8c0df"
_REPORTS = {
    "T33": ("language-design/RT-01/RT-01-T33-NATIVE-TRANSITIONS.md",
            "language-design/RT-01/T33-NATIVE-TRANSITIONS-01/evidence.json"),
    "T51": ("language-design/RT-01/RT-01-T51-JOINT-LEDGER.md",
            "language-design/RT-01/T51-JOINT-LEDGER-01/evidence.json"),
    "ISSUER": ("language-design/RT-04/RT-04-PLATFORM-ISSUER-REPLAY.md",
               "language-design/RT-04/PLATFORM-ISSUER-01/evidence.json"),
    "MIGRATION": ("language-design/RT-01/RT-01-SHIPPED-LENGTH-MIGRATION.md",
                  "language-design/RT-01/SHIPPED-LENGTH-MIGRATION-01/evidence.json"),
    "DSPY": ("language-design/RT-01/RT-01-DSPY-INSTRUCTION-REPLAY.md",
             "language-design/RT-01/DSPY-INSTRUCTION-REPLAY-01/evidence.json"),
    "BUILDS": ("toolchain-and-collaboration/RT-11/RT-11-NATIVE-PACKAGE-REUSE.md",
               "toolchain-and-collaboration/RT-11/NATIVE-PACKAGE-REUSE-01/evidence.json"),
    "LLVM": ("compiler-and-translation/RT-13/RT-13-SHARED-LLVM-MODES.md",
             "compiler-and-translation/RT-13/SHARED-LLVM-MODES-01/evidence.json"),
}


def git(*args):
    """Read exact archived objects rather than mutable workspace files."""
    return subprocess.check_output(("git", "-C", str(ROOT), *args), timeout=30)


def report(key):
    """Bind a reviewed receipt and matching study to exact publication inputs."""
    paper, data = (f"research/{name}" for name in _REPORTS[key])
    blobs = {name: git("rev-parse", f"{PIN}:{name}").decode().strip() for name in (paper, data)}
    paper_text = git("show", f"{PIN}:{paper}").decode()
    machine = json.loads(git("show", f"{PIN}:{data}"))
    return paper_text, machine, blobs, PurePosixPath(data).parent


def checked_sources(entries, base):
    """Recompute the digest of each explicit published source input."""
    for name, expected in entries.items():
        path = name if name.startswith("research/") else base / name
        assert expected == sha256(git("show", f"{PIN}:{path}")).hexdigest(), path
    return len(entries)


def t33(data):
    """Reconcile every status count with the finite graph and the two native faults."""
    counts = data["check"]["response_counts"]
    steps = sum(n for label, n in counts.items() if label.endswith("/1"))
    requests = sum(counts.values())
    assert steps == 24836 and requests == 10152 * 152
    assert data["check"]["checks_per_optimization"] == requests and set(data["artifacts"]) == {"0", "3"}
    fault = data["check"]["first_mutant_differences"]
    assert all(row["actual"] != row["expected"] for row in fault.values())
    assert data["native"]["toolchain_verification"] == "NO_OBLIGATIONS"
    return {"steps": steps, "native_requests": requests * 2, "mutants": data["check"]["mutant_differing_cases"]}


def t51(data):
    """Independently check edge categories, admitted decisions and the stale receipt."""
    frontier = data["sql_and_native_replay"]
    assert sum(frontier.values()) == data["exact_comparison"]["edges"] == 32256
    result = data["lean"]["decision_rows"]
    assert {(a, b, d) for a, b, d, _ in result} == set(product(range(6), range(6), (-4, -3, -2, -1, 1, 2, 3, 4)))
    for a, b, delta, code in result:
        outcome, pair = divmod(code, 36)
        next_a, next_b = divmod(pair, 6)
        assert next_a + next_b == a + b
        transferred = (a - delta, b + delta)
        if min(transferred) < 0:
            assert (outcome, next_a, next_b) == (1, a, b)
        elif max(transferred) > 5:
            assert (outcome, next_a, next_b) == (2, a, b)
        else:
            assert (outcome, next_a, next_b) == (0, *transferred)
    negative = data["negative_controls"]
    assert negative["fault_retains_balance_sum"] and negative["stutter_with_X_ready_and_Y_done"]
    assert negative["first_stale_refused"]["ledger"] == negative["wal_reader_visibility"]["after"][1]
    return {"classes": frontier, "local_decisions": len(result), "typed_subject": data["typed_subject"]["verification"]}


def issuer(data):
    """Count effects after an observable revoke marker independently on each route."""
    markers = {route: {policy: sum("rE" in item for item in cases)
                       for policy, cases in data[route].items()} for route in ("linux", "cortex_m3")}
    assert len(data["cases"]) == 9
    assert all(row == {"possession": 4, "recheck": 2, "serialized": 0} for row in markers.values())
    return markers


def migration(data):
    """Check that the two exact historical application bodies differ only at length calls."""
    before, after = (data["historical_packages"][part] for part in ("before", "after"))
    left, right = before["function"], after["function"]
    assert left["canonicalBody"].count("builtin::len") == 2
    assert {**left, "implHash": right["implHash"],
            "canonicalBody": left["canonicalBody"].replace("builtin::len", "slice::len")} == right
    assert left["implHash"] != right["implHash"] and before["snapshot"] != after["snapshot"]
    refusal = data["toolchain"]["current_before_refused"]["observation"]
    assert refusal["code"] == "MissingImplementation"
    outputs = [route["observation"] for name, route in data["toolchain"].items() if name != "current_before_refused"]
    outputs.extend(output for side in data["language_controls"].values() for output in side.values())
    assert len(outputs) == 8 and all(out == {"exit": 0, "full_exit": 1, "stdout": "Hello, world!\n"} for out in outputs)
    return {"executed_artifacts": len(outputs), "historical_refusal": refusal["code"]}


def dspy(data):
    """Recompute held-out pass and regression outcomes from the individual states."""
    cohort = {}
    for arm in ("original", "optimized"):
        rows = data[arm]["cases"]
        first = {row["case"] for row in rows if row["initial"] == "published"}
        final = first | {row["case"] for row in rows if row["repaired"] == "published"}
        assert set(data["development_cases"]).isdisjoint(row["case"] for row in rows)
        cohort[arm] = first, final
        assert (len(first), len(final)) == (data[arm]["first_pass"], data[arm]["after_repair"])
    assert cohort["original"][1] - cohort["optimized"][1] == {"regression"}
    return {"first_pass": {arm: len(result[0]) for arm, result in cohort.items()},
            "after_retry": {arm: len(result[1]) for arm, result in cohort.items()}, "regression": "regression"}


def builds(data):
    """Verify which paired artifacts actually avoid the native compiler."""
    counts = Counter()
    for pair in data["pairs"]:
        full, reuse = (pair["result"]["rows"][route] for route in ("full", "incremental"))
        assert full["result"] == reuse["result"] and full["compiler_events"] == 3
        if pair["case"] == "unchanged":
            assert reuse["cache_hit"] and reuse["compiler_events"] == 0
        else:
            assert not reuse["cache_hit"] and reuse["compiler_events"] == 3
        counts[pair["case"], reuse["cache_hit"]] += 1
    assert len(counts) == 3 and set(counts.values()) == {7}
    return {f"{case}/{hit}": count for (case, hit), count in counts.items()}


def llvm(data):
    """Check sample cardinality, all checked inputs and negative verdict symmetry."""
    counts = Counter((row["workload"], row["mode"], row["level"]) for row in data["measurements"])
    assert len(counts) == 12 and set(counts.values()) == {30}
    calls = sum(row["checked"] for row in data["measurements"])
    assert calls == 3553920
    assert len(data["controls"]) == 4 and all(fault["exit"] == 6 for fault in data["controls"].values())
    return {"builds": len(data["measurements"]), "checked_calls": calls, "rejected_controls": len(data["controls"])}


def main():
    """Verify the named claim cohort and record classifications without reinterpreting evidence."""
    replays = dict(T33=t33, T51=t51, ISSUER=issuer, MIGRATION=migration, DSPY=dspy, BUILDS=builds, LLVM=llvm)
    results = {}
    for key, validate in replays.items():
        paper, data, blobs, base = report(key)
        assert re.search(r"^# ", paper, flags=re.MULTILINE)
        entries = data.get("sources_sha256", data.get("source_sha256", data.get("inputs", data.get("sources")))) or {}
        if key == "T33":
            entries = {str(base / name): digest for name, digest in entries.items() if name not in ("oracle.py", "evidence.json")}
            sibling = base.parent / "T33-SCHEDULER-QUALIFICATION-01"
            original = data["sources"]
            entries.update({str(sibling / name): original[name] for name in ("oracle.py", "evidence.json")})
        if key == "DSPY":
            entries = {"run.py": data["runner_sha256"],
                       str(base.parent / "XGRAMMAR-SCALAR-REPLAY-01/verify_scalar.py"): data["toolchain_gate_sha256"]}
        if key == "BUILDS":
            entries = {"run.py": data["sources"]["run.py"]}
        results[key] = {"object_ids": blobs, "verified_source_digests": checked_sources(entries, base),
                        "independent_receipt_checks": validate(data)}
    print(json.dumps({"baseline": PIN, "checks": results}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
