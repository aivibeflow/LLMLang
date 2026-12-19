"""Reconcile fresh formal pilot replays, exact subjects and scoped qualification outcomes."""

import argparse
from collections import Counter
from copy import deepcopy
import gzip
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
RT = "research/language-design/RT-01"
PIN = "eec34e695f5723b2f34fe593889e51beb55d8131"
REPLAY_NAMES = {
    "t33": "T33-SCHEDULER-QUALIFICATION-01",
    "t33-native": "T33-NATIVE-TRANSITIONS-01",
    "t42": "T42-OPERATIONAL-COPY-01",
    "t42-native": "T42-TYPED-COPY-REPLAY-01",
    "t51-publication": "T51-PUBLICATION-QUALIFICATION-01",
    "t51-joint": "T51-JOINT-LEDGER-01",
}


def sha(raw):
    """Identify exact archived bytes."""
    return sha256(raw).hexdigest()


def archived(path):
    """Read a publication blob without relying on current source paths."""
    return subprocess.check_output(("git", "-C", str(ROOT), "show", f"{PIN}:{path}"), timeout=30)


def receipt(fixture):
    """Read and identify an archived experiment outcome."""
    path = f"{RT}/{fixture}/evidence.json"
    raw = archived(path)
    return json.loads(raw), {"path": path, "sha256": sha(raw)}


def changed_values(old, new, exempt):
    """Strip only named volatile fields and preserve their old and new values."""
    first, second = deepcopy(old), deepcopy(new)
    removed = {}
    for path in exempt:
        a, b = first, second
        for key in path[:-1]:
            a, b = a[key], b[key]
        prior, current = a.pop(path[-1]), b.pop(path[-1])
        if prior != current:
            removed[".".join(map(str, path))] = {"baseline": prior, "rerun": current}
    assert first == second
    return removed


def compare_replay(label, old, new):
    """Use a per-tool whitelist of differences with separate semantic and artifact identities."""
    if label == "t33":
        assert old["tlc"]["no_dispatch"]["exit"] == new["tlc"]["no_dispatch"]["exit"] == 13
        limits = [("tlc", "no_dispatch", field) for field in ("generated", "distinct", "pending")]
    elif label == "t33-native":
        limits = [("artifacts", field) for field in old["artifacts"]]
    elif label == "t42-native":
        limits = [("observations", subject, "builds", profile, "elf_sha256")
                  for subject in ("reference", "shifted") for profile in ("false", "true")]
    elif label == "t51-publication":
        limits = [("results", "fresh_import_history", i, "snapshot") for i in range(3)]
    elif label == "t51-joint":
        limits = [("typed_subject", "elf_sha256")]
    else:
        limits = []
    return changed_values(old, new, limits)


def check_t33(graph, native, races, handoff):
    """Bind finite scheduler results and verify that the reference and target are nonvacuous."""
    reference = graph["independent_reference"]
    agreement = graph["independent_graph_comparison"]
    grid = native["check"]
    assert agreement["state_count"] == reference["distinct"] == grid["states"]
    assert agreement["unique_edges"] == reference["edges"]
    assert not any(agreement["different_edges"].values()) and not agreement["missing_action_classes"]
    applied = sum(count for label, count in grid["response_counts"].items() if label.endswith("/1"))
    assert applied == agreement["unique_edges"]
    assert sum(grid["response_counts"].values()) == grid["states"] * grid["requests_per_state"]
    assert grid["response_counts"]["poll/5"] > 0 and grid["response_counts"]["poll/6"] > 0
    assert graph["tlc"]["safety"]["exit"] == graph["tlc"]["fairness"]["exit"] == 0
    assert graph["tlc"]["no_dispatch"]["exit"] == 13 and reference["dispatch_gap_states"] > 0
    assert graph["tlc"]["early"]["exit"] == 12 and grid["mutant_differing_cases"]["early_publish"] > 0
    assert graph["projected_omission_control"]["missing_action_classes"] == ["WakeBeforePark"]
    assert graph["projected_omission_control"]["different_edges"]["oracle_only"] > 0
    assert grid["mutant_differing_cases"]["lost_wake"] > 0
    assert native["native"]["toolchain_verification"] == "NO_OBLIGATIONS"
    histories = [entry for profiles in races["judgments"].values() for run in profiles for entry in run["histories"]]
    assert all(row["linearization_witness"] for row in histories)
    race_counts = Counter(row["mode"] for row in histories)
    assert race_counts == {"race": 144, "cancel_first": 16, "select_first": 16}
    assert all(row["distinct_cleanup_worker"] and row["selected"] == row["published"] for row in handoff["histories"])
    return {
        "graph_states": grid["states"], "reference_edges": applied,
        "requests_per_optimization": grid["checks_per_optimization"],
        "witnessed_completed": grid["response_counts"]["poll/5"], "witnessed_cancelled": grid["response_counts"]["poll/6"],
        "lost_wake_missing_edges": graph["projected_omission_control"]["different_edges"]["oracle_only"],
        "no_dispatch_fairness": graph["tlc"]["no_dispatch"]["diagnostic"],
        "recorded_cancellation_histories": len(histories), "single_handoff_histories": len(handoff["histories"]),
        "qualification": "finite reference and scoped observations; arbitrary runtime refinement unproved",
    }


