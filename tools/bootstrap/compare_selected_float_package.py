"""Audit individual unscoped server replies. Never combine partial run sets."""
import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path

from check_selected_float_package import DEFERRED, REPORTS, lib, read


def digest(rows):
    return sha256(json.dumps(rows, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def audit(batch, obligations, toolchain):
    rows = batch["rows"]
    runs = {r["obligationHash"]: r for r in batch["runs"]}
    assert len(rows) == 362 and len(runs) == len(batch["runs"]) == 388
    assert runs.keys() == obligations.keys()
    assert all(r["toolchainDigest"] == toolchain for r in runs.values())
    assert all(r.get("diagnostic") != DEFERRED for r in rows)
    verified = {}
    for row in rows:
        if row["status"] != "VERIFIED":
            assert not row.get("reused")
            continue
        assert not row.get("primitive_assumptions")
        for key, contract in row.get("direct_summaries", {}).items():
            assert verified[key] == contract
        if row["kind"] == "body_conformance":
            verified[row["implementation_hash"]] = row["provided_contract_hash"]
    checks = Counter(r["status"] for r in rows)
    states = Counter(r["status"] for r in runs.values())
    failures = [r for r in rows if r["status"] != "VERIFIED"]
    result = dict(wall_s=batch["wall"], status=batch["status"], obligations=states,
                  floating=checks, reused_jobs=sum(bool(r.get("reused")) for r in rows),
                  cache=batch["cache"], run_set=digest(runs), diagnostics=Counter(
                      r.get("diagnostic", "") for r in failures),
                  failed_rules=[{k: r[k] for k in ("implementation_hash", "contract_hash", "rule_hash")}
                                for r in failures if r.get("rule_hash")])
    if batch["status"] == "VERIFIED":
        assert states == {"VERIFIED": 388} and checks == {"VERIFIED": 362}
        result["checks_digest"] = digest([{k: v for k, v in r.items() if k != "reused"} for r in rows])
    else:
        assert states["VERIFIED"] < 388
    return result


def compare(directory):
    prior = read(REPORTS / "implementation-080-selected-float.json")
    roots = read(REPORTS / "implementation-080-selected-roots.json")
    obligations = read(directory / "file/obligations.json")
    assert obligations.keys() == set(prior["verified"]) | set(prior["unproved"])
    assert all(obligations[k] == v for g in roots["roots"].values() for k, v in g["obligations"].items())
    report = dict(version=lib.VERSION, toolchain=roots["toolchain"], obligations_digest=digest(obligations))
    completed = {}
    for store in ("file", "sqlite"):
        out = directory / store
        assert read(out / "obligations.json") == obligations
        data = report[store] = dict(controls=read(directory / "test" / store / "summary.json"), attempts=[])
        control = data["controls"]
        assert control["image"]["toolchains"] != control["clean"]["toolchains"]
        assert control["restored"]["toolchains"] == control["clean"]["toolchains"]
        assert control["seed"]["verdicts"]["hits"] == 0
        assert control["damaged"]["verdicts"] == {"hits": 21, "misses": 1}
        attempts = sorted(out.glob("verify*.json"))
        for path in attempts:
            batch = read(path)
            data["attempts"].append(audit(batch, obligations, roots["toolchain"]))
        if data["attempts"][-1]["status"] == "VERIFIED":
            completed[store] = batch["rows"]
            data["verified_run_ids"] = {r["obligationHash"]: r["runId"] for r in batch["runs"]}
            commit = read(out / "commit.json")
            lib.check_publication(commit["reply"])
            revision = read(out / "ws.json")["revision"]
            assert commit["reply"]["revision"] == revision
            data["commit"] = dict(wall_s=commit["wall"], cache=commit["reply"]["cache_stats"], revision=revision)
            data["restart"] = audit(read(out / "restart.json"), obligations, roots["toolchain"])
            assert data["restart"]["status"] == "VERIFIED"
            assert data["restart"]["checks_digest"] == data["attempts"][-1]["checks_digest"]
        else:
            data["pending"] = sorted(r["obligationHash"] for r in batch["runs"] if r["status"] != "VERIFIED")
    if len(completed) == 2:
        differences = report["different_derivations"] = []
        for left, right in zip(completed["file"], completed["sqlite"], strict=True):
            fields = {k for k in left.keys() | right.keys() if k != "reused" and left.get(k) != right.get(k)}
            if fields:
                assert fields <= {"direct_summaries", "summarized_bodies"}
                differences.append(dict(file=left, sqlite=right))
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    args.output.write_text(json.dumps(compare(args.directory), sort_keys=True, indent=2) + "\n")
