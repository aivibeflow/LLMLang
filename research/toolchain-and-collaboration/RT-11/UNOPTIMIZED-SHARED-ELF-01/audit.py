"""Independently recompute the material ELF comparison from the archived spans."""
from argparse import ArgumentParser
from hashlib import sha256
import json
from pathlib import Path


def audit(raw, source):
    artifacts = raw["artifacts"]
    assert len(artifacts) == 20
    assert {record["source_sha256"] for record in artifacts.values()} == {sha256(source).hexdigest()}
    assert {record["native"] for record in artifacts.values()} == {41}
    assert len({record["header_sha256"] for record in artifacts.values() if "header_sha256" in record}) == 1
    summary = {}
    for name, row in raw["comparisons"].items():
        profile, pair = name.split("/")
        first, second = pair.split(":")
        records = [artifacts[f"{profile}/{label}"] for label in (first, second)]
        left, right = [record["elf"] for record in records]
        assert row["equal"] == (left["sha256"] == right["sha256"])
        assert row["same_build_id"] == (left["build_id"] == right["build_id"])
        assert left["bytes"] == right["bytes"]
        assert left["load_extents"] == right["load_extents"] and row["same_load_extents"]
        assert row["left_unpaired_bytes"] == row["right_unpaired_bytes"] == 0
        differing = {}
        for span in row["paired_changed_spans"]:
            a, b = bytes.fromhex(span["left_hex"]), bytes.fromhex(span["right_hex"])
            assert len(a) == len(b) > 0
            for step, (old, new) in enumerate(zip(a, b)):
                pos = span["offset"] + step
                assert 0 <= pos < left["bytes"] and pos not in differing and old != new
                differing[pos] = old, new
        assert len(differing) == row["paired_differing_bytes"]
        assert row["equal"] == (not differing)
        counts = []
        for artifact in (left, right):
            counts.append([sum(begin <= i < begin + extent for i in differing)
                           for begin, extent, *_ in artifact["load_extents"]])
        assert counts == row["changed_positions_by_load_segment"]
        assert all(sum(loaded) == len(differing) for loaded in counts)
        check_sections = []
        for a, b in zip(left["sections"], right["sections"], strict=True):
            assert all(a[k] == b[k] for k in ("name", "offset", "size", "nobits", "allocated"))
            changed = a["sha256"] != b["sha256"]
            contains_change = any(a["offset"] <= pos < a["offset"] + a["size"] for pos in differing)
            assert changed == (contains_change and not a["nobits"])
            if changed:
                check_sections.append(a["name"])
        assert sorted(check_sections) == row["changed_sections"]
        if profile == "unoptimized":
            path_bytes = [record.get("literal_path", record.get("source")).encode() for record in records]
            literal_left, literal_right = [record["literal_source_locations"] for record in records]
            assert literal_left == literal_right == [{"offset": 8192, "sections": [".rodata"]}]
            assert len(path_bytes[0]) == len(path_bytes[1])
            note = next(section for section in left["sections"] if section["name"] == ".note.gnu.build-id")
            expected = {}
            for offset, payloads in ((8192, path_bytes), (note["offset"] + 16, [
                bytes.fromhex(left["build_id"]), bytes.fromhex(right["build_id"]),
            ])):
                expected.update({offset + i: (a, b) for i, (a, b) in enumerate(zip(*payloads)) if a != b})
            assert differing == expected
        else:
            assert not any(record["literal_source_locations"] for record in records)
        summary[name] = {"equal": row["equal"], "differing_bytes": len(differing),
                         "loaded_differing_bytes": sum(counts[0]), "sections": sorted(check_sections)}
    return {"source_sha256": sha256(source).hexdigest(), "source_bytes": len(source),
            "snapshot": raw["snapshot"], "observed_artifacts": len(artifacts),
            "observed_equal_return": 41, "comparisons": summary,
            "literal_source_counts": {name: len(row["literal_source_locations"]) for name, row in artifacts.items()}}


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("seed37", type=Path)
    parser.add_argument("seed91", type=Path)
    parser.add_argument("source", type=Path)
    args = parser.parse_args()
    source = args.source.read_bytes()
    rows = [audit(json.loads(path.read_bytes()), source) for path in (args.seed37, args.seed91)]
    assert rows[0]["snapshot"] == rows[1]["snapshot"]
    for row in rows:
        for name, comparison in row["comparisons"].items():
            expected_difference = name in (
                "unoptimized/first:second", "unoptimized/base:source", "unoptimized/base:both",
            )
            assert comparison["equal"] != expected_difference
    print(json.dumps({"37": rows[0], "91": rows[1]}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
