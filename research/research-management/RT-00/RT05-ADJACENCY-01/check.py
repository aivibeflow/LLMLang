"""Bind the complete residual RT-05 stratum and audit exact archived claim transfer."""

import csv
from functools import cache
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
RT05 = "research/semantic-representation/RT-05"
RT06 = "research/semantic-representation/RT-06"
RT09 = "research/compiler-and-translation/RT-09"
RT32 = "research/formal-verification/RT-32"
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
    previous_path = f"{RT00}/RT07-ADJACENCY-01/evidence.json"
    predecessor = read(previous_path)
    assert predecessor["baseline"] == PLAN["predecessor_baseline"]
    ledger = predecessor["queue"]
    raw_pairs, raw_cues = [blob(row["path"], LEDGER) for row in ledger["frozen_inputs"]]
    assert [digest(raw) for raw in (raw_pairs, raw_cues)] == [row["sha256"] for row in ledger["frozen_inputs"]]
    pairs = list(map(json.loads, raw_pairs.splitlines()))
    cues = {row["id"]: row for row in map(json.loads, raw_cues.splitlines())}
    pending = set(ledger["remaining_ordinals"])
    original = {i for i, row in enumerate(pairs, 1) if row["state"] == "pending" and row["cues"] == ["adjacency"]}
    all_seen = {row["ordinal"] for row in ledger["dispositions"]}
    assert pending <= original and not pending & all_seen
    assert len(pending) + len(all_seen) + sum(ledger["previous_partition_counts"]) == len(original) == 494
    allowed = {RT05, RT06, RT09, RT32}
    selection = []
    for i in sorted(pending):
        parents = {str(PurePosixPath(path).parent) for path in pairs[i - 1]["paths"]}
        if RT05 in parents and parents <= allowed:
            selection.append(i)
    with (HERE / "review.tsv").open() as file:
        reviews = list(csv.DictReader(file, delimiter="\t"))
    assert [int(row["ordinal"]) for row in reviews] == selection
    dispositions = []
    for row, ordinal in zip(reviews, selection, strict=True):
        pair = pairs[ordinal - 1]
        endpoints, frozen = {}, []
        for label, path in zip(("left", "right"), pair["paths"], strict=True):
            current = anchor(path, tuple(map(int, row[f"{label}_lines"].split("-"))))
            old = identity(path, QUEUE)
            assert current["text"].strip()
            endpoints[label] = {"current": current, "original": old, "changed": current["blob"] != old["blob"]}
        for key in pair["occurrences_by_signal"]["source_target"]:
            cue = cues[key]
            target, = set(pair["paths"]) - {cue["source"]}
            found = anchor(cue["source"], cue["lines"], QUEUE)
            assert target in {row[0] for row in cue["targets"]}
            assert found["blob"] == cue["blob"] and digest(found["text"].encode()) == cue["raw_block_sha256"]
            frozen.append({"id": key, **found})
        assert frozen and row["relation"] in {"complement", "extension"}
        dispositions.append({"ordinal": ordinal, "endpoints": endpoints, "original_cues": frozen,
                             **{key: row[key] for key in ("relation", "affected_claim", "outstanding", "falsifier")}})
    return {"predecessor": identity(previous_path), "frozen_inputs": ledger["frozen_inputs"],
            "selected": dispositions, "remaining_ordinals": sorted(pending - set(selection))}


def reviews():
    roster = (
        ("finite judgments", oracle.finite, (f"{RT05}/public-refinement-pilot/fixtures.json",
                                            f"{RT05}/public-refinement-pilot/results.json")),
        ("observed SPG", oracle.spg, (f"{RT05}/public-refinement-pilot/spg-results.json",)),
        ("generated provider obligations", oracle.generated, (f"{RT05}/PUBLIC-OBLIGATIONS-01/evidence.json",)),
        ("CBOR vectors", oracle.cbor_vectors, (f"{RT05}/CBOR-IDENTITY-VECTORS-01/evidence.json",)),
        ("typed projections", oracle.edge_reuse, (f"{RT05}/TYPED-EDGE-PROJECTIONS-01/evidence.json",)),
        ("action closures", oracle.action_closures, (f"{RT06}/DEPENDENCY-ROLES-01/evidence.json",)),
        ("public export binding", oracle.export_matrix, (f"{RT05}/PUBLIC-EXPORT-BINDING-01/evidence.json",)),
    )
    result = {label: {"sources": list(map(identity, paths)), "independent": check(*map(read, paths))}
              for label, check, paths in roster}
    native = f"{RT05}/CROSS-RUNTIME-I64-01/evidence.json"
    model = f"{RT32}/I64-BYTE-KERNEL-01/evidence.json"
    result["I64 byte subject"] = {"sources": [identity(native), identity(model)],
                                 "independent": oracle.i64(read(native), read(model), digest(blob(native)))}
    declared = read(f"{RT05}/PUBLIC-OBLIGATIONS-01/evidence.json")
    assert declared["runner_sha256"] == identity(f"{RT05}/PUBLIC-OBLIGATIONS-01/check.py")["sha256"]
    return result


def decisions():
    roster = [
        ("draft/adr/019-bidirectional-native-library-abi.md", "Native calls need exact applicable ABI", "## Decision"),
        ("draft/adr/020-immutable-objects-and-implhash-calls.md", "Published exact direct call binding", "## Decision"),
        ("draft/adr/030-per-table-package-dumps.md", "Maintained table package dump profiles", "## Decision"),
        ("draft/adr/082-native-verification-ir-and-vcg.md", "LLMLang owns canonical verification IR and VC generation", "## Decision"),
    ]
    out = []
    for path, boundary, expected_heading in roster:
        text = blob(path).decode().splitlines()
        status, = [i for i, line in enumerate(text, 1) if line.startswith("- **Status**")]
        assert "Accepted" in text[status - 1]
        heading, = [i for i, line in enumerate(text, 1) if line == expected_heading]
        end = min([i for i, line in enumerate(text, 1) if i > heading and line.startswith("## ")] + [len(text) + 1])
        out.append({"status": anchor(path, (status, status)), "decision": anchor(path, (heading, end - 1)),
                    "boundary": boundary})
    return out


def terminology():
    path = f"{RT06}/SEMANTIC-DEPENDENCY-INDEX.md"
    old, current = (blob(path, revision).decode().splitlines() for revision in (QUEUE, BASE))
    edits = [(i, a, b) for i, (a, b) in enumerate(zip(old, current, strict=True), 1) if a != b]
    (line, before, after), = edits
    assert "spelling discrepancy unresolved" in before and "earlier plan" in after and "ADR-020" in after
    assert "ImplHash" in blob("draft/adr/020-immutable-objects-and-implhash-calls.md").decode().splitlines()[0]
    assert "ImplHash" in blob("PLAN.md").decode()
    return {"historical": anchor(path, (line, line), QUEUE), "current": anchor(path, (line, line)),
            "remaining_follow_up": "candidate hash and typed-edge semantics remain scoped independently"}


def main():
    print(json.dumps({"baseline": BASE, "queue": partition(), "checks": reviews(), "decision_sources": decisions(), "terminology": terminology()},
                     indent=2, sort_keys=True, ensure_ascii=False))


if __name__ == "__main__":
    main()
