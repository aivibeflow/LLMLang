"""Independently reconstruct decisive results from the four frozen closure records."""
from collections import Counter, defaultdict
import gzip
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
from statistics import median
import subprocess


HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "preregister.json").read_text())
PINS = {row["study"]: row["revision"] for row in PLAN["rows"]}
FORMAL = "research/formal-verification/"
COMPOSITION = FORMAL + "CONTRACT-FORMALIZATION-CORPUS/"
LIFECYCLE = "research/compiler-and-translation/RT-30/"
PROVIDERS = "research/semantic-representation/RT-35/"
ANCHOR = {"id": "B1", "role": "ensure", "quantifier": "every",
          "polarity": "affirm", "predicate": "preserve-array", "argument": "-"}
GRAMMAR = {
    "indexed-result": ("pre", "post"), "preserve-array": ("-",), "release-once": ("-",),
    "service-opportunity": ("1", "2", "3"), "service-completion": ("1", "2", "3"),
}


def git(*args):
    return subprocess.check_output(["git", *args], timeout=20)


def blob(rev, path):
    return git("show", f"{rev}:{path}")


def data(rev, directory, filename="evidence.json"):
    return json.loads(blob(rev, directory + filename))


def sha(content):
    return sha256(content).hexdigest()


def compact(record):
    return json.dumps(record, sort_keys=True, separators=(",", ":")).encode()


def exact_registry():
    audited = {}
    for frozen in PLAN["rows"]:
        rev, path, name = (frozen[key] for key in ("revision", "registry", "study"))
        live, = [row for row in data(rev, "", path)["studies"] if row["id"] == name]
        assert live["criteria"] == frozen["criteria"] and live["reports"] == frozen["evidence_reports"]
        assert live["status"] == frozen["recorded_status"] == "completed"
        assert all(row["status"] == "met" for row in live["criteria"])
        reports = {key: sha(blob(rev, report)) for key, report in live["reports"].items()}
        assert all(ref in reports for item in live["criteria"] for ref in item["evidence"])
        audited[name] = {"registry_sha256": sha(blob(rev, path)), "report_sha256": reports}
    assert sum(len(row["criteria"]) for row in PLAN["rows"]) == 10
    return audited


def atom(clause, row):
    predicate, argument = clause["predicate"], clause["argument"]
    if predicate == "indexed-result":
        array = row[argument]
        i = row["index"]
        return (array[i] if 0 <= i < len(array) else None) == row["result"]
    if predicate == "preserve-array":
        return row["pre"] == row["post"]
    if predicate == "release-once":
        acquired = set()
        released = set()
        for event, resource in row["trace"]:
            if event == "acquire":
                if resource in acquired:
                    return False
                acquired.add(resource)
            if event == "release":
                if resource not in acquired or resource in released:
                    return False
                released.add(resource)
        return acquired == released
    if predicate == "service-opportunity":
        return any(row["opportunities"][:int(argument)])
    return row["tick"] is not None and 1 <= row["tick"] <= int(argument)


def verdicts(clauses, cases, atomic):
    """Evaluate admitted premises and the scope of universal and existential goals."""
    premises = [c for c in clauses if c["role"] == "assume"]
    every = [c for c in clauses if c["role"] == "ensure" and c["quantifier"] == "every"]
    some = [c for c in clauses if c["quantifier"] == "some"]

    def holds(clause, i):
        key = clause["predicate"], clause["argument"]
        return atomic[key][i] == (clause["polarity"] == "affirm")

    admitted = [all(holds(p, i) for p in premises) for i in range(len(cases))]
    global_witnesses = all(any(ok and holds(g, i) for i, ok in enumerate(admitted)) for g in some)
    return [(global_witnesses and all(holds(g, i) for g in every)) if ok else None
            for i, ok in enumerate(admitted)]


