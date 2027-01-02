"""Audit exact RT-20 caller-migration receipts with independent finite rules."""

from collections import Counter
import csv
from functools import cache
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess
from urllib.parse import quote

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "preregister.json").read_text())
PIN = PROTOCOL["baseline"]
ROOT = "research/toolchain-and-collaboration/RT-20"
BASE_URL = "https://github.com/aivibeflow/LLMLang/blob"

BOUND = "BOUND-RECEIVER-EFFECT-MIGRATION-01"
STATE = "PROJECTED-STATE-CALLER-MIGRATION-01"
DEMAND = "ON-DEMAND-EFFECT-RECOVERY-01"
COMMIT = "ORDINARY-CALLER-REVISION-COMMIT-01"
GUARDED = "GUARDED-CALLER-SPLIT-01"
PROPAGATION = "NATIVE-PROPAGATION-01"
SAMPLES = (37, 91)


def git(*args, payload=None):
    return subprocess.run(["git", *args], input=payload, capture_output=True, check=True).stdout


@cache
def blob(path, revision=PIN):
    return git("show", f"{revision}:{path}")


@cache
def source(path, revision=PIN):
    data = blob(path, revision)
    identity = git("rev-parse", f"{revision}:{path}").decode().strip()
    assert identity == git("hash-object", "--stdin", payload=data).decode().strip()
    return {"path": path, "revision": revision, "blob": identity, "sha256": sha256(data).hexdigest(),
            "url": f"{BASE_URL}/{revision}/{quote(path)}"}


def read(folder, file):
    return json.loads(blob(f"{ROOT}/{folder}/{file}"))


def body(folder, name):
    return read(folder, "bodies.json")[name]["canonicalBody"]


def one(pattern, text):
    result, = re.findall(pattern, text)
    return result


def selected_edge(row):
    edge = row["selected_obligation"]
    assert edge["kind"] == "call_compatibility"
    assert edge["callerImplHash"] == row["exact_caller"]
    assert edge["callerRequiredContractHash"] == row["required"]
    assert edge["calleeImplHash"] in row["resolved_resource_outgoing"]
    assert row["call_run_statuses"] == []
    return [edge[key] for key in ("callerImplHash", "calleeImplHash", "callerRequiredContractHash",
                                  "obligationHash", "verificationContextHash")]


def literal_bound_values():
    reading = int(one(r"value: (\d+)i64", body(BOUND, "bound_observation")))
    hosted = int(one(r"move \|\| (\d+)i64", body(BOUND, "join_worker")))
    sibling = int(one(r"(\d+)i64", body(BOUND, "sibling")))
    return reading, hosted, sibling


def bound():
    reading, hosted, sibling = literal_bound_values()
    entry = body(BOUND, "entrypoint")
    assert f"pair.second == {sibling}i64" in entry
    run_outputs = []
    for seed in SAMPLES:
        raw = read(BOUND, f"replay-{seed}.json")
        accepted = raw["accepted"]
        assert [row["native"]["exit_code"] for row in accepted] == [reading, hosted]
        assert [row["selected_call"]["exact_provider_version"] for row in accepted] == ["1", "2"]
        identities = [selected_edge(row["selected_call"]) for row in accepted]
        assert all(row["provider"]["callee"] == edge[1] for row, edge in zip(accepted, identities, strict=True))
        assert identities[0][2] == identities[1][2]
        assert all(identities[0][i] != identities[1][i] for i in (0, 1, 3, 4))
        assert {row["verification_status"] for row in accepted} == {"ASSUMPTIONS_RECORDED"}
        assert {row["native"]["build_verification"] for row in accepted} == {"unchecked"}
        refused = raw["refused_dependency_repin"]
        assert refused["closure_change_requested"] == ["1", "2"]
        assert refused["code"] == "ValidationFailed" and refused["revision"] == 0
        assert refused["workspace_revision_unchanged"] and refused["prior_snapshot_still_exact"]
        assert [name.split("::")[-1] for name in refused["effect_path"].split(" -> ")] == [
            "read", "join_worker", "thread_join_i64"]
        run_outputs.append([row["native"]["artifact"]["sha256"] for row in accepted])
    assert all(a != b for a, b in zip(*run_outputs, strict=True))
    return {"exit_codes": [reading, hosted], "sibling_guard": sibling, "seeds": len(SAMPLES),
            "compatibility_runs": 0, "whole_elf_identity_matches": 0}


