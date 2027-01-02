"""Compare production proof-cache reuse with independently cold workspace verification."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import platform
import runpy
from statistics import median
from tempfile import TemporaryDirectory
from time import perf_counter_ns

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
SOURCE = ROOT / "research/semantic-representation/RT-06/SERVER-CALL-REPLAY-01/run.py"
FIXTURE = runpy.run_path(str(SOURCE))
BASELINE = "39706dd20ace54c2873c46531eb28201589e5705"
CASES = ("unchanged", "unrelated", "compatible-rebinding", "invalid-rebinding")


def edit(client, workspace, keys, case):
    """Apply the selected change from a single immutable published baseline."""
    if case == "unchanged":
        return workspace
    ops = [{"op": "set_version", "version": "2", "expected_version": "1"}]
    if case == "unrelated":
        ops.append({"op": "put_function", "id": "unused", "signature": "() -> I64",
                    "canonical_body": "{ return 9; }", "provided_contract": keys["bound"]})
    else:
        value = 11 if case == "invalid-rebinding" else 4
        ops.extend([
            {"op": "put_function", "id": "replacement", "signature": "() -> I64",
             "canonical_body": f"{{ return {value}; }}", "provided_contract": keys["bound"]},
            {"op": "bind", "interface": keys["left_api"], "implementation": FIXTURE["local"]("replacement"),
             "expected_implementation": keys["left"]},
        ])
    return FIXTURE["edit"](client, workspace, case, ops)


def projection(result):
    """Record exact obligation subjects, statuses and returned call triples."""
    summary = result["report"]
    proof = summary["report"]
    checks = []
    for row in proof["checks"]:
        fields = ("impl_hash", "provided_contract_hash", "public_contract_hash", "body", "refinement", "domains")
        item = {field: row[field] for field in fields}
        for kind in ("body", "refinement"):
            item[f"{kind}_counterexamples"] = [
                {key: witness[key] for key in ("status", "arguments", "observed_outcome") if key in witness}
                for witness in row.get(f"{kind}_counterexamples", [])
            ]
        checks.append(item)
    return {
        "ok": summary["ok"], "status": proof["status"],
        "calls": sorted((row["caller_impl_hash"], row["callee_impl_hash"], row["required_contract_hash"])
                        for row in proof["calls"]),
        "checks": sorted(checks, key=lambda row: json.dumps(row, sort_keys=True)),
    }


def run_arm(server_path, root, package, keys, case, prime):
    """Measure only verification and retain the initial state used for its cache."""
    with FIXTURE["server"](server_path, root) as client:
        imported = client.call("import_package", {"path": package["package_path"]})
        assert imported["snapshot_id"] == package["snapshot_id"]
        base = client.call("open_workspace", {"snapshot_id": imported["snapshot_id"]})
        if prime:
            baseline = client.call("verify_workspace", FIXTURE["scope"](base))
            assert baseline["report"]["ok"]
        edited = edit(client, base, keys, case)
        start = perf_counter_ns()
        verified = client.call("verify_workspace", FIXTURE["scope"](edited))
        elapsed = perf_counter_ns() - start
        reduced = projection(verified)
        if case != "invalid-rebinding":
            chosen = edited.get("identities", {}).get("replacement", keys["left"])
            expected = {(keys["pinned"], keys["left"], keys["bound"]),
                        (keys["pinned"], keys["right"], keys["bound"]),
                        (keys["selected"], chosen, keys["bound"]),
                        (keys["selected"], keys["right"], keys["bound"])}
            assert reduced["ok"] and set(reduced["calls"]) == expected, (case, reduced)
        else:
            assert not reduced["ok"] and reduced["status"] == "REJECTED", (case, reduced)
            assert any(witness["status"] == "confirmed-source" and witness["observed_outcome"]["value"] == 11
                       for row in reduced["checks"] for witness in row["body_counterexamples"]), reduced
            rejected = client.call("commit_workspace", FIXTURE["scope"](edited), succeeds=False)
            assert rejected["code"] == "VerificationFailed", rejected
        return {"verification_ns": elapsed, "cache_stats": verified["cache_stats"], "outcome": reduced,
                "reported_affected_functions": sorted(edited.get("affected_functions", []))}


def compare(server_path, scratch, repetitions):
    """Use paired production daemons with no prior edit work in either arm."""
    with FIXTURE["server"](server_path, scratch / "baseline") as client:
        work, keys = FIXTURE["apply_first"](client)
        package, _ = FIXTURE["snapshot"](client, work, keys, "baseline")
    FIXTURE["shutdown_suite_daemons"]()
    records = []
    for trial in range(repetitions):
        for index, case in enumerate(CASES):
            arms = ("baseline-primed", "fresh") if (trial + index) % 2 else ("fresh", "baseline-primed")
            observations = {}
            for arm in arms:
                try:
                    observations[arm] = run_arm(server_path, scratch / f"{trial}-{case}-{arm}", package, keys,
                                                case, arm == "baseline-primed")
                finally:
                    FIXTURE["shutdown_suite_daemons"]()
            base, fresh = observations["baseline-primed"], observations["fresh"]
            assert base["outcome"] == fresh["outcome"], (case, observations)
            assert base["reported_affected_functions"] == fresh["reported_affected_functions"]
            assert fresh["cache_stats"]["verdicts"]["hits"] == 0
            assert base["cache_stats"]["verdicts"]["hits"] > 0
            records.append({"trial": trial, "edit": case, "order": arms, "arms": observations})
    summaries = {case: {
        arm: {
            "median_verification_ns": median(row["arms"][arm]["verification_ns"]
                                             for row in records if row["edit"] == case),
            "verdict_hits": [row["arms"][arm]["cache_stats"]["verdicts"]["hits"]
                             for row in records if row["edit"] == case],
            "verdict_misses": [row["arms"][arm]["cache_stats"]["verdicts"]["misses"]
                               for row in records if row["edit"] == case],
        } for arm in ("fresh", "baseline-primed")
    } for case in CASES}
    return records, summaries


def main():
    """Run the paired replay and record timing and exact effect observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda path: Path(path).resolve(strict=True))
    parser.add_argument("--repetitions", type=int, default=7)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-invalidation-benchmark-") as directory:
        try:
            rows, summaries = compare(args.server, Path(directory), args.repetitions)
        finally:
            FIXTURE["shutdown_suite_daemons"]()
    print(json.dumps({
        "baseline": BASELINE, "python": platform.python_version(), "kernel": platform.release(),
        "server_sha256": sha256(args.server.read_bytes()).hexdigest(),
        "fixture_sha256": sha256(SOURCE.read_bytes()).hexdigest(),
        "runner_sha256": sha256(Path(__file__).read_bytes()).hexdigest(),
        "records": rows, "summary": summaries,
    }, indent=2))


if __name__ == "__main__":
    main()
