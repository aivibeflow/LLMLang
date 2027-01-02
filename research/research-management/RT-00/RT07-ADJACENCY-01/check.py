"""Bind the complete residual RT-07 stratum and audit exact archived claim transfer."""

from collections import Counter
import csv
from functools import cache
import gzip
from hashlib import sha256
import json
from pathlib import Path, PurePosixPath
import subprocess

import oracle

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
BASE = PLAN["baseline"]
QUEUE = PLAN["original_queue"]
LEDGER = PLAN["queue_ledger"]
RT00 = "research/research-management/RT-00"
RT07 = "research/formal-verification/RT-07"
URL = "https://github.com/aivibeflow/LLMLang/blob"


def git(*args, input=None):
    return subprocess.run(["git", *args], input=input, capture_output=True, check=True).stdout


@cache
def blob(path, revision=BASE):
    return git("show", f"{revision}:{path}")


def digest(raw):
    return sha256(raw).hexdigest()


@cache
def identity(path, revision=BASE):
    data = blob(path, revision)
    name = git("rev-parse", f"{revision}:{path}").decode().strip()
    assert name == git("hash-object", "--stdin", input=data).decode().strip()
    return {"path": path, "revision": revision, "blob": name, "sha256": digest(data)}


def read(path):
    return json.loads(blob(path))


def anchor(path, limits, revision=BASE):
    start, end = limits
    lines = blob(path, revision).decode().splitlines()
    assert 1 <= start <= end <= len(lines)
    return identity(path, revision) | {"lines": [start, end], "text": "\n".join(lines[start - 1:end]),
                                      "url": f"{URL}/{revision}/{path}#L{start}-L{end}"}


def partition():
    inputs = [f"{RT00}/{folder}/evidence.json" for folder in
              ("SCENARIO-ADJACENCY-01", "TOOLCHAIN-ADJACENCY-01", "LANGUAGE-ADJACENCY-01", "RT13-ADJACENCY-01")]
    scenario, toolchain, language, rt13 = map(read, inputs)
    r43, r46 = language["adjacency"], rt13["queue"]
    previous = [set(map(int, scenario["reviews"])), {int(row["ordinal"]) for row in toolchain["relations"]["rows"]},
                {int(row["ordinal"]) for row in r43["reviewed"]}, {int(row["ordinal"]) for row in r46["currently_resolved"]}]
    assert list(map(len, previous)) == [83, 18, 24, 12] and len(set.union(*previous)) == 137
    paths = [f"{RT00}/SUPERSESSION-CONTRADICTION-01/{name}.jsonl" for name in ("pairs", "occurrences")]
    raw_pairs, raw_cues = [blob(path, LEDGER) for path in paths]
    assert r43["frozen_queue"] == r46["frozen_queue"] == QUEUE
    assert r43["ledger_commit"] == LEDGER and rt13["baseline"] == PLAN["r46_baseline"]
    assert {key: digest(raw) for key, raw in (("pairs", raw_pairs), ("occurrences", raw_cues))} == {key: r43["input_digests"][key] for key in ("pairs", "occurrences")}
    pairs = list(map(json.loads, raw_pairs.splitlines()))
    cues = {row["id"]: row for row in map(json.loads, raw_cues.splitlines())}
    frozen = {i for i, row in enumerate(pairs, 1) if row["state"] == "pending" and row["cues"] == ["adjacency"]}
    assert len(frozen) == 494 and set.union(*previous) <= frozen
    assert frozen - set.union(*previous[:3]) == set(r43["retained_outside"])
    pending = frozen - set.union(*previous)
    assert pending == set(r46["remaining_no_reading"])
    selection = [i for i in sorted(pending) if all(PurePosixPath(path).parent == PurePosixPath(RT07)
                                                   for path in pairs[i - 1]["paths"])]
    with (HERE / "review.tsv").open() as file:
        reviews = list(csv.DictReader(file, delimiter="\t"))
    assert [int(row["ordinal"]) for row in reviews] == selection
    dispositions = []
    for row, ordinal in zip(reviews, selection, strict=True):
        pair = pairs[ordinal - 1]
        endpoints, original_cues = {}, []
        for side, path in zip(("left", "right"), pair["paths"], strict=True):
            limits = tuple(map(int, row[f"{side}_lines"].split("-")))
            current = anchor(path, limits)
            assert current["text"].strip()
            prior = identity(path, QUEUE)
            endpoints[side] = {"current": current, "original": prior, "changed": prior["blob"] != current["blob"]}
        for key in pair["occurrences_by_signal"]["source_target"]:
            cue = cues[key]
            other, = set(pair["paths"]) - {cue["source"]}
            found = anchor(cue["source"], cue["lines"], QUEUE)
            assert other in {value[0] for value in cue["targets"]}
            assert found["blob"] == cue["blob"] and digest(found["text"].encode()) == cue["raw_block_sha256"]
            original_cues.append({"id": key, **found})
        assert original_cues
        assert row["relation"] in {"complement", "extension", "historical_extension"}
        dispositions.append({"ordinal": ordinal, "endpoints": endpoints, "original_cues": original_cues,
                             **{k: row[k] for k in ("relation", "affected_claim", "outstanding", "falsifier")}})
    return {"prior_inputs": [identity(path) for path in inputs],
            "frozen_inputs": [identity(path, LEDGER) for path in paths], "previous_partition_counts": list(map(len, previous)),
            "original_pair_count": len(frozen), "dispositions": dispositions,
            "remaining_ordinals": sorted(pending - set(selection))}


