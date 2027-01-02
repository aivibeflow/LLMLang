"""Cross-check exact consumer locations and negative controls in two recorded runs."""

import argparse
import json
from pathlib import Path
import re

CONSUMERS = ("gnu", "llvm")
ORDINARY = ("gnu_initial", "gnu_repeat", "gnu_fresh", "llvm_retained", "llvm_fresh")
DIRECT = ("direct_gnu_1", "direct_gnu_2", "direct_llvm_1", "direct_llvm_2")


def project(rows):
    """Extract a comparison across the two independent display conventions."""
    return [(row["file"], row["line"], re.sub(r"::h[0-9a-f]{16}$", "", row["function"])) for row in rows]


def recompute(data):
    """Recompute lookup, closure checks and all available location denominators."""
    rows = data["ordinary_and_direct"]
    assert set(rows) == {*ORDINARY, *DIRECT}
    line_observations = {}
    counts = {"primary_locations": 0, "explicit_sidecar_locations": 0,
              "negative_lookup_attempts": 0, "negative_resolved_locations": 0}
    for label, cell in rows.items():
        scopes = cell["symbols"]
        assert len(scopes) == 11
        prescribed = sorted({address for scope in scopes
                             for address in (scope["address"], scope["address"] + scope["size"] // 2)})
        assert prescribed == cell["addresses"] and len(prescribed) == 21
        assert cell["delivery"]["outcome"] == [0, "Hello, world!\n", ""]
        for consumer in CONSUMERS:
            reference = cell["reference"][consumer]
            primary = cell["matched"][consumer]
            sidecar = cell["sidecar_explicit"][consumer]
            assert reference == primary == sidecar
            assert all(location["file"] == "package.rs" and location["line"] > 0
                       for location in reference["locations"])
            counts["primary_locations"] += len(primary["locations"])
            counts["explicit_sidecar_locations"] += len(sidecar["locations"])
        left, right = (cell["matched"][consumer]["locations"] for consumer in CONSUMERS)
        assert left != right and project(left) == project(right)
        line_observations[label] = {"addresses": prescribed, "symbols": scopes, "locations": project(left)}
    for packager, controls in data["negative_controls"].items():
        paired = rows[f"direct_{packager}_2"]
        other = rows["direct_llvm_2" if packager == "gnu" else "direct_gnu_2"]
        assert set(controls) == {"missing", "crossed"}
        for mode, control in controls.items():
            assert control["runtime"] == paired["delivery"]["outcome"]
            assert control["companion_name"] == paired["delivery"]["debuglink"]["name"]
            assert control["embedded_crc"] == paired["delivery"]["debuglink"]["crc32"]
            assert not control["companion_identity_matched"]
            if mode == "crossed":
                assert control["present_sha256"] == other["delivery"]["debug"]["sha256"]
                assert control["present_crc"] == other["delivery"]["debuglink"]["crc32"]
                assert control["present_crc"] != control["embedded_crc"]
                assert paired["unstripped"] == other["unstripped"]
                assert paired["delivery"]["text_sha256"] == other["delivery"]["text_sha256"]
            else:
                assert control["present_sha256"] is None and control["present_crc"] is None
            for consumer in CONSUMERS:
                observations = control["observed"][consumer]["locations"]
                assert len(observations) == len(paired["addresses"])
                counts["negative_lookup_attempts"] += len(observations)
                resolved = sum(row["line"] > 0 for row in observations)
                assert resolved == 0
                counts["negative_resolved_locations"] += resolved
    assert set(data["negative_controls"]) == set(CONSUMERS)
    return {"counts_per_seed": counts, "matched_locations": line_observations}


def main():
    """Compare reproduced workload and line/function outcomes across seeds."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("first", type=Path)
    parser.add_argument("second", type=Path)
    args = parser.parse_args()
    first, second = (json.loads(path.read_text()) for path in (args.first, args.second))
    for field in ("baseline", "sources", "inputs", "request", "server", "rustc", "objcopy", "consumers"):
        assert first[field] == second[field]
    assert (first["seed"], second["seed"]) == ("37", "91")
    summary = recompute(first)
    assert summary == recompute(second)
    print(json.dumps(summary, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
