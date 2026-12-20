"""Independently recompute exact ref, workspace, authority and elapsed outcomes."""

import argparse
from collections import Counter
import gzip
from hashlib import sha256
from html import escape
import itertools
import json
from pathlib import Path
from statistics import median

HERE = Path(__file__).resolve().parent
ROUTES = ("http", "mcp-stdio")
STORES = ("json", "sqlite")
STRATEGIES = ("branch", "branch_and_receipt")
CASES = ("ordinary", "interrupted", "stale", "interrupted_then_advanced")
CUTS = ("interrupted", "interrupted_then_advanced")
BRANCH, RECEIPT = "refs/heads/main", "refs/llmlang/receipts/provider43"


def load(path):
    """Read archive bytes with the same JSON interpretation in compressed and plain routes."""
    contents = path.read_bytes()
    return json.loads(gzip.decompress(contents) if path.suffix == ".gz" else contents)


def projected(data, phase, bodies):
    """Check source and exact dependency roles for both actual tracked package inputs."""
    assert set(data) == {"dependency", "consumer"}
    snapshots = {}
    version = "1.0.0" if phase == "old" else "2.0.0"
    for name, row in data.items():
        git, spg = row["git_source"], row["spg"]
        assert git["helper"] == spg["helper"] == bodies[f"{name}_{phase}"]["canonicalBody"]
        assert git["main"] == spg["main"]
        assert git["dependencies"] == spg["manifest"]["dependencies"] == ({"dependency": version} if name == "consumer" else {})
        assert spg["version"] == version
        snapshots[name] = git["snapshot"]
    return snapshots


def check(cell, fixture, bodies):
    """Recover the complete per-cell expected outcome from the prescribed phase and strategy."""
    scenario, strategy = cell["case"], cell["strategy"]
    old, fresh, competitor = (fixture[key] for key in ("exact_old", "exact_fresh", "competing_commit"))
    parent, target = old["head"], fresh["head"]
    cut = scenario in CUTS
    staled = scenario == "stale"
    moved = scenario == "interrupted_then_advanced"
    receipt = strategy == "branch_and_receipt" and not staled
    expected = (not staled and not moved) or (moved and receipt)
    actual_head = competitor if staled or moved else target
    phase = "old" if actual_head == competitor else "fresh"
    assert cell["three_distinct_processes"] and cell["daemon_stop"] == (-9 if cut else "clean-stop")
    assert cell["refs_initial"][BRANCH] == (competitor if staled else parent)
    assert RECEIPT not in cell["refs_initial"]
    refs_after = dict(cell["refs_initial"])
    if not staled:
        refs_after[BRANCH] = target
    if receipt:
        refs_after[RECEIPT] = target
    assert cell["refs_after_action"] == refs_after and cell["refs_final"] == refs_after | {BRANCH: actual_head}
    action, lookup = (cell[key] for key in ("action", "lookup"))
    if cut:
        assert action["exit"] == 74 and action["reply_bytes"] == 0 and action["reply"] is None
    else:
        assert action["exit"] == 0 and action["reply_bytes"] > 0
        assert action["reply"] == {"disposition": "refused" if staled else "published",
                                   "commit": None if staled else target,
                                   "git_exit": 128 if staled else 0}
    assert lookup["exit"] == 0 and lookup["reply_bytes"] > 0
    assert lookup["reply"] == ({"disposition": "recovered", "commit": target} if expected
                               else {"disposition": "unresolved", "commit": None})
    assert cell["initial_tree"] == {"head": parent, "tree": old["tree"], "files": 94}
    assert cell["actual_final_tree"] == {"head": actual_head, "tree": (old if phase == "old" else fresh)["tree"], "files": 94}
    assert cell["separate_receipt_checkout"] == (moved and receipt)

    auth = cell["authority"]
    assert set(auth) == {"initial", "restarted", "clean"}
    assert all(set(stage) == {"missing", "unaccepted"} for stage in auth.values())
    assert all(item["status"] == 401 and item["elapsed_ns"] > 0 for stage in auth.values() for item in stage.values())
    catalog = cell["catalog"]
    assert catalog["initial"]["content_sha256"] == catalog["restart"]["content_sha256"]
    assert all(not row["pending_record"] and row["file_mode"] == "0600" for row in catalog.values())
    assert [(catalog[k]["snapshots"], catalog[k]["workspaces"]) for k in ("initial", "restart", "final", "clean")] == [
        (2, 2), (2, 2), (4 if expected else 2, 2), (4 if moved and receipt else 2, 0)]
    semantic = cell["semantics"]
    before = projected(semantic["old"], "old", bodies)
    current = projected(semantic["current"], phase, bodies)
    if phase == "old":
        assert before == current
    else:
        assert set(before.values()).isdisjoint(current.values())
    if expected:
        selected = projected(semantic["selected_target"], "fresh", bodies)
        assert set(selected.values()).isdisjoint(before.values())
        if phase == "fresh":
            assert selected == current
    else:
        assert semantic["selected_target"] is None
    assert semantic["clean_workspace_absent"] == "MissingReference"
    assert semantic["stale"] == {"code": "StaleRevision", "message": "current revision is 1"}
    edited, sibling = (semantic["workspaces"][role] for role in ("edited", "sibling"))
    assert (edited["revision"], sibling["revision"]) == (1, 0)
    assert edited["base"] == sibling["base"] == before["consumer"]
    assert edited["spg"]["helper"] == bodies["local_edit"]["canonicalBody"]
    assert sibling["spg"]["helper"] == bodies["consumer_old"]["canonicalBody"]
    assert all(row["spg"]["manifest"]["dependencies"] == {"dependency": "1.0.0"} for row in (edited, sibling))
    elapsed = cell["timings"] | {"git_action_ns": action["elapsed_ns"], "git_lookup_ns": lookup["elapsed_ns"]}
    assert min(elapsed.values()) > 0
    return elapsed