def semantic_archives():
    subjects = {"NONDETERMINISTIC-REFINEMENT-01": oracle.nondeterminism,
                "JOINT-OBSERVATION-REFINEMENT-01": oracle.observations,
                "SEQUENTIAL-CONTRACTS-01": oracle.sequence, "RECOVERY-CONTRACTS-01": oracle.recovery,
                "DECLARED-OBSERVATIONS-01": oracle.declared, "CONTROL-SEMANTIC-ACCOUNTS-01": oracle.finite_control}
    out = {}
    for experiment, check in subjects.items():
        root = f"{RT07}/{experiment}"
        path = f"{root}/evidence.json"
        data = read(path)
        hashes = data.get("sources_sha256", data.get("source_sha256"))
        inputs = {file: identity(f"{root}/{file}") for file in (hashes or {}) if "/" not in file}
        for file, record in inputs.items():
            assert record["sha256"] == hashes[file]
        out[experiment] = {"source": identity(path), "source_files": inputs, "independent": check(data)}
    return out


def logos_chronology():
    folder = f"{RT07}/LOGOS-VERDICT-PROOF-01"
    old_path, new_path, names_path = (f"{folder}/{name}" for name in
                                      ("build-provenance.json", "rebuild-evidence.json", "evidence.json"))
    old, new, names = map(read, (old_path, new_path, names_path))
    origin = f"{RT07}/LOGOS-NATIVE-AXIOM-ORIGINS-01"
    archive, summary = f"{origin}/origins.json.gz", f"{origin}/summary.json"
    origins_raw = gzip.decompress(blob(archive))
    origins, linked = json.loads(origins_raw), read(summary)
    assert digest(origins_raw) == linked["raw_sha256"] and digest(blob(archive)) == linked["archive_sha256"]
    for field in ("lean_revision", "logos_revision", "mathlib_revision", "api_correct_source_sha256",
                  "api_correct_olean_sha256", "verification_jobs"):
        assert old[field] == new[field]
    assert len(new["rule_batch_jobs"]) == old["successful_rule_batches"] == new["successful_rule_batches"]
    assert {row["batch"] for row in new["rule_batch_jobs"]} == set(range(1, 615))
    assert all(row["reported_jobs"] > 0 for row in new["rule_batch_jobs"])
    assert new["verification_jobs"] == 1900 and new["nonvacuity_build_jobs"] > 0
    assert origins["compiled_api"] == linked["compiled_api"]
    assert origins["compiled_api"]["olean_sha256"] == old["api_correct_olean_sha256"]
    assert origins["compiled_api"]["module_source_sha256"] == old["api_correct_source_sha256"]
    standard, native = (set(names[key]) for key in ("standard_axioms", "verdict_native_axioms"))
    witness = set(names["witness_native_axioms"])
    assert len(native) == len(names["verdict_native_axioms"]) == 2118 and len(standard) == 3
    assert not native & standard and len(witness) == 1 and witness <= native
    assert set(origins["declarations"]) == native | standard and not any("sorryAx" in name for name in native | standard)
    assert native and not linked["policies"]["strict_standard_only"] and linked["policies"]["exact_archive_identity_match"]
    modules = Counter(origins["declarations"][name]["module"] for name in native)
    assert modules == {k: v["native_axioms"] for k, v in origins["module_inputs"].items()}
    for theorem, record in names["theorems"].items():
        local = witness if theorem == "Smtm.model_wf_nonvacuous" else native
        full_names = "\n".join(sorted(standard | local)) + "\n"
        assert record == new["theorems"][theorem]
        assert record == {"total_axioms": len(standard | local), "native_decide_axioms": len(local),
                          "set_sha256": digest(full_names.encode())}
    assert names["lean_stdout_sha256"] == new["lean_stdout_sha256"]
    later = f"{RT07}/RT-07-LOGOS-VERDICT-PROOF-2026-11-25.md"
    return {"source": anchor(later, (22, 40)), "receipts": list(map(identity, (old_path, new_path, names_path, archive, summary))),
            "proof_source_sha256": old["api_correct_source_sha256"], "proof_artifact_sha256": old["api_correct_olean_sha256"],
            "rule_batches": len(new["rule_batch_jobs"]), "verification_jobs": new["verification_jobs"],
            "nonvacuity_jobs": new["nonvacuity_build_jobs"], "native_axioms": len(native), "standard_axioms": len(standard),
            "native_origin_modules": len(modules), "exact_archive_identity": True, "standard_axioms_only": False}