def mutations():
    rev = PINS["contract-clause-mutations"]
    old = data(rev, FORMAL + "CONTRACT-CNL-MUTATION-MATRIX-01/")
    complete = data(rev, FORMAL + "CONTRACT-CNL-FULL-FORM-MUTATIONS-01/")
    cases = complete["domain"]
    roles = (("assume", "every"), ("ensure", "every"), ("ensure", "some"))
    atoms = [(p, a) for p, args in GRAMMAR.items() for a in args]
    forms = set(product(atoms, roles, ("affirm", "negate"), ("sentence", "hybrid")))
    assert len(forms) == len(old["form_checks"]) == 120
    assert forms == {((x["predicate"], x["argument"]), (x["role"], x["quantifier"]), x["polarity"], x["form"])
                     for x in old["form_checks"]}
    applicable = Counter()
    totals = Counter()
    atomic = {key: [atom({"predicate": key[0], "argument": key[1]}, row) for row in cases] for key in atoms}
    identities = set()
    variants = defaultdict(set)
    for row in complete["records"]:
        axis, original, candidate = (row[x] for x in ("axis", "original", "candidate"))
        key = compact([original, row["mode"], axis, candidate])
        assert key not in identities
        identities.add(key)
        original_key = ((original["predicate"], original["argument"]), (original["role"], original["quantifier"]),
                        original["polarity"], "sentence" if row["mode"] == "sentences" else row["mode"])
        assert original_key in forms
        variants[original_key, axis].add(compact(candidate))
        if axis == "insertion":
            assert len(candidate) == 2 and candidate[0] == original and candidate[1]["id"] == "B1"
        elif axis.startswith("omission"):
            assert candidate == ([] if axis == "omission-empty" else [ANCHOR])
        else:
            field = {"state": "argument", "time": "argument", "effect": "predicate"}.get(axis, axis)
            assert len(candidate) == 1
            assert [key for key in original if original[key] != candidate[0][key]] == [field]
        totals[axis + "/trials"] += 1
        erased = not candidate
        illegal = erased or any(c["role"] == "assume" and c["quantifier"] == "some" for c in candidate)
        assert ("parse_refusal" in row) == ("render_refusal" in row) == illegal
        if illegal:
            totals[axis + "/parse_refused"] += 1
            continue
        assert row["round_trip"] and row["exact_roster_refused"] and row["packet_sha256"] != row["approved_sha256"]
        prior = [original, ANCHOR] if axis == "omission-nonempty" else [original]
        assert candidate != prior
        left, right = verdicts(prior, cases, atomic), verdicts(candidate, cases, atomic)
        changed = [i for i, (before, after) in enumerate(zip(left, right, strict=True)) if before != after]
        assert len(changed) == row["changed_observations"]
        assert (changed[0] if changed else None) == row["first_observation"]
        admitted = sum(before is False and after is True for before, after in zip(left, right, strict=True))
        assert admitted == row["refuted_observations_admitted"]
        totals[axis + "/exact_refused"] += 1
        totals[axis + "/semantic_disagreements"] += bool(changed)
        totals[axis + "/admitted_refuted"] += bool(admitted)
    for form in forms:
        (predicate, _), _, _, mode = form
        counts = {"insertion": 60, "omission-empty": 1, "omission-nonempty": 1, "role": 1,
                  "quantifier": 1, "polarity": 1, "state": int(predicate == "indexed-result"),
                  "time": 2 * int(predicate.startswith("service-")),
                  "effect": int(predicate in ("preserve-array", "release-once"))}
        for axis, count in counts.items():
            assert len(variants[form, axis]) == count
            if axis == "insertion":
                inserted = [json.loads(row)[1] for row in variants[form, axis]]
                assert {((c["predicate"], c["argument"]), (c["role"], c["quantifier"]), c["polarity"], mode)
                        for c in inserted} == {target for target in forms if target[-1] == mode}
            applicable[axis] += int(count > 0 and mode == "sentence")
    for axis in ("state", "time", "effect"):
        totals[axis + "/forms_inapplicable"] = 60 - applicable[axis]
    assert all(totals[key] == value for key, value in complete["totals"].items())
    authored = Counter()
    damaged = 0
    for name, family in old["family_checks"].items():
        assert family["case_results"] == complete["original_requirements"][name]["case_results"]
        for entry in family["case_results"]:
            if entry.get("round_trip") and not entry.get("exact_packet"):
                authored["altered"] += 1
                authored["scenario_rejected"] += not entry["scenarios"]
        damaged += sum(len(items) for key, items in complete["original_requirements"][name].items() if key.startswith("damaged_") and all("parse_refused" in item or item.get("exact_roster_refused") for item in items.values()))
    assert authored == {"altered": 66, "scenario_rejected": 62}
    assert {"case": "C1:omit", "packet": "refused-empty-clause-roster"} in old["family_checks"]["cleanup"]["case_results"]
    assert damaged == 12
    return {"forms": 60, "trial_count": len(identities), "totals": totals,
            "authored": authored, "damage_controls": damaged, "domain": len(cases)}