def demand():
    reading, hosted, sibling = literal_bound_values()
    bypass = int(one(r"else \{ (\d+)i64 \}", body(DEMAND, "old_worker")))
    assert bypass == int(one(r"else \{ (\d+)i64 \}", body(DEMAND, "new_worker")))
    harness = body(DEMAND, "entrypoint")
    assert f"pair.first == {bypass}i64 && pair.second == {sibling}i64" in harness
    marker_source = blob(f"{ROOT}/{DEMAND}/mark.c").decode()
    assert '"?FTP"' in marker_source
    assert "event_c(1i32)" in harness and "event_c(2i32)" in harness
    assert "event_c(3i32)" in body(DEMAND, "new_host")
    assert "event_c" not in body(DEMAND, "old_worker")
    count, after_demand_markers = 0, 0
    for seed in SAMPLES:
        raw = read(DEMAND, f"replay-{seed}.json")
        assert raw["preview_status"] == ["ASSUMPTIONS_RECORDED"] * 2
        for version, names, exit_code in (("old", "FT", reading), ("new", "FTP", hosted)):
            assert set(raw[version]) == {"0", "3"}
            for result in raw[version].values():
                assert (result["markers"], result["exit"]) == (names, exit_code)
                count += 1
                after_demand_markers += result["markers"].count("P")
        old, new = map(selected_edge, (raw["old_edge"], raw["new_edge"]))
        assert old[2] == new[2] and old[1] != new[1]
        assert raw["gates"]["dependency_only"]["code"] == "ValidationFailed"
        assert raw["gates"]["stale_commit"]["code"] == "StaleRevision"
        assert raw["gates"]["unchanged_on_refusal"]
    return {"processes": count, "bypass_first": bypass,
            "post_demand_markers": after_demand_markers, "attached_compatibility_runs": 0}


def state():
    expected_initial = [int(one(rf"{name}: (\d+)i64", body(STATE, "construct_owner")))
                        for name in ("lower", "upper", "reserve")]
    write_steps = {
        str(i): [(field, int(literal)) for field, literal in re.findall(
            r"self\.(upper|lower) = (\d+)i64", body(STATE, f"provider_{i}"))]
        for i in (1, 2)
    }
    assert all([field for field, _ in steps] == ["upper", "lower"] for steps in write_steps.values())
    case_caps = {row["name"]: row["owner_lower_limit"] for row in read(STATE, "protocol.json")["cases"]}
    observations = {}
    archived_native = []

    for seed in SAMPLES:
        raw = read(STATE, f"replay-{seed}.json")
        old, new = [raw["providers"][str(n)] for n in (1, 2)]
        assert old["type_hash"] == new["type_hash"]
        assert old["author_ids"]["plain"] == new["author_ids"]["plain"]
        assert old["author_ids"]["rules"] != new["author_ids"]["rules"]
        merged, artifacts = [], []
        for case in raw["cases"]:
            name = case["name"]
            current = dict(zip(("lower", "upper", "reserve"), expected_initial, strict=True))
            assert Counter(q["check_boundary"] for q in case["state_checks"]) == {
                "observation": 3, "write": 4, "operation_exit": 3}
            stopped = None
            for index, (field, value) in enumerate(write_steps[case["provider"]], 1):
                prior = {f"left.base.{f}": current[f] for f in ("lower", "upper")}
                current[field] = value
                if current["lower"] > case_caps[name]:
                    stopped = index
                    observed = case["failure"]["evidence"]
                    assert observed["callee_step"] == index
                    assert observed["before"] == prior
                    assert observed["after"] == {f"left.base.{f}": current[f] for f in ("lower", "upper")}
                    assert observed["write"] == ["left", "base", "lower"]
                    break
            if stopped is None:
                assert case["status"] == "VERIFIED" and case["publication_status"] == "published"
                assert case["native"]["outputs"] == [expected_initial, list(current.values())]
                assert case["ordinary_call_subject"]["run_statuses"] == []
                obligations = {row["obligationHash"] for row in case["published_obligations"]}
                assert len(obligations) == 10
                merged.append(obligations)
                artifacts.append(case["native"])
            else:
                assert name == "retained_enclosing_contract" and stopped == 2
                assert case["publication_status"] == "VerificationFailed" and "native" not in case
                assert not case["published_obligations"]
            observations[name] = {"final_or_failed_state": list(current.values()), "at_callee_step": stopped}
        assert len(merged) == 2 and not (merged[0] & merged[1])
        archived_native.append(artifacts)
    for first, second in zip(*archived_native, strict=True):
        assert first["linked_probe"] == second["linked_probe"]
        assert first["archive"] != second["archive"]
        assert first["snapshot"] != second["snapshot"]
    return {"cases": observations, "native_replays": len(SAMPLES), "state_obligations_per_successful_pair": 20}