def describe(samples):
    """Preserve all observations by count, with descriptive median and extrema."""
    return {"n": len(samples), "median_ns": median(samples), "min_ns": min(samples), "max_ns": max(samples)}


def summarize(raw, bodies):
    """Validate complete crossed coverage then recompute exact effect and cost comparisons."""
    counted, samples, comparison = Counter(), {}, {}
    for number, fixture in raw["fixtures"].items():
        cases = fixture["cells"]
        assert len(cases) == 32
        patterns = set()
        common = {}
        for cell in cases:
            elapsed = check(cell, fixture, bodies[number])
            scenario, route, store, strategy = (cell[key] for key in ("case", "route", "store", "strategy"))
            patterns.add((scenario, route, store, strategy))
            key = f"{scenario}/{strategy}"
            evidence = cell["semantics"]
            if key in common:
                assert common[key] == evidence
            common[key] = evidence
            counted["cells"] += 1
            counted["http_401"] += 6
            counted["authorized_stale_revision"] += 1
            counted["ordinary_git_success"] += int(scenario == "ordinary")
            counted["stale_git_predecessor"] += int(scenario == "stale")
            counted["exit74_no_reply"] += int(scenario in CUTS)
            counted["native_daemon_sigkill"] += int(cell["daemon_stop"] == -9)
            counted[cell["lookup"]["reply"]["disposition"]] += 1
            counted["separate_exact_target_import"] += int(cell["separate_receipt_checkout"])
            counted[f"{scenario}/{strategy}/{cell['lookup']['reply']['disposition']}"] += 1
            samples[(number, scenario, route, store, strategy)] = elapsed
        assert patterns == set(itertools.product(CASES, ROUTES, STORES, STRATEGIES))
    assert set(raw["fixtures"]) == {"37", "91"} and counted["cells"] == 64

    for scenario in CASES:
        comparison[scenario] = {}
        for strategy in STRATEGIES:
            groups = [values for key, values in samples.items() if key[1] == scenario and key[4] == strategy]
            names = groups[0].keys()
            assert len(groups) == 8 and all(group.keys() == names for group in groups)
            comparison[scenario][strategy] = {name: describe([group[name] for group in groups]) for name in sorted(names)}
        paired_spans = ("git_action_ns", "git_lookup_ns", "restart_ready_ns", "retained_workspace_read_ns", "current_import_ns")
        paired = [(samples[(number, scenario, route, store, STRATEGIES[0])],
                   samples[(number, scenario, route, store, STRATEGIES[1])])
                  for number, route, store in itertools.product(("37", "91"), ROUTES, STORES)]
        comparison[scenario]["receipt_minus_branch"] = {
            name: describe([right[name] - left[name] for left, right in paired]) for name in paired_spans}
    critical = {}
    for route, store in itertools.product(ROUTES, STORES):
        critical[f"{route}/{store}"] = [({strategy: samples[(number, "interrupted_then_advanced", route, store, strategy)]
                                         for strategy in STRATEGIES}) for number in ("37", "91")]
    by_backend = {}
    for scenario, strategy in itertools.product(CASES, STRATEGIES):
        rows = [(samples[(number, scenario, route, "json", strategy)],
                 samples[(number, scenario, route, "sqlite", strategy)])
                for number, route in itertools.product(("37", "91"), ROUTES)]
        by_backend[f"{scenario}/{strategy}"] = {}
        for metric in ("restart_ready_ns", "retained_workspace_read_ns", "current_import_ns"):
            by_backend[f"{scenario}/{strategy}"][metric] = {
                "json": describe([left[metric] for left, _ in rows]),
                "sqlite": describe([right[metric] for _, right in rows]),
                "sqlite_minus_json": describe([right[metric] - left[metric] for left, right in rows])}
    return {"observations": counted, "by_scenario_and_strategy": comparison,
            "matched_backend_costs": by_backend, "moved_head_pairs": critical}