def pipe_oracle(row):
    """Reconstruct the prefix from the staged return sequence and exact bytes."""
    payload = bytes.fromhex(row["payload"])
    taken, written, target = row["consumed"], row["written_before"], row["target"]
    trace = []
    reason = 0
    for op, result in row["tape"]:
        assert not reason and written < target
        if op == 1:
            assert written == taken
            trace.append([op, target - taken, "", result])
            if result > 0:
                payload_word, size = divmod(result, 8)
                assert 0 < size <= target - taken
                assert payload_word.to_bytes(size, "little") == payload[taken:taken + size]
                taken += size
            elif result != -4:
                reason = 1 if result == 0 else 4
        else:
            assert op == 2 and taken > written
            request = payload[written:taken]
            trace.append([op, len(request), request.hex(), result])
            if result > 0:
                assert result <= len(request)
                written += result
            elif result != -4:
                reason = {-32: 2, 0: 3}.get(result, 4)
    assert reason or written == target
    return {"reason": reason, "written": written, "pending": payload[written:taken].hex(),
            "sink": payload[:written].hex(), "trace": trace, "foreign_tape_error": 0}


def finance_oracle(row, variant):
    """Derive independent balance transformations and all six-field trace records."""
    before, amount, decision = row["initial"], row["amount"], row["risk"]
    a, b, reserved, bank = before
    quotient, remainder = divmod(amount, 100)
    fee = min(50, quotient + int(remainder != 0 and variant != "fee_floor"))
    wanted = amount + fee
    funded = a >= wanted
    hold = [a - wanted, b, reserved + wanted, bank] if funded else before
    trace = [["fee", [0] * 4, [0] * 4, amount, fee, 1],
             ["reserve", before, hold, wanted, 0, int(funded)]]
    allowed = funded and (decision or variant == "skip_risk")
    final = hold
    if funded:
        if variant != "skip_risk":
            trace.append(["risk", hold, hold, amount, 0, int(decision)])
        if allowed:
            final = [hold[0], b + amount, reserved, bank + fee]
            trace.append(["settle", hold, final, amount, fee, 1])
        else:
            refund = amount if variant == "omit_fee_refund" else wanted
            final = [hold[0] + refund, b, hold[2] - refund, bank]
            trace.append(["refund", hold, final, refund, 0, 1])
    return {"final": final, "success": allowed, "trace": trace}


def fragment():
    rev = PINS["fragment-composition"]
    results = {}
    for label, dirname in (("finance", "CF-007-NATIVE-COMPOSITION-01/"), ("pipe", "CF-008-NATIVE-PREFIX-01/")):
        name = COMPOSITION + dirname
        ledger = data(rev, name)
        unpacked = gzip.decompress(blob(rev, name + "raw-observations.jsonl.gz"))
        assert sha(unpacked) == ledger["raw_sha256"]
        counts, differences, historical = Counter(), Counter(), Counter()
        rows = list(map(json.loads, unpacked.decode().splitlines()))
        for row in rows:
            if label == "pipe":
                family = row["case"]
                expected = pipe_oracle(row)
                assert expected == row["expected"] == row["actual"]
                if family == "positive_write":
                    short = row["tape"][0][1] < row["consumed"] - row["written_before"]
                    assert (expected != row["early_success"]) == short
                    differences[family] += short
            else:
                family = row["variant"]
                expected = finance_oracle(row, family)
                reference = finance_oracle(row, "reference")
                assert expected == row["expected_variant"] == row["actual"] and reference == row["reference"]
                if row["family"] == "archive":
                    differences[family] += expected != reference
                    exact = lambda x: (x["success"], x["final"], [event[0] for event in x["trace"]])
                    historical[family] += exact(expected) != exact(reference)
            counts[family] += 1
        assert ledger["build"]["build_verification_status"] == "unchecked"
        assert ledger["build"]["verification_status"] == "ASSUMPTIONS_RECORDED"
        results[label] = {"counts": counts, "detailed_differences": differences, "historical_differences": historical,
                          "assumed_symbols": ledger["build"]["assumed_symbols"], "raw_rows": len(rows)}
    assert results["pipe"]["raw_rows"] == 5186 and results["pipe"]["detailed_differences"]["positive_write"] == 836
    assert results["finance"]["raw_rows"] == 2170
    assert results["finance"]["historical_differences"] == {
        "reference": 0, "omit_fee_refund": 144, "skip_risk": 288, "fee_floor": 160, "equivalent_fee": 0}
    assert results["finance"]["detailed_differences"]["fee_floor"] == 240
    historical = data(rev, COMPOSITION + "COMPOSITION-QUALIFICATION-01/")
    lean_path = COMPOSITION + "COMPOSITION-QUALIFICATION-01/Composition.lean"
    assert sha(blob(rev, lean_path)) == historical["inputs_sha256"]["Composition.lean"]
    assert all(counts["wrong_exact_behavior"] == results["finance"]["historical_differences"][label]
               for label, counts in historical["bank"]["counts"].items())
    archived_pipe = historical["pipe"]["counts"]
    assert (archived_pipe["boundary_states"], archived_pipe["legal_reads"], archived_pipe["legal_writes"],
            archived_pipe["short_return_mismatches"]) == (1023, 454, 1538, 836)
    assert "theorem short_write_mutant_mismatches" in blob(rev, lean_path).decode()
    assert "CF008.short_write_mutant_mismatches" in historical["axioms"]
    return results