def commit():
    archived = {}
    for fixture in SAMPLES:
        raw = read(COMMIT, f"evidence-{fixture}.json")
        cases = raw["results"]
        literals = read(COMMIT, "bodies.json")[str(fixture)]
        assert raw["fixture"] == fixture
        for label, literal in zip(("base", "prior_candidate", "accepted_sibling"), (literals[key] for key in ("base_provider", "candidate_a_provider", "sibling_c_provider")), strict=True):
            case = cases[label]
            assert int(one(r"return (\d+);", literal["canonicalBody"])) == literal["value"]
            assert case["source"]["provider_body"] == literal["canonicalBody"]
            edge = case["source"]["edge"]
            assert case["verification"]["exact_call"] == {
                "caller_impl_hash": edge["caller"], "callee_impl_hash": edge["callee"],
                "required_contract_hash": edge["required_contract_hash"],
            }
            assert case["verification"]["revision"] == 1
            assert case["verification"]["status"] == "VERIFIED"
        old = cases["base"]["source"]["edge"]
        prior = cases["prior_candidate"]
        candidate = cases["substituted_candidate"]
        edge = candidate["source"]["edge"]
        assert edge["callee"] == old["callee"]
        assert edge["required_contract_hash"] == prior["source"]["edge"]["required_contract_hash"]
        assert edge["caller"] != prior["source"]["edge"]["caller"]
        assert candidate["stale_refusal"]["code"] == "StaleRevision"
        assert candidate["persisted_report_scopes"] == {"1": "VERIFIED", "2": "REJECTED"}
        rejected = candidate["current_refusal"]
        assert rejected["code"] == "VerificationFailed" and rejected["verification"]["revision"] == 2
        reason, = rejected["verification"]["failures"]
        assert reason["function"]["impl_hash"] == old["callee"]
        rule, = reason["contract"]["rules"]
        demand_literal = int(one(r"result == (\d+)", rule["predicate"]))
        outcome = int(one(r"return (\d+);", reason["function"]["canonical_body"]))
        assert demand_literal == fixture + 1 and outcome == fixture
        assert reason["evidence"]["model_outcome"] == reason["evidence"]["observed_outcome"] == {
            "error": None, "value": outcome}
        assert cases["plan_field_refusal"]["code"] == "InvalidArguments"
        assert all("change_impact_plan" not in fields for fields in cases["schema"].values())
        sibling = cases["accepted_sibling"]
        assert prior["verification"]["workspace"] != sibling["verification"]["workspace"]
        assert sibling["reopened_base"] == sibling["snapshot"] and sibling["reopened_revision"] == 0
        sibling_edge = sibling["source"]["edge"]
        assert sibling["git_functions"][sibling_edge["caller"]] == sibling["source"]["caller_body"]
        assert sibling["git_functions"][sibling_edge["callee"]] == sibling["source"]["provider_body"]
        assert all(len(cases[name]["git"]["files"]) == 47 for name in ("base", "accepted_sibling"))
        assert cases["unchanged_after_refusals"]["package_members"] == 47
        archived[str(fixture)] = {"substituted_result": outcome, "required_result": demand_literal,
                                  "git_members_two_publications": 94}
    return archived


