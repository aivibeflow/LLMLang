"""Decode the saved candidate wire objects and distinguish actual clean outcomes."""

import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import runpy
import subprocess

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
PRIOR = "research/toolchain-and-collaboration/RT-11/AUTHORIZED-ACTION-TRANSPORT-01/run.py"
ARCHIVE = "libarchive_choice.a"
SELECTED = "members/selected.o"
SPARE = "members/spare.o"
INPUT_ROSTER = {"entry.o", ARCHIVE, "action-tool-profile.json"}


def digest(data):
    return sha256(data).hexdigest()


def verify_wire(classes, candidate):
    """Use official decoders to reconstruct every addressed node and wire key."""
    raw = bytes.fromhex(candidate["action_wire_hex"])
    assert digest(raw) == candidate["action_sha256"]
    action = classes["Action"].FromString(raw)
    command_bytes = bytes.fromhex(candidate["command_wire_hex"])
    assert action.command_digest.hash == digest(command_bytes) == candidate["command_sha256"]
    assert action.command_digest.size_bytes == len(command_bytes)
    command = classes["Command"].FromString(command_bytes)
    assert list(command.arguments) == ["ld", "-r", "--build-id=none", "-t", "-t", "entry.o", ARCHIVE, "-o", "linked.o"]
    assert list(command.output_paths) == ["linked.o"]
    files = {}

    def decode_directory(prefix, ref):
        payload = bytes.fromhex(candidate["directories"][prefix])
        assert digest(payload) == ref.hash and len(payload) == ref.size_bytes
        node = classes["Directory"].FromString(payload)
        assert [row.name for row in node.files] == sorted({row.name for row in node.files})
        assert [row.name for row in node.directories] == sorted({row.name for row in node.directories})
        for row in node.files:
            files[prefix + row.name] = {"sha256": row.digest.hash, "size": row.digest.size_bytes}
        for child in node.directories:
            decode_directory(prefix + child.name + "/", child.digest)

    decode_directory("", action.input_root_digest)
    assert files == candidate["files"]
    return files


def audit(classes, receipt):
    results = receipt["results"]
    assert results["ar_roster"] == [SELECTED, SPARE]
    rows = results["cases"]
    assert set(rows) == set(PROTOCOL["cases"])
    observations = {}
    for label, case in rows.items():
        historical, fresh = case["preserved_thin"], case["clean_thin"]
        assert historical == fresh
        selected_missing = label == "missing-selected"
        if selected_missing:
            assert fresh["exit"] != 0 and "output" not in fresh
            assert SELECTED in "\n".join(fresh["stderr"])
        else:
            expected = [17 if x < 0 else 29 if label == "selected-change" else 11 for x in (-53, -1, 0, 1, 61)]
            assert fresh["values"] == expected and fresh["exit"] == 0
            assert fresh["ld_trace"] == ["entry.o", ARCHIVE, SELECTED]
        reads = fresh["opened"]
        assert {row["path"] for row in reads} == {ARCHIVE, SELECTED}
        assert all(row["opened"] == (row["path"] == ARCHIVE or not selected_missing) for row in reads)
        if case["embedded_regular"]:
            regular = case["embedded_regular"]
            assert regular["exit"] == 0 and regular["output"] == fresh["output"] and regular["values"] == fresh["values"]
            assert regular["opened"] == [{"opened": True, "path": "regular.a"}]
        for label_encoding, wire in case["wire"].items():
            files = verify_wire(classes, wire)
            assert files[ARCHIVE] == results["archive"]
            expected_paths = INPUT_ROSTER.copy()
            if label_encoding in ("full", "selected_only"):
                expected_paths.add(SELECTED)
            if label_encoding == "full":
                expected_paths.add(SPARE)
            assert files.keys() == expected_paths
        observations[label] = {"exit": fresh["exit"], "probe": fresh.get("values"),
                               "output": fresh.get("output"), "opened": reads,
                               "candidate_keys": {name: encoded["action_sha256"] for name, encoded in case["wire"].items()}}
    encodings = {}
    for name in ("container_only", "selected_only", "full"):
        groups = Counter(case["candidate_keys"][name] for case in observations.values() if name in case["candidate_keys"])
        encodings[name] = {"encoded_cases": sum(groups.values()), "equivalence_class_sizes": sorted(groups.values())}
    assert encodings == {
        "container_only": {"encoded_cases": 5, "equivalence_class_sizes": [5]},
        "selected_only": {"encoded_cases": 4, "equivalence_class_sizes": [1, 3]},
        "full": {"encoded_cases": 3, "equivalence_class_sizes": [1, 1, 1]},
    }
    base = observations["baseline"]["output"]
    assert base == observations["unused-change"]["output"] == observations["missing-unused"]["output"]
    assert base != observations["selected-change"]["output"]
    assert len({candidate["command_sha256"] for case in rows.values() for candidate in case["wire"].values()}) == 1
    ordinary = receipt["ordinary"]
    assert ordinary["compatible_member_files_present_during_thin_refusal"]
    assert ordinary["thin_refusal"] == {"code": "BuildFailed", "message": "C import requires a regular static archive"}
    assert ordinary["preview"] == "ASSUMPTIONS_RECORDED"
    first, second = [ordinary["regular_builds"][name] for name in ("baseline", "selected-change")]
    assert first["artifact"] != second["artifact"] and first["installed"] != second["installed"]
    assert [row["native"] for row in (first, second)] == [[17, 11, 11], [17, 29, 29]]
    assert {row["build_verification"] for row in (first, second)} == {"unchecked"}
    return {"cases": observations, "archive": results["archive"], "ordinary": ordinary,
            "encoding_classes": encodings, "reapi": receipt["reapi"]}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("receipt", type=Path)
    parser.add_argument("--checkout", type=Path, required=True)
    parser.add_argument("--archives", type=Path, required=True)
    args = parser.parse_args()
    work = args.checkout.resolve(strict=True)
    program = work / PRIOR
    assert program.read_bytes() == subprocess.check_output(
        ["git", "-C", work, "show", f"{PROTOCOL['baseline']}:{PRIOR}"])
    descriptor = runpy.run_path(str(program))["descriptor"]
    classes, fingerprint, revision = descriptor(args.archives.resolve(strict=True))
    receipt = json.loads(args.receipt.read_text())
    assert receipt["reapi"] == {"schema_sha256": fingerprint, "upstream_revision": revision}
    print(json.dumps(audit(classes, receipt), indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