def owner_word(owner, generation, payload):
    return (owner << 24) + (generation << 8) + payload


def ownership(request, former, *, omit_cleanup=False):
    """Derive complete observation for the transaction's admitted starting states."""
    actor, peer, value, mode, busy = request
    initial_state = owner_word(3, 1, 91) if busy else 0
    if mode not in (0, former):
        return [6, initial_state, []]
    if actor >= 4 or value >= 256 or busy:
        error = 1 if actor >= 4 or value >= 256 else 2
        return [error, initial_state, [[0, actor, 0, 0, value, owner_word(error, 0, 0), initial_state]]]
    provider_value = owner_word(0, 1, value)
    active = owner_word(actor + 1, 1, value)
    freed = owner_word(0, 1, 0)
    log = [[0, actor, 0, 0, value, provider_value, active]]
    if peer >= 4:
        log.append([1, actor, peer, 1, 0, owner_word(1, 0, 0), active])
        if omit_cleanup:
            return [1, active, log]
        log.append([3, actor, 0, 1, 0, freed, freed])
        return [1, freed, log]
    active = owner_word(peer + 1, 1, value)
    read_actor = actor if mode else peer
    wrong = read_actor != peer
    log.extend([[1, actor, peer, 1, 0, provider_value, active],
                [2, read_actor, 0, 1, 0, owner_word(4, 0, 0) if wrong else provider_value, active],
                [3, peer, 0, 1, 0, freed, freed]])
    return [4 if wrong else value << 16, freed, log]