def guarded():
    raw = read(GUARDED, "evidence.json")
    actions = raw["native_workflow_actions"]
    fixture = blob(f"{ROOT}/{GUARDED}/run.py").decode()
    values = {name: int(value) for name, value in re.findall(
        r'implementation\("(left|right|left_v2)", "\(\) -> I64", "\{ return (\d+); \}"', fixture)}
    assert set(values) == {"left", "right", "left_v2"}
    views = {}
    for view_name, phase, expected in (
        ("original", "base", {"migrate": "left", "preserve": "left"}),
        ("edited", "edited", {"migrate": "left_v2", "preserve": "left"}),
    ):
        view = raw[view_name]
        edges = {tuple(row) for row in view["direct_edges"]}
        assert {tuple(row[:3]) for row in view["compatibility_obligations"].values()} == edges
        assert {tuple(row) for row in actions[f"{phase}-verify"]["call_edges"]} == edges
        assert actions[f"{phase}-verify"]["status"] == "VERIFIED"
        assert actions[f"{phase}-build"]["result_for_true_and_false"] == {
            key: [values[source], values["right"]] for key, source in expected.items()}
        views[view_name] = {"function_pins": len(view["function_pins"]),
                            "contract_ids": len(view["contract_ids"]),
                            "exact_call_obligations": len(edges)}
    original, edited = raw["original"], raw["edited"]
    assert set(original["compatibility_obligations"]) < set(edited["compatibility_obligations"])
    keep = edited["selected_bindings"]["preserve"]
    migrate = edited["selected_bindings"]["migrate"]
    assert keep == original["selected_bindings"]["preserve"] and keep != migrate
    by_caller = {}
    for caller, callee, required in edited["direct_edges"]:
        by_caller.setdefault(caller, set()).add((callee, required))
    assert len(by_caller[keep] & by_caller[migrate]) == 1
    for action in actions:
        visited = set()
        current = action
        while current is not None:
            assert current not in visited
            visited.add(current)
            current = actions[current].get("requires")
    assert actions["stale-binding-refused"]["status"] == "Conflict"
    return {"scopes": views, "ordinary_actions_with_resolved_dependencies": len(actions)}


def propagation():
    raw = read(PROPAGATION, "evidence.json")
    # Each entry computes x plus its weighted child results. The table
    # writes out the leaf offsets symbolically after distributing weights.
    expected = {"chain": (3, 3), "legacy": (5, 2), "modern": (5, 6),
                "multi": (5, 10), "join": (9, 7), "peer": (1, 9)}
    old = {"chain": (3, 1), "modern": (5, 2), "multi": (5, 4), "join": (9, 3)}
    all_forked = {"legacy": (5, 6), "join": (9, 9)}
    swapped = {"multi": (5, 6)}
    alternatives = {
        "baseline": (old, set(old)), "exact": ({}, set()), "all-old": (old, set(old)),
        "unconditional-shared-fork": (all_forked, set(all_forked)),
        "swapped-call-sites": (swapped, set(swapped)),
        "same-outputs-other-leaf": ({}, set(old)),
    }
    ledger = raw["case_results"]
    assert set(ledger) == alternatives.keys()
    assert raw["native_invocations"] == len(alternatives) * 6 * 33 * 2
    assert ledger["all-old"]["root"] == ledger["baseline"]["root"]
    actual_counts = {}
    for alternative, (edits, trace_edits) in alternatives.items():
        observed = ledger[alternative]
        scalars = expected | edits
        mismatches = sum(a * value + b != expected[name][0] * value + expected[name][1]
                         for name, (a, b) in scalars.items() for value in range(-16, 17))
        assert observed["scalar_mismatches_vs_plan"] == mismatches
        assert observed["trace_mismatches_vs_plan"] == len(trace_edits) * 33
        for name, (a, b) in scalars.items():
            scalar, path = observed["example_at_minus_three"][name]
            assert scalar == a * -3 + b
            assert (path != ledger["exact"]["example_at_minus_three"][name][1]) == (name in trace_edits)
        actual_counts[alternative] = [mismatches, len(trace_edits) * 33]
    assert set(raw["unchanged_baseline_hashes"]) == {"old-leaf", "old-shared", "legacy", "left", "peer"}
    assert set(raw["rebound_existing_hashes"]) == set(old) | {"right"}
    return {"invocations": raw["native_invocations"], "counts_per_build_profile": actual_counts,
            "distinct_retained_trace_examples": len(alternatives) * 6}


EVIDENCE = {
    "bound": [f"{BOUND}/{file}" for file in ("bodies.json", "replay-37.json", "replay-91.json")],
    "demand": [f"{DEMAND}/{file}" for file in ("bodies.json", "mark.c", "replay-37.json", "replay-91.json")]
              + [f"{BOUND}/bodies.json"],
    "state": [f"{STATE}/{file}" for file in ("bodies.json", "protocol.json", "replay-37.json", "replay-91.json")],
    "commit": [f"{COMMIT}/{file}" for file in ("bodies.json", "evidence-37.json", "evidence-91.json")],
    "guarded": [f"{GUARDED}/{file}" for file in ("evidence.json", "run.py")],
    "propagation": [f"{PROPAGATION}/{file}" for file in ("evidence.json", "run.py")],
}


