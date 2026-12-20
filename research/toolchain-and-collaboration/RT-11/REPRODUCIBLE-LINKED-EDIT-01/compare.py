"""Recompute invalidation, exact output matches and independently bounded DWARF joins."""

import argparse
from hashlib import sha256
import json
from pathlib import Path

PROFILES = ("default", "delivery", "split_debug")
PHASES = ("base", "base_repeat", "edited", "edited_repeat", "edited_empty")
SECTIONS = (".debug_info.dwo", ".debug_abbrev.dwo", ".debug_loc.dwo", ".debug_str_offsets.dwo")
OLD_REFUSAL = {"exit": 0, "codes": []}
NEW_REFUSAL = {"exit": 1, "codes": ["E0425"]}
OUTPUT = "[0, 0, 7, 0, 0, 7, 1, 2, 7, 0, 0, 7, 1, 2, 7]"


def products(rows):
    """Index by existing cache identity while preserving physical and byte measurements."""
    by_name = {}
    for entry in rows:
        path = Path(entry["path"])
        assert path.name not in by_name and path.suffix in {".o", ".bc"}
        by_name[path.name] = tuple(entry[key] for key in ("device", "inode", "bytes", "mtime_ns", "sha256"))
    return by_name


def locality(case):
    old, current = (products(case[label]) for label in ("before", "after"))
    reuse = {key for key, value in current.items() if old.get(key) == value}
    invalidated = set(old) - reuse
    created = set(current) - reuse
    return {"retained": sorted(reuse), "invalidated": sorted(invalidated), "new": sorted(created)}


def debug_join(row):
    """Check contribution bounds as well as membership of every split caller CU."""
    packed = row["companion"]["readelf"]
    skeleton = row["skeleton_readelf"]
    assert packed["exit"] == skeleton["exit"] == 0
    assert skeleton["diagnostics"] == {}
    assert len(packed["diagnostics"]) == 1
    diagnostic, count = next(iter(packed["diagnostics"].items()))
    assert diagnostic.endswith("the .debug_addr section is missing") and count == 35
    split_units = packed["unit_dwo_ids"]
    assert len(split_units) == len(set(split_units)) == packed["compilation_units"] == 4
    assert skeleton["unit_dwo_ids"] == split_units and skeleton["compilation_units"] >= len(split_units)
    index = packed["cu_index"]
    assert set(index["offsets"]) == set(index["sizes"]) == set(split_units)
    for i, section in enumerate(SECTIONS):
        file_size = row["companion"]["sections"][section]["bytes"]
        ranges = sorted((index["offsets"][unit][i], index["sizes"][unit][i]) for unit in split_units)
        end = 0
        for start, size in ranges:
            assert end == start and size > 0 and start + size <= file_size
            end = start + size
        assert end == file_size
    assert row["sections"][".debug_addr"]["bytes"] > 0
    return {"matched_split_dwo_ids": split_units, "bounded_index_cells": len(SECTIONS) * len(split_units),
            "address_section": row["sections"][".debug_addr"], "standalone_dwp_address_warnings": count}


def compare_profile(name, result, consumer_source, bridge):
    cases = result["cases"]
    assert set(cases) == set(PHASES)
    observed = {}
    for phase in PHASES:
        row = cases[phase]
        assert row["exit"] == 0 and not row["compiler_stderr"] and not row["compiler_stdout"]
        version = "1" if phase in {"base", "base_repeat"} else "2"
        assert row["inputs"]["consumer.rs"]["sha256"] == sha256(consumer_source.encode()).hexdigest()
        assert {key: row["inputs"][key] for key in bridge[version]["inputs"]} == bridge[version]["inputs"]
        assert row["exec"] == f"{version} {OUTPUT}" and row["compiler_ns"] > 0
        assert row["command"] == cases["base"]["command"]
        assert len(row["after"]) == 8
        units = locality(row)
        retained = {ext: sum(item.endswith(ext) for item in units["retained"]) for ext in (".o", ".bc")}
        expected = {"base": 0, "base_repeat": 4, "edited": 3, "edited_repeat": 4, "edited_empty": 0}[phase]
        assert retained == {".o": expected, ".bc": expected}
        if phase == "edited":
            assert len(units["invalidated"]) == len(units["new"]) == 2
        observed[phase] = units | {"retained_by_kind": retained, "compiler_ns": row["compiler_ns"]}
    assert result["optional_api"] == {"base": OLD_REFUSAL, "edited": NEW_REFUSAL, "edited_empty": NEW_REFUSAL}
    base, warm, repeat, clean = (cases[label] for label in ("base", "edited", "edited_repeat", "edited_empty"))
    assert base["whole"] == cases["base_repeat"]["whole"]
    assert warm["whole"] == repeat["whole"]
    assert warm["sections"][".text"] == clean["sections"][".text"] != base["sections"][".text"]
    assert warm["sections"].keys() == clean["sections"].keys()
    changes = [name for name in sorted(warm["sections"]) if warm["sections"][name] != clean["sections"][name]]
    matches = warm["whole"] == clean["whole"]
    omitted = (".symtab", ".strtab", ".note.gnu.build-id")
    assert matches == (name == "delivery")
    if matches:
        assert not changes and all(key not in warm["sections"] for key in omitted)
    else:
        assert set(changes) == set(omitted)
    debug = None
    if name == "split_debug":
        assert all(case["companion"]["whole"] == warm["companion"]["whole"] for case in cases.values())
        assert all(case["companion"]["sections"] == warm["companion"]["sections"] for case in cases.values())
        debug = debug_join(warm)
        assert debug == debug_join(repeat) == debug_join(clean)
    return {"physical_products_and_cost": observed, "whole_equal": matches, "different_file_backed_sections": changes,
            "whole_artifact_identities": {phase: cases[phase]["whole"] for phase in PHASES},
            "identical_edited_text": warm["sections"][".text"],
            "debug": debug, "dwp": warm["companion"]["whole"] if debug else None}