def lifecycle():
    rev = PINS["bidirectional-translation"]
    directory = LIFECYCLE + "OWNED-LIFECYCLE-ROUNDTRIP-01/"
    names = ("evidence.json", "replay.json")
    runs = [data(rev, directory, name) for name in names]
    comparison = data(rev, directory, "replay-comparison.json")
    assert comparison["receipts_sha256"] == [sha(blob(rev, directory + name)) for name in names]
    for path, expected in runs[0]["source"].items():
        source = blob(rev, directory + path)
        assert expected == {"sha256": sha(source), "bytes": len(source)}
    for path, digest in runs[0]["shared_provider_inputs"].items():
        assert sha(blob(rev, LIFECYCLE + "SHARED-OWNERSHIP-RUNTIME-01/" + path)) == digest

    def render(lang, entry, mode):
        template = blob(rev, directory + f"lease.{lang}.in").decode()
        return template.replace("@ENTRY@", entry).replace("@PACKAGE@", entry).replace("@MODE@", str(mode)).encode()

    stats = defaultdict(list)
    observations = 0
    expected_modes = {"c": 1, "rs": 2}
    requests = tuple(product((0, 1, 3, 4), (0, 1, 3, 4), (0, 127, 255, 256), (0, 1, 2, 3), (False, True)))
    for run in runs:
        assert run["timing_clock"] == "CLOCK_MONOTONIC_RAW"
        assert len(run["samples"]) == 80
        assert {row["from"] for row in run["routes"]} == set(expected_modes)
        for route in run["routes"]:
            lang, target = route["from"], route["to"]
            mode = expected_modes[lang]
            original = blob(rev, directory + f"original.{lang}")
            expected_sources = {
                "source": original,
                "generated": render(target, f"export_{lang}", mode),
                "returned": render(lang, f"returned_{lang}", mode),
            }
            for stage, source in expected_sources.items():
                stamp = route[stage]
                start, end = stamp["entry_bytes"]
                assert stamp["former_owner_mode"] == mode and stamp["source_sha256"] == sha(source)
                assert source[start:end] == stamp["entry"].encode()
            middle = route["llmlang"]
            assert middle["former_owner_mode"] == mode and middle["authored_body_sha256"] == sha(
                render("body", middle["package"], mode))
            assert middle["authored_body_sha256"] == middle["body_sha256"]
            assert len(route["refusals"]) == 6 and route["refusals"]["stale-provenance"]["disposition"] == "refused"
            assert route["refusals"]["stale-provenance"]["source_sha256"] == sha(b"// different source occurrence\n" + original)
            expected = [ownership(request, mode) for request in requests]
            trace = sha(b"".join(compact([request, result]) for request, result in zip(requests, expected, strict=True)))
            counts = Counter(str(len(row[2])) for row in expected)
            assert counts == {"0": 256, "1": 184, "3": 18, "4": 54}
            for row in route["observations"]:
                assert row["trace_sha256"] == trace and row["calls"] == counts and row["cases"] == len(requests)
                for sample in row["samples"].values():
                    assert sample["observations"] == ownership(sample["request"], mode)
                observations += row["cases"]
            mutation = route["mutation"]
            assert mutation["observed"] == ownership(mutation["request"], mode, omit_cleanup=True)
            assert mutation["expected"] == ownership(mutation["request"], mode)
            observed, reference = mutation["observed"], mutation["expected"]
            assert observed[0] == reference[0] == 1 and observed[1] != reference[1]
        for row in run["samples"]:
            busy = row["mode"] == "busy-dispatch"
            n = 40000 if busy else 4096
            assert row["transactions"] == n and row["result_sum"] == n * (2 if busy else 7 << 16)
            assert row["final_state"] == (owner_word(3, 1, 91) if busy else owner_word(0, n, 0))
            stats[row["artifact"], row["mode"]].append(row["wall_ns"] / n)
    for first, second in zip(runs[0]["routes"], runs[1]["routes"], strict=True):
        assert first["artifacts"] == second["artifacts"] and first["observations"] == second["observations"]
        assert {k: v for k, v in first["llmlang"].items() if k != "snapshot"} == {
            k: v for k, v in second["llmlang"].items() if k != "snapshot"}
    for timed in comparison["timing"]:
        values = stats[timed["artifact"], timed["mode"]]
        assert len(values) == timed["samples"] == 10
        assert [min(values), median(values), max(values)] == [timed[k + "_ns"] for k in ("minimum", "median", "maximum")]
    assert observations == 8192 and comparison["cases_per_replay"] == 4096
    directional = data(rev, LIFECYCLE + "DIRECTIONAL-REPLAY-01/")
    provenance = data(rev, LIFECYCLE + "PROVENANCE-ROUTES-01/")
    shared = data(rev, LIFECYCLE + "SHARED-OWNERSHIP-RUNTIME-01/")
    assert directional["directions"] == {"cross_target": 12, "forward": 4, "reexport": 4, "reverse": 4}
    assert set(directional["importer_refusals"]) == {"c", "cpp", "go", "rust"}
    assert len(provenance["trace_hashes_by_source_graph"]) == provenance["graphs"] == 48
    assert provenance["origin_admission_counts"]["transplants"] == 48**2
    assert shared["native_baseline"]["complete_mismatches"] == 0
    return {"replays": 2, "exact_artifacts": 8, "lifecycle_cases": observations, "timing_samples": 160,
            "controlled_same_word_mutations_per_replay": 2, "exact_source_stamps": 12,
            "older_cross_target_routes": directional["directions"]["cross_target"],
            "older_provenance_graphs": 48, "older_serialized_ownership_cases": shared["native_baseline"]["scenarios"]}


def provider_resolution(candidates, target):
    """Rebuild the exhaustive eligible tiers without relying on discovery order."""
    os_name, arch_name = target.split("-", 1)
    eligible = [r for r in candidates if r["arch"] in ("", arch_name) and r["os"] in ("", os_name)]
    ranks = defaultdict(list)
    for row in eligible:
        ranks[bool(row["arch"]) + bool(row["os"])].append(row)
    return sorted(ranks[max(ranks)], key=lambda x: (x["arch"], x["os"]))