def plot(result):
    """Draw critical matched recovery observations with case outcomes clearly labeled."""
    groups = result["moved_head_pairs"]
    panels = (("git_lookup_ns", "Fresh Git lookup elapsed"),
              ("restart_ready_ns", "Native daemon restart elapsed"))
    svg = ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 960 344" role="img" aria-labelledby="t d">',
           '<title id="t">RT-19 recovery with a moved Git branch</title>',
           '<desc id="d">Paired milliseconds for branch-only unresolved lookup and branch-plus-receipt exact recovery; JSON and SQLite with both client routes.</desc>',
           '<rect width="960" height="344" fill="white"/>',
           '<g font-family="sans-serif" font-size="14" fill="#183446">',
           '<text x="26" y="26">Two source fixtures per row. Circle: branch only. Square: branch and receipt.</text>']
    for panel, (metric, label) in enumerate(panels):
        x0 = 158 if panel == 0 else 573
        all_times = [row[strategy][metric] / 1e6 for rows in groups.values() for row in rows for strategy in STRATEGIES]
        upper = (int(max(all_times) / 20) + 1) * 20
        svg.append(f'<text x="{x0}" y="58" font-weight="bold">{label} (ms)</text>')
        for tick in range(5):
            x = x0 + 360 * tick / 4
            svg.append(f'<path d="M{x} 85v196" stroke="#b7c7d2"/><text x="{x}" y="302" text-anchor="middle">{upper * tick // 4}</text>')
        for index, (group, results) in enumerate(groups.items()):
            h = 103 + 47 * index
            if panel == 0:
                svg.append(f'<text x="22" y="{h + 5}">{escape(group)}</text>')
            for row, offset in zip(results, (-5, 5), strict=True):
                left, right = [x0 + 360 * row[strategy][metric] / 1e6 / upper for strategy in STRATEGIES]
                y = h + offset
                svg.append(f'<path d="M{left:.2f} {y}H{right:.2f}" stroke="#617889"/>')
                svg.append(f'<circle cx="{left:.2f}" cy="{y}" r="4" fill="#187299"><title>{row[STRATEGIES[0]][metric] / 1e6:.3f} ms</title></circle>')
                svg.append(f'<rect x="{right - 4:.2f}" y="{y - 4}" width="8" height="8" fill="#aa4928"><title>{row[STRATEGIES[1]][metric] / 1e6:.3f} ms</title></rect>')
    return "\n".join(svg + ["</g></svg>", ""])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("ledger", nargs="?", type=Path, default=HERE / "replay-37.json.gz")
    parser.add_argument("--bodies", type=Path, default=HERE.parent / "TRACKED-IMPORT-RESTART-01/bodies.json")
    parser.add_argument("--svg", type=Path)
    args = parser.parse_args()
    raw = load(args.ledger)
    assert sha256(args.bodies.read_bytes()).hexdigest() == raw["pins"][
        "research/toolchain-and-collaboration/RT-19/TRACKED-IMPORT-RESTART-01/bodies.json"]
    result = summarize(raw, load(args.bodies))
    if args.svg:
        args.svg.write_text(plot(result))
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