def claim_locations(raw, range, url):
    match = re.fullmatch(r"(\d+)(?:-(\d+))?", range)
    assert match
    start = int(match[1])
    stop = int(match[2] or match[1])
    lines = raw.splitlines()
    assert 1 <= start <= stop <= len(lines)
    text = "\n".join(lines[start - 1:stop])
    assert text.strip() and not text.startswith("#")
    fragment = f"L{start}-L{stop}" if start != stop else f"L{start}"
    return {"line_start": start, "line_end": stop, "url": f"{url}#{fragment}", "quote": text}


def inventory():
    quality_path = ".github/scripts/check_research_quality.py"
    quality = {"__name__": "pinned_quality"}
    exec(compile(blob(quality_path), quality_path, "exec"), quality)
    stage7 = "research/research-management/registry/stage-7.json"
    migration, = (row for row in json.loads(blob(stage7))["studies"] if row["id"] == "verified-caller-migration")
    criteria = {row["id"]: row for row in migration["criteria"]}
    sources = {f"{ROOT}/{path}": source(f"{ROOT}/{path}") for group in EVIDENCE.values() for path in group}
    report_tree = set(git("ls-tree", "--name-only", PIN, f"{ROOT}/").decode().splitlines())
    reports = {}
    for name, receipt in PROTOCOL["reports"].items():
        path = f"{ROOT}/RT-20-{name}.md"
        assert path in report_tree and f"{ROOT}/{receipt}" in sources
        frozen_receipt = read(*receipt.split("/", 1))
        revision = frozen_receipt.get("baseline", "b4e60462c8bfe8f0037360d290abe4331b8d2129")
        assert git("rev-parse", "--verify", f"{revision}^{{commit}}").decode().strip() == revision
        reports[name] = {**source(path), "original_evidence_revision": revision,
                         "warning_screen": quality["inspect"](blob(path).decode()), "claims": []}
        inputs = {}
        for original_path, output_hash in frozen_receipt.get("input_sha256", {}).items():
            original = source(original_path, revision)
            at_baseline = source(original_path)
            assert original["sha256"] == output_hash
            inputs[original_path] = {
                "archived": original, "at_baseline": at_baseline,
                "unchanged": original["blob"] == at_baseline["blob"],
            }
        reports[name]["receipt_input_provenance"] = inputs
    with (HERE / "claims.tsv").open(newline="") as handle:
        for claim in csv.DictReader(handle, delimiter="\t"):
            report = reports[claim["report"]]
            location = claim_locations(blob(report["path"]).decode(), claim["lines"], report["url"])
            assert claim["criterion"] in criteria and claim["test"] in EVIDENCE
            report["claims"].append({
                "id": f"{claim['report']}/{len(report['claims']) + 1:02d}",
                "location": location, "sources": [f"{ROOT}/{item}" for item in EVIDENCE[claim["test"]]],
                "evidence_class": claim["class"], "independent_test": claim["test"],
                "limit": claim["limits"], "falsifier": claim["falsifier"],
                "affected_criterion": f"verified-caller-migration/{claim['criterion']}",
            })
    assert all(row["claims"] for row in reports.values())
    return {"revision": PIN, "reports": reports, "sources": sources, "quality_checker": source(quality_path),
            "stage7_registry": source(stage7), "affected_criteria": criteria}


def controls():
    tests = {
        "out_of_bounds_location": lambda: claim_locations("one line", "1-2", "example"),
        "wrong_bound_graph_subject": lambda: selected_edge({
            **read(BOUND, "replay-37.json")["accepted"][0]["selected_call"], "required": "wrong",
        }),
    }
    confirmed = {}
    for label, test in tests.items():
        try:
            test()
        except AssertionError:
            confirmed[label] = True
        else:
            raise RuntimeError(f"unexpected acceptance: {label}")
    return confirmed


def main():
    ledger = inventory()
    ledger["independent_checks"] = {verify.__name__: verify()
                                    for verify in (bound, demand, state, commit, guarded, propagation)}
    ledger["negative_controls"] = controls()
    print(json.dumps(ledger, indent=2, sort_keys=True, ensure_ascii=False))


if __name__ == "__main__":
    main()