def compare(first, second):
    assert (first["seed"], second["seed"]) == ("37", "91")
    for key in ("baseline", "pins", "tools", "tool_versions", "bridge", "consumer_source", "optional_source"):
        assert first[key] == second[key]
    per_seed = {}
    for observed in (first, second):
        assert set(observed["profiles"]) == set(PROFILES)
        per_seed[observed["seed"]] = {
            name: compare_profile(name, observed["profiles"][name], observed["consumer_source"], observed["bridge"])
            for name in PROFILES
        }
    for profile in PROFILES:
        left, right = (data[profile] for data in per_seed.values())
        expected = set(left) - {"physical_products_and_cost"}
        assert {k: left[k] for k in expected} == {k: right[k] for k in expected}
    return per_seed


def chart(seeds):
    """Draw paired first-edited and empty-cache latencies for each seed/profile."""
    values = []
    for profile in PROFILES:
        for seed in ("37", "91"):
            times = seeds[seed][profile]["physical_products_and_cost"]
            values.append((profile, seed, times["edited"]["compiler_ns"] / 1e6,
                           times["edited_empty"]["compiler_ns"] / 1e6))
    limit = 25 * (1 + int(max(max(a, b) for _, _, a, b in values) // 25))
    lines = ['<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 740 250" role="img" aria-labelledby="t d">',
             '<title id="t">Compiler elapsed time for the edited dependency</title>',
             '<desc id="d">Each row shows a paired observation. Circle means retained cache. Square means empty cache.</desc>',
             '<rect width="740" height="250" fill="white"/>',
             '<g font-family="sans-serif" font-size="14" fill="#213846">',
             '<text x="24" y="24">Rust compiler elapsed (ms) · retained cache circle · empty cache square</text>']
    for index, (profile, seed, warm, clean) in enumerate(values):
        y = 50 + 28 * index
        a, b = (186 + 510 * value / limit for value in (warm, clean))
        lines.extend([f'<text x="24" y="{y+4}">{profile.replace("_", " ")} · {seed}</text>',
                      f'<path d="M186 {y}h510" stroke="#b5bbc2"/>',
                      f'<circle cx="{a:.2f}" cy="{y}" r="5" fill="#166783"><title>{warm:.3f} ms</title></circle>',
                      f'<rect x="{b-4:.2f}" y="{y-4}" width="8" height="8" fill="#b74d20"><title>{clean:.3f} ms</title></rect>'])
    lines.append(f'<text x="186" y="233">0</text><text x="696" y="233" text-anchor="end">{limit} ms</text>')
    return "\n".join(lines + ["</g></svg>", ""])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("first", type=Path)
    parser.add_argument("second", type=Path)
    parser.add_argument("--svg", type=Path)
    args = parser.parse_args()
    sources = [path.read_bytes() for path in (args.first, args.second)]
    data = compare(*(json.loads(source) for source in sources))
    if args.svg:
        args.svg.write_text(chart(data))
    print(json.dumps({"seeds": data, "raw_sha256": [sha256(source).hexdigest() for source in sources],
                      "original_criterion": "open"}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