def check_t42(proof, native):
    """Verify precise subject identity and the frame witness with equal final byte values."""
    generated = archived(f"{RT}/T42-OPERATIONAL-COPY-01/Subject.lean")
    assert sha(generated) == proof["generated_sha256"]
    assert all("sorryAx" not in theorem for theorem in proof["axioms"])
    assert any("explicitNonempty" in theorem for theorem in proof["axioms"])
    assert any("emptySubject" in theorem for theorem in proof["axioms"])
    assert any("shiftedFrameFails" in theorem for theorem in proof["axioms"])
    assert native["stale_subject_controls"] == {
        key: True for key in ("shifted_body", "different_signature", "different_contract", "different_profile", "order_erased")
    }
    results = {}
    for label, subject in proof["subjects"].items():
        observation = native["observations"][label]
        stored = observation["subject"]
        for field in ("impl_hash", "signature_hash", "provided_contract_hash", "content_hash"):
            assert subject[field] == stored[field]
        assert sha(stored["ordered_source"].encode()) == subject["body_sha256"]
        assert subject["production_premise"] == observation["premise"]
        assert subject["impl_hash"] in generated.decode()
        builds = observation["builds"]
        assert set(builds) == {"true", "false"}
        assert builds["true"]["cases"] == builds["false"]["cases"]
        assert all(build["zero_null"] for build in builds.values())
        guard = "success" if label == "reference" else "SIGSEGV"
        assert all(row["guarded_process"] == guard for row in builds.values())
        cases = builds["false"]["cases"]
        matches = sum(row["matched_unshifted"] for row in cases)
        assert len(cases) == 90 and matches == (90 if label == "reference" else 54)
        results[label] = {"implementation": subject["impl_hash"], "matching_final_arrays_per_optimization": matches,
                          "guard_process": guard, "premise": subject["production_premise"]}
    return {"subjects": results, "stale_evidence_controls": native["stale_subject_controls"],
            "qualification": "conditional operational source semantics; no certified machine-access correspondence"}


def check_t51(publication, joint, overlap):
    """Recompute the stale publication consequence and check the concrete finite relation."""
    initial = (0, 1)
    post_y = (initial[0] + 1, initial[1] - 1)
    post_fresh_x = (post_y[0] - 1, post_y[1] + 1)
    observed = publication["results"]
    assert [tuple(entry["balances"]) for entry in observed["fresh_import_history"]] == [initial, post_y, post_fresh_x]
    assert observed["stale_commit"]["code"] == "StaleRevision"
    assert observed["candidate_revision_after_stale_request"] == 1
    assert observed["oracle_stale_mutant"][1][-1][1] == "Insufficient"
    assert observed["oracle_serial"][-1][1] == "Posted"
    state = joint["negative_controls"]["first_stale_refused"]
    assert (state["a"], state["b"], state["rev"]) == (*post_y, 1)
    assert len(state["ledger"]) == 1 and state["ledger"][0][:2] == ["Y", "Posted"]
    assert joint["negative_controls"]["fault_retains_balance_sum"]
    assert joint["negative_controls"]["stutter_with_X_ready_and_Y_done"]
    assert joint["typed_subject"]["verification"] == "VERIFIED"
    native_subject = {key: value for key, value in joint["typed_subject"].items() if key != "elf_sha256"}
    assert native_subject == overlap["typed_subject"]
    rows = []
    for a, b, amount in product(range(6), range(6), (-4, -3, -2, -1, 1, 2, 3, 4)):
        after = (a - amount, b + amount)
        if min(after) < 0:
            outcome, (x, y) = 1, (a, b)
        elif max(after) > 5:
            outcome, (x, y) = 2, (a, b)
        else:
            outcome, (x, y) = 0, after
        rows.append([a, b, amount, 36 * outcome + 6 * x + y])
    assert rows == joint["lean"]["decision_rows"]
    assert joint["exact_comparison"]["edges"] == sum(joint["sql_and_native_replay"].values())
    assert overlap["histories"] == overlap["stale_retries"] == overlap["overlapping_writers_busy"] == 4608
    return {"decision_impl": native_subject["identities"]["decide"], "finite_decisions": len(rows),
            "edges": joint["exact_comparison"]["edges"], "actual_stale_commit": observed["stale_commit"],
            "fresh_balances": [initial, post_y, post_fresh_x], "overlap_histories": overlap["histories"],
            "qualification": "finite composed decision and database observations; no general transactional refinement"}


def main():
    """Reconcile exact archived evidence and produce a scoped three-pilot matrix."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--replay-directory", type=Path)
    parser.add_argument("--capture", type=Path)
    args = parser.parse_args()
    if args.replay_directory:
        raw_replays = {label: (args.replay_directory / f"{label}.json").read_text() for label in REPLAY_NAMES}
    else:
        raw_replays = json.loads(gzip.decompress((HERE / "fresh-replays.json.gz").read_bytes()))
    if args.capture:
        args.capture.write_bytes(gzip.compress(json.dumps(raw_replays, sort_keys=True).encode(), mtime=0))
    replayed, inputs = {}, {}
    for label, fixture in REPLAY_NAMES.items():
        old, source = receipt(fixture)
        text = raw_replays[label].encode()
        new = json.loads(text)
        changes = compare_replay(label, old, new)
        replayed[label] = new
        inputs[label] = source | {"rerun_sha256": sha(text), "volatile_differences": changes}
    races, inputs["t33-races"] = receipt("T33-CANCELLATION-HISTORIES-01")
    handoff, inputs["t33-handoff"] = receipt("T33-COOPERATIVE-HANDOFF-01")
    overlap, inputs["t51-overlap"] = receipt("T51-OVERLAPPING-WRITERS-01")
    result = {
        "T33": check_t33(replayed["t33"], replayed["t33-native"], races, handoff),
        "T42": check_t42(replayed["t42"], replayed["t42-native"]),
        "T51": check_t51(replayed["t51-publication"], replayed["t51-joint"], overlap),
    }
    print(json.dumps({"revision": PIN, "replays": inputs, "pilots": result}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