def policies():
    rev = PINS["provider-selection-races"]
    folder = PROVIDERS + "PROVIDER-TARGET-ORDER-01/"
    receipt, protocol = data(rev, folder), data(rev, folder, "protocol.json")
    assert receipt["protocol"] == sha(blob(rev, folder + "protocol.json"))
    assert protocol["policies"] == ["current workspace revision", "retained immutable snapshot", "candidate-only reference"]
    query_count = stale = agreements = 0
    dispositions = {}
    for schedule in receipt["results"]:
        assert schedule["revisions"] == [0, 1, 2]
        assert schedule["initial"] == schedule["retained_snapshot"]
        assert schedule["repeat_after_refusal_equal"]
        stale_results = schedule["stale_queries"] + [schedule["stale_change"]]
        assert len(stale_results) == 5 and all(row["code"] == "StaleRevision" for row in stale_results)
        stale += len(stale_results)
        original = {row["target"]: row["selected"][0] for row in schedule["initial"]}
        outcomes = {}
        for phase in ("initial", "first_change", "refreshed_change", "retained_snapshot", "current_snapshot"):
            assert [row["target"] for row in schedule[phase]] == protocol["targets"]
            list_for_phase = []
            for row in schedule[phase]:
                chosen = provider_resolution(row["rows"], row["target"])
                assert chosen == row["selected"]
                unique = len(chosen) == 1
                if unique:
                    assert row["observed"] == [[chosen[0]["impl"], row["contract"], row["version"]]]
                else:
                    assert row["status"] == "ambiguous" and not row["observed"]
                list_for_phase.append([x["value"] for x in chosen])
                if phase in ("first_change", "refreshed_change"):
                    old = original[row["target"]]
                    retained = [old] if old in row["rows"] and old["value"] >= row["lower_bound"] else []
                    assert retained == row["candidate_only"]
                    agrees = unique and retained == chosen
                    assert row["candidate_only_agrees"] == agrees
                    agreements += agrees
                query_count += 1
            outcomes[phase] = list_for_phase
        dispositions[schedule["schedule"]] = outcomes
        query_count += len(schedule["first_change"])
    assert query_count == 48 and stale == 10 and agreements == 6
    original = data(rev, PROVIDERS + "PROVIDER-REVISION-BINDING-01/")
    assert original["stale_row"]["code"] == "Conflict"
    assert original["stale_discovery"]["code"] == original["stale_authoring"]["code"] == "StaleRevision"
    assert original["ambiguous_build"]["code"] == "AmbiguousBinding"
    failure = original["incompatible_publication"]
    provisional = original["provisional_exact"]
    value, = [row["value"] for row in provisional["ranked_table"] if row["impl"] == failure["impl"] and row["axes"] == ["x86_64", "linux"]]
    assert value == failure["witness"]["observed_outcome"]["value"] == 41 < provisional["lower_bound"] == 42
    assert failure["code"] == "VerificationFailed" and failure["kind"] == "provider-guarantee"
    assert [row["returned"] for row in original["native"]] == [42, 44]
    compatibility = data(rev, PROVIDERS + "COMPATIBILITY-EXPLANATION-01/")
    index = data(rev, PROVIDERS + "PERSISTENT-INDEX-01/")
    assert compatibility["checks"] == sum(compatibility["outcomes"].values()) == 3**len(compatibility["facets"])
    assert compatibility["resolution"]["two_certified"] == "ambiguous"
    assert compatibility["resolution"]["unknown_alternative"] == "pending"
    assert index["scenario_count"] == index["protocol_scenarios"] + index["split_controls"] == 35
    implementation = blob(rev, folder + "check.py").decode()
    assert 'cached = [row for tier in ordered for row in tier' in implementation
    assert 'second = apply(second_actor, first, "refresh", second_operations)' in implementation
    assert 'old_view = compare_targets(client, addresses[0], addresses[0], 40)' in implementation
    assert implementation.count('actor.call("apply_change_set"') == 1
    binding_requests = [line.strip() for line in implementation.splitlines() if '"apply_change_set"' in line or '"commit_workspace"' in line]
    return {"queries": query_count, "stale_refusals": stale, "candidate_only_matches": agreements,
            "candidate_only_cases": 16, "runtime_returns": [42, 44], "rejected_provider": value,
            "policies": protocol["policies"], "source_authoring_call_sites": binding_requests,
            "dispositions": dispositions, "historical_index_scenarios": 35,
            "policy_binding_evidence": {"current workspace revision": "actual authoring and publication",
                                        "retained immutable snapshot": "query of existing snapshot",
                                        "candidate-only reference": "offline resolution model"}}


def main():
    audited = exact_registry()
    results = {"contract-clause-mutations": mutations(), "fragment-composition": fragment(),
               "bidirectional-translation": lifecycle(), "provider-selection-races": policies()}
    print(json.dumps({"frozen_rows": audited, "independent_checks": results}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
