"""Measure independent package proof replay on the maintained Linux framing graph."""
import argparse
from collections import Counter
from hashlib import sha256
import json
import os
from pathlib import Path

from verification_maintained_cache import CATALOG, digest, scope, session

PACKAGES = CATALOG.parents[1] / "packages"
FRAMING = "bootstrap_spg_framing"
PROVIDERS = ("builtin", "syscalls", "stdlib")
EXPECTED = {"ordering_trit(result)", "selected_record_writes()"}
INVENTORY = json.loads(CATALOG.read_bytes())["packages"]


def inspect(client, name):
    data = client.call("inspect_spg", {"package_name": name, "include_record_graph": True})
    expected = INVENTORY[name]
    assert (data["version_hash"], data["imports"]) == (expected["version"], expected["imports"])
    tables = data["tables"]
    assert digest(tables["functions"]) == expected["functions"]
    assert digest(sorted({b["implHash"] for b in tables["bindings"].values()})) == expected["bindings"]
    return tables["verification_runs"]


def validate(records, mode):
    imports = records[:4]
    assert [r["package"] for r in imports] == [*PROVIDERS, FRAMING]
    assert [r["direct"] for r in imports] == [0, 0, 10, 0]
    assert [r["certificates"] for r in imports] == [0, 0, 0, 0 if mode == "publish" else 2]
    assert not any(r["batches"] for r in records)
    phases = ["commit"] if mode == "publish" else ["cold", "warm", "commit", "restart"]
    assert [r["phase"] for r in records[4:]] == phases
    package = 2 if mode == "consume" else 0
    for i, row in enumerate(records[4:]):
        stats = row["cache"]
        history = stats["verification_runs"]
        avoided = 52 if i else package
        assert row["direct"] == 52 - avoided
        assert history["lookups"] == {"hits": avoided, "misses": 54 - avoided}
        assert history["solver_checks_avoided"] == avoided
        assert history["local_rows"] == avoided - package
        assert history["package_rows"] == history["package_solver_checks_avoided"] == package
        assert history["certificates_rechecked"] == stats["certificates"]["replayed"] == package
        assert stats["certificates"]["generated"] == (2 if mode == "publish" else 0)
        if row["phase"] != "commit":
            assert row["status"] == "PARTIALLY_VERIFIED"
            for key in ("projection", "checks", "queries"):
                assert row[key] == records[4][key]
        if row["phase"] == "restart":
            assert stats["generation_disk"]["hits"] > 0


def run(binary, root, source, mode, store):
    root.mkdir(parents=True)
    journal = root / "events"
    os.environ["LLMLANG_TIMING_JOURNAL"] = str(journal)
    state = root / "state"
    image = sha256(binary.read_bytes()).hexdigest()
    records = []

    def call(name, phase, operation, args):
        journal.write_text("")
        response = client.call(operation, args)
        events = Counter()
        for line in journal.read_text().splitlines():
            event = json.loads(line)
            if event["category"] == "solver":
                events[event["step"]] += event.get("count", 1)
        direct, batches = events["Z3"], events["Boogie and Z3"]
        row = dict(package=name, phase=phase, direct=direct, batches=batches, server=image, store=store)
        if phase in ("import", "commit"):
            expected = INVENTORY[name]
            assert response["version_hash"] == expected["version"] and response["imports"] == expected["imports"]
            row["version"] = response["version_hash"]
        if phase != "import":
            stats = response["cache_stats"]
            assert direct == stats["direct_z3_checks_started"] and batches == stats["boogie_batches_started"]
            row["cache"] = stats
            if phase != "commit":
                assert response["report"]["ok"]
                report = response["report"]["report"]
                row["status"] = report["status"]
                row["projection"] = digest(response["publication_projection"])
                checks = report["sequence_checks"]
                row["checks"] = digest([{k: c.get(k) for k in (
                    "implementation_hash", "kind", "rule_hash", "history_query_digest", "status")} for c in checks])
                selected = [c for c in checks if c["kind"] == "body_conformance" and c["predicate"] in EXPECTED]
                if name == FRAMING:
                    assert {c["predicate"] for c in selected} == EXPECTED and len(selected) == 2
                    for c in selected:
                        evidence = c.get("verification_run_reuse", {})
                        if mode == "consume":
                            assert not c["solver_check"] and evidence["source"] == "package"
                            assert evidence["certificate_rechecked"] and evidence["solver_check_avoided"]
                            assert archived[evidence["run_id"]]["certificate"] == c["checked_certificate"]
                        elif phase == "cold":
                            assert c["solver_check"] and not evidence
                    row["queries"] = {c["predicate"]: c["history_query_digest"] for c in selected}
        records.append(row)
        print(name, phase, direct, batches, row.get("cache", {}).get("verification_runs", {}), flush=True)
        return response

    with session(binary, state, store) as (client, _):
        for name in (*PROVIDERS, FRAMING):
            path = source if name == FRAMING else PACKAGES / "profiles/linux-framing" / name
            call(name, "import", "import_package", {"path": str(path)})
            runs = inspect(client, name)
            records[-1]["runs"] = len(runs)
            records[-1]["verified"] = sum(r["status"] == "VERIFIED" for r in runs.values())
            records[-1]["certificates"] = sum("certificate" in r for r in runs.values())
            if name == FRAMING:
                archived = runs
        args = scope(client.call("open_workspace", {"package_name": FRAMING}))
        if mode != "publish":
            call(FRAMING, "cold", "verify_workspace", args)
            call(FRAMING, "warm", "verify_workspace", args)
        pub = call(FRAMING, "commit", "commit_workspace", args)
        current = inspect(client, FRAMING)
        assert archived.items() <= current.items()
        if mode == "publish":
            issued = [r for k, r in current.items() if k not in archived and "certificate" in r]
            assert len(issued) == 2 and all(r["status"] == "VERIFIED" for r in issued)
            output = Path(pub["package_path"])
            for f in source.iterdir():
                if f.suffix in (".dump", ".pb") and not f.name.startswith("verification_runs."):
                    assert f.read_bytes() == (output / f.name).read_bytes(), f.name
            (root / "source").write_text(str(output))
    if mode != "publish":
        with session(binary, state, store) as (client, _):
            args = scope(client.call("open_workspace", {"package_name": FRAMING}))
            call(FRAMING, "restart", "verify_workspace", args)
            inspect(client, FRAMING)
    validate(records, mode)
    (root / "observations.json").write_text(json.dumps(records, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("publish", "baseline", "consume"))
    parser.add_argument("server", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("source", type=Path, nargs="?", help="uncertified input required for publish, otherwise defaults to current framing")
    parser.add_argument("--store", choices=("sqlite", "file"), default="sqlite")
    opts = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    if opts.mode == "publish" and not opts.source:
        parser.error("publish requires the original uncertified framing package")
    source = opts.source or PACKAGES / FRAMING
    run(opts.server.resolve(), opts.work.resolve(), source.resolve(), opts.mode, opts.store)
