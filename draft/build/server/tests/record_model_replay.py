"""Measure local state models separately from proofs about ordinary record calls."""

import json
import os
import re
import subprocess
import sys
from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch

import unified_typed_paths as typed


class Meter:
    def __init__(self, client, stats):
        self.client = client
        self.stats = stats
        self.phase = ""
        self.models = None

    def call(self, method, args, **kwargs):
        if method not in ("verify_workspace", "commit_workspace"):
            return self.client.call(method, args, **kwargs)
        label = self.phase + "." + method.split("_")[0]
        assert label not in self.stats
        os.write(2, f"MODEL {label}\n".encode())
        result = self.client.call(method, args, **kwargs)
        os.write(2, b"MODEL end\n")
        s = result["cache_stats"]
        assert s["boogie_batches_started"] == 0
        assert s["certificates"] == {"generated": 0, "replayed": 0}
        assert s["verification_runs"]["certificates_rechecked"] == 0
        assert s.get("projected_input_sat") == {"hits": 2, "misses": 1}, (label, s)
        self.stats[label] = [s["direct_z3_checks_started"], s["verdicts"]["hits"], s["verdicts"]["misses"]]
        if method == "verify_workspace":
            report = result["report"]["report"]
            rows = report["state_compatibility_checks"] + report["state_composition_checks"]
            assert len(rows) == 5 and all(
                r["status"] == "VERIFIED" and "verification_run_reuse" not in r for r in rows
            )
            if self.models is None:
                self.models = rows
            if self.phase == "changed":
                assert len([row for row in rows if row in self.models]) == 3
            else:
                assert rows == self.models
        return result


def run(binary, root, store, damage):
    ids, provider, client, first, prior = typed.author(binary, root, store)
    stats = {}
    state = root / "cold"

    def open_client(c):
        return c.call("open_workspace", {"package_name": "client"})

    with typed.session(binary, state, store) as raw:
        c = Meter(raw, stats)
        for pub, key, checks in [(provider, "forward", first), (client, "wrap", prior)]:
            owner = pub["package_name"]
            c.phase = owner
            restored = c.call("import_package", {"path": str(root / owner / "checkout" / owner)})
            assert restored["version_hash"] == pub["version_hash"]
            ws = c.call("open_workspace", {"package_name": owner})
            assert typed.verify(c, ws, ids, key) == checks
            result = typed.publish(c, ws)
            assert all(result[k] == pub[k] for k in ("version_hash", "imports"))
        models = c.models
    subprocess.run([damage, state], check=True)
    with typed.session(binary, state, store) as raw:
        c = Meter(raw, stats)
        c.models = models
        ws = open_client(c)
        for phase in ("damaged", "warm"):
            c.phase = phase
            assert typed.verify(c, ws, ids, "wrap") == prior
        c.phase = "repin"
        replacement, revised, after = typed.repin(c, ids, prior, client, provider, binary, root, store)
        fresh = dict(
            ids, step=next(r["implementation_hash"] for r in after if r["implementation_hash"] != ids["wrap"])
        )
    for phase, env in [("restart", {}), ("foreign", {"LLMLANG_TEST_STATE_RECEIPT_SCOPE": "other"})]:
        with patch.dict(os.environ, env), typed.session(binary, state, store) as raw:
            c = Meter(raw, stats)
            c.models = models
            c.phase = phase
            ws = open_client(c)
            assert typed.verify(c, ws, fresh, "wrap") == after
            committed = typed.publish(c, ws)
            assert (
                committed["version_hash"] == revised["version_hash"]
                and committed["imports"] == revised["imports"]
            )
    with typed.session(binary, root / "change", store) as raw:
        c = Meter(raw, stats)
        c.models = models
        for phase, pair in [("initial", None), ("changed", (-2, 7))]:
            c.phase = phase
            ws = typed.apply(c, typed.create(c, "pairs"), "defs", list(typed.defs("pairs", pair)))
            changes = ws["identities"].copy()
            ws = typed.apply(c, ws, "step", typed.function(changes, "pairs", "step"))
            changes.update(ws["identities"])
            typed.verify(c, ws, changes)
            if pair:
                assert changes["start"] != ids["start"] and changes["step"] != ids["step"]
                assert all(changes[k] == ids[k] for k in ("cell", "finish", "mapping"))
                typed.publish(c, ws)
    return {
        "provider": provider["version_hash"],
        "client": client["version_hash"],
        "replacement": replacement["version_hash"],
        "wrap": ids["wrap"],
        "stats": stats,
        "models": models,
    }