def dafny_scopes():
    pairs = (("P02-SIGNED-LOOP", "P02-NATIVE-SEARCH", "cases"), ("P03-ORDERED-PASSES", "P03-NATIVE-SORT", "variants"),
             ("P04-ARENA-PROOF", "P04-NATIVE-LINK", "variants"), ("P05-ARENA-PROOF", "P05-NATIVE-TREE", "runs"))
    output = {}
    for proof, native, collection in pairs:
        proof_path, native_path = (f"{RT07}/DAFNY-{name}-01/evidence.json" for name in (proof, native))
        verified, observed = read(proof_path)["subjects"], read(native_path)[collection]
        assert verified.keys() <= observed.keys()
        rows = {}
        for variant, proof_subject in verified.items():
            native_subject = observed[variant]["subject"]
            implementation = native_subject["boundary"]["implementation_hash"]
            assert implementation == proof_subject["implementation"] and implementation in native_subject["identities"].values()
            proof_status = proof_subject.get("status", proof_subject.get("conditional_status"))
            assert proof_status == native_subject["status"] == "ASSUMPTIONS_RECORDED"
            assert native_subject["boundary"]["status"] == "ASSUMED"
            if "typed_subject_sha256" in proof_subject:
                assert proof_subject["typed_subject_sha256"] == native_subject["subject_sha256"]
            else:
                assert proof_subject["reported_source_sha256"] == native_subject["source_sha256"]
            rows[variant] = {"implementation": implementation, "admission": proof_status,
                             "primitive_status": native_subject["boundary"]["status"]}
        output[proof] = {"sources": [identity(proof_path), identity(native_path)], "matched": rows,
                         "native_only": sorted(observed.keys() - verified.keys())}
    accept_path = f"{RT07}/DAFNY-ACCEPTANCE-01/evidence.json"
    runs = read(accept_path)["observations"]
    assert len({(row["solver"], row["case"], row["variant"]) for row in runs}) == len(runs) == 26
    assert all((row["exit"] == 0) == (row["errors"] == 0) for row in runs)
    counts = Counter("verified" if row["exit"] == 0 else "refuted" for row in runs)
    assert counts == {"verified": 16, "refuted": 10}
    return {"exact_native_subjects": sum(len(row["matched"]) for row in output.values()), "native_scopes": output,
            "reference_outcomes": counts, "acceptance": identity(accept_path)}


def main():
    print(json.dumps({"baseline": BASE, "queue": partition(), "semantic_sources": semantic_archives(),
                      "logos_chronology": logos_chronology(), "dafny_scopes": dafny_scopes()},
                     indent=2, sort_keys=True, ensure_ascii=False))


if __name__ == "__main__":
    main()
