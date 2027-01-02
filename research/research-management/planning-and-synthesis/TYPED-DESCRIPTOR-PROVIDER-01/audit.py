"""Derive exact descriptor observations without reusing the subject's transition code."""

import argparse
from collections import Counter
import errno
import gzip
from hashlib import sha256
from itertools import product
import json
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_text())
PRIOR = "research/research-management/planning-and-synthesis/DESCRIPTOR-RENUMBER-INTERACTIONS-01"


def pinned(checkout, path):
    return subprocess.check_output(["git", "-C", checkout, "show", f"{PLAN['baseline']}:{PRIOR}/{path}"])


def derive(source, destination, transfer, provider, mode):
    """Build event results from cursor values and the post-transfer alias map."""
    first, second, vacant = transfer
    contents = source.encode("ascii"), destination.encode("ascii")
    cursor = [0, 0]
    slot_to_file = [0, 1]
    rows = []

    def row(action, slot, *, target=0, status=0, count=-1, value=-1):
        rows.append([action, slot, target, status, count, value])

    def probe(slot):
        row(1, slot, status=errno.EBADF if slot_to_file[slot] is None else 0)

    def read(slot):
        description = slot_to_file[slot]
        if description is None:
            row(2, slot, status=errno.EBADF)
            return
        fragment = contents[description][cursor[description]:cursor[description] + 1]
        cursor[description] += len(fragment)
        row(2, slot, count=len(fragment), value=fragment[0] if fragment else -1)

    def close(slot):
        row(3, slot, status=errno.EBADF if slot_to_file[slot] is None else 0)
        slot_to_file[slot] = None

    probe(0)
    probe(1)
    if vacant:
        close(1)
    read(0)
    status = 0
    releases = 0
    if first not in (0, 1) or second not in (0, 1):
        status = errno.EBADF
    elif first == second and provider == "dup3":
        status = errno.EINVAL
    elif first != second:
        slot_to_file[second] = slot_to_file[first]
        if mode == "move":
            slot_to_file[first] = None
            releases = 1
    row(4, first, target=second, status=status)
    probe(0)
    probe(1)
    read(0)
    read(1)
    close(0)
    read(1)
    close(1)
    probe(0)
    probe(1)
    assert slot_to_file == [None, None]
    return {"events": rows, "file_bytes": [part.hex() for part in contents],
            "offsets": cursor, "provider_calls": [1, releases]}


def normalize(events, wasi=False):
    """Translate only WASI's archived raw bad-descriptor code."""
    return [[op, fd, target, errno.EBADF if wasi and status == 8 else status, count, value]
            for op, fd, target, status, count, value in events]


def evaluate(cases, protocol, earlier, provider, mode):
    counters = Counter()
    differences = []
    archive = earlier[f"linux-x86_64-gcc/{mode}"]
    wasi = earlier["wasm32-clang-node-wasi/move"]
    for (shape, transfer), (name, payload) in product(protocol["request_shapes"].items(),
                                                     protocol["payload_ascii"].items()):
        raw = cases[shape][name]
        oracle = derive(payload, protocol["destination_ascii"], transfer, provider, mode)
        assert raw == oracle, (provider, mode, shape, name, raw, oracle)
        counters["oracle_matches"] += 1
        counters["typed_releases"] += raw["provider_calls"][1]
        archived = archive[shape][name]
        if (raw["events"], raw["offsets"], raw["file_bytes"]) == (
            archived["events"], archived["parent_offsets"], archived["file_bytes"]
        ):
            counters["exact_linux_trace_matches"] += 1
        else:
            counters["exact_linux_trace_differences"] += 1
            assert provider == "dup3" and shape == "self"
            diff = [(new, old) for new, old in zip(raw["events"], archived["events"], strict=True) if new != old]
            assert diff == [([4, 0, 0, errno.EINVAL, -1, -1], [4, 0, 0, 0, -1, -1])]
            differences.append({"shape": shape, "payload": name, "transfer_status": [0, errno.EINVAL]})
        if mode == "move":
            guest = wasi[shape][name]
            if (raw["events"], raw["offsets"], raw["file_bytes"]) == (
                normalize(guest["events"], True), guest["parent_offsets"], guest["file_bytes"]
            ):
                counters["archived_wasi_normalized_matches"] += 1
            else:
                counters["archived_wasi_normalized_differences"] += 1
                assert shape == "vacant_target" or shape == "self" and provider == "dup3"
    return {"counts": dict(counters), "current_provider_difference_witnesses": differences}


def reject_mutation():
    sample = derive("ABCD", "wxyz", (0, 1, False), "dup2", "move")
    alternative = derive("ABCD", "wxyz", (0, 1, False), "dup2", "duplicate")
    fields = ["events", "offsets", "provider_calls"]
    assert all(sample[field] != alternative[field] for field in fields)
    return {"owner_preserved_control_detected_at": fields}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("receipt", type=Path)
    parser.add_argument("--checkout", type=Path, required=True)
    args = parser.parse_args()
    previous = pinned(args.checkout, "raw-observation.json.gz")
    common = pinned(args.checkout, "protocol.json")
    native = json.loads(args.receipt.read_text())
    assert sha256(previous).hexdigest() == native["source_inputs"]["raw-observation.json.gz"]
    assert sha256(common).hexdigest() == native["source_inputs"]["protocol.json"]
    protocol = json.loads(common)
    earlier = json.loads(gzip.decompress(previous))["lanes"]
    results = {}
    for provider in ("dup2", "dup3"):
        by_optimization = native["results"][provider]["variants"]
        assert by_optimization["0"] == by_optimization["3"]
        answers = {}
        for level, variant in by_optimization.items():
            assert variant["verification_status"] == "unchecked"
            assert variant["native_imports"] == sorted([f"study_{provider}", "study_release", "study_event_count"])
            answers[level] = {mode: evaluate(cases, protocol, earlier, provider, mode)
                              for mode, cases in variant["cases"].items()}
        results[provider] = answers
    control = native["results"]["dup2"]["provenance"]["move_control"]
    assert control == {"authoring_revision": 1, "compiled": "BuildFailed",
                       "native_diagnostic": "moved value", "executed": False}
    first, second = [native["results"][provider]["provenance"] for provider in ("dup2", "dup3")]
    assert first["identities"]["duplicate"] != second["identities"]["duplicate"]
    assert first["bodies"]["transfer"]["canonicalBody"] == second["bodies"]["transfer"]["canonicalBody"]
    print(json.dumps({"revision": PLAN["baseline"], "results": results, "controls": reject_mutation(),
                      "ordinary_typed_move_refusal": control}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