def traces(filename, stats):
    # Markers isolate workspace RPCs from source publication and repin setup.
    runs = []
    current = None
    wires = {}
    construction = {}
    for line in Path(filename).read_text().splitlines():
        if "MODEL " in line:
            label = line.split("MODEL ")[1].split("\\n")[0]
            if label == "end":
                assert current is not None
                current = None
                continue
            if label == "pairs.verify":
                runs.append({})
            assert current is None and label in stats and label not in runs[-1]
            current = runs[-1][label] = []
        elif current is not None and "(reset)\\n(set-option :produce-models true)" in line:
            script = json.loads(re.search(r'write\(\d+, (".*"), \d+\)', line)[1])
            wire = script.split("\n", 4)[4].split("\n(echo")[0]
            assert wire.endswith("(check-sat)")
            key = sha256(wire.encode()).hexdigest()
            is_model = ":produce-unsat-cores true" in script
            if is_model:
                assert "(declare-const field_" in wire
                wires[key] = wire
            elif label == "warm.verify":
                construction[key] = wire
            current.append((key, is_model))
    assert len(runs) == 2 and runs[0] == runs[1] and current is None and runs[0].keys() == stats.keys()
    results = {}
    for phase, queries in runs[0].items():
        direct, hits, misses = stats[phase]
        assert direct == len(queries)
        models = [k for k, m in queries if m]
        assert len(models) == len(set(models))
        assert hits >= 5 - len(models)
        results[phase] = {
            "direct": direct,
            "distinct_wires": len(set(queries)),
            "other_solves": [key for key, model in queries if not model],
            "model_hits": 5 - len(models),
            "model_solves": models,
            "other_verdict_hits": hits - (5 - len(models)),
            "verdict_misses": misses,
            "certificate_rechecks": 0,
            "input_sat_hits": 2,
            "input_sat_checks": 1,
        }
    return {"requests": results, "model_wires": wires, "warm_construction": construction}


def evidence(filename, measurements):
    text = Path(measurements).read_text()
    data = json.loads(text[text.index("{\n") :])
    reference = (
        Path(__file__).resolve().parents[3] / "reports/implementation-074-typed-result-paths.md"
    ).read_text()
    for field, name in [
        ("provider", "Provider package"),
        ("client", "Consumer package"),
        ("wrap", "Imported caller"),
        ("replacement", "Replacement package"),
    ]:
        assert f"| {name} | `{data[field]}` |" in reference
    result = traces(filename, data.pop("stats"))
    rows = result["requests"]
    baseline = rows["pairs.verify"]["model_solves"]
    assert len(baseline) == 5
    for label in ("initial.verify", "foreign.verify"):
        assert rows[label]["model_solves"] == baseline
    assert rows["damaged.verify"]["model_solves"] == [baseline[i] for i in (0, 2, 3)]
    assert len(rows["changed.verify"]["model_solves"]) == 2
    assert set(rows["changed.verify"]["model_solves"]).isdisjoint(baseline)
    for label, item in rows.items():
        if label not in (
            "initial.verify",
            "foreign.verify",
            "pairs.verify",
            "damaged.verify",
            "changed.verify",
        ):
            assert item["model_hits"] == 5
    before = json.loads(
        (Path(__file__).resolve().parents[3] / "reports/record-model-replay.json").read_text()
    )
    assert all(before[k] == v for k, v in data.items())
    for k in ("model_wires", "warm_construction"):
        assert before[k] == result[k]
    assert rows.keys() == before["requests"].keys()
    for phase, item in rows.items():
        old = before["requests"][phase]
        assert old["direct"] == item["direct"] + 2
        for k in (
            "distinct_wires",
            "model_solves",
            "model_hits",
            "other_verdict_hits",
            "verdict_misses",
            "certificate_rechecks",
        ):
            assert old[k] == item[k], (phase, k)
        # The three prechecks alternate with the independent occurrence goals.
        # Arithmetic and body obligations can appear on either side.
        old_wires = old["other_solves"]
        new_wires = item["other_solves"]
        assert any(
            old_wires[i] == old_wires[i + 2] == old_wires[i + 4]
            and old_wires[: i + 2] + [old_wires[i + 3]] + old_wires[i + 5 :] == new_wires
            for i in range(len(old_wires) - 5)
        ), phase
    # Record only deltas. All unchanged statement bytes and run identities
    # remain in the checked baseline above.
    return {
        phase: {
            "before": before["requests"][phase]["direct"],
            "after": item["direct"],
            "input_wire": item["other_solves"][0],
            "projected_input_sat": {"hits": item["input_sat_hits"], "misses": item["input_sat_checks"]},
            "model_hits": item["model_hits"],
            "certificate_rechecks": item["certificate_rechecks"],
        }
        for phase, item in rows.items()
    }


if __name__ == "__main__":
    if sys.argv[1] == "--trace":
        print(json.dumps(evidence(sys.argv[2], sys.argv[3]), sort_keys=True, indent=2))
        sys.exit(0)
    with TemporaryDirectory() as tmp:
        results = [
            run(Path(sys.argv[1]).resolve(), Path(tmp) / store, store, sys.argv[2])
            for store in ("file", "sqlite")
        ]
        assert results[0] == results[1]
        print(json.dumps(results[0], sort_keys=True, indent=2))
