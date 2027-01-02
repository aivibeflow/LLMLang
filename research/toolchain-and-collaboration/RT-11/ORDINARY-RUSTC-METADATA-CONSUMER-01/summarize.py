"""Independently rederive the bounded Rust metadata consumer comparison."""

import argparse
from hashlib import sha256
import itertools
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
EDITED = ("warm_edited", "fresh_edited")
REFUSALS = {"type_v2_symbols_v1_archive": "E0432",
            **{f"transitive_{route}_with_v1": "E0460" for route in EDITED}}


def same_output(cases, group):
    """Require a nonempty set of computed identities with exactly one value."""
    identities = {(cases[name]["compiled"]["sha256"], cases[name]["compiled"]["bytes"]) for name in group}
    fingerprint, size = identities.pop()
    assert not identities
    return {"sha256": fingerprint, "bytes": size}


def main():
    """Recompute the case matrix and exact usable locator-header comparison."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("evidence", type=Path, nargs="?", default=HERE / "replay.json")
    args = parser.parse_args()
    raw = json.loads(args.evidence.read_bytes())
    prior = HERE.parent / "ORDINARY-RUSTC-INCREMENTAL-01"
    archived_raw = (prior / "replay-37.json").read_bytes()
    assert raw["prior_ledger_sha256"] == sha256(archived_raw).hexdigest()
    archived = json.loads(archived_raw)
    assert raw["source_baseline"] == archived["baseline"]
    assert all(raw["compiler"][key] == archived["tools"]["rustc"][key] for key in ("sha256", "bytes"))
    for name, data in raw["routes"].items():
        assert data == archived["observations"][name]["archive"]
    assert raw["routes"]["warm_edited"] != raw["routes"]["fresh_edited"]

    cases = raw["cases"]
    transitive = [f"transitive_{b}_with_{p}" for b, p in itertools.product(EDITED, repeat=2)]
    paired = {kind: [f"{kind}_{route}" for route in EDITED] for kind in ("type", "direct", "bridge")}
    paired["transitive"] = transitive
    identities = {name: same_output(cases, group) for name, group in paired.items()}
    assert set(cases) == set(itertools.chain.from_iterable(paired.values())) | set(REFUSALS) | {"type_v1_symbols_v1_archive"}
    for name, row in cases.items():
        assert row["source_sha256"] == sha256(row["source"].encode()).hexdigest()
        if name in REFUSALS:
            assert row["exit"] and row["compiled"] is None
            assert [error["code"] for error in row["errors"] if error["code"]] == [REFUSALS[name]]
        else:
            assert row["exit"] == 0 and not row["errors"] and row["compiled"]
    for name in transitive:
        body = name.removeprefix("transitive_")
        bridge, provider = body.split("_with_")
        assert cases[name]["provider"] == raw["routes"][provider]
        assert cases[name]["bridge"] == cases[f"bridge_{bridge}"]["compiled"]
    stdout = {tuple(map(int, cases[name]["stdout"].split(","))) for name in paired["transitive"] + paired["direct"]}
    states, = stdout
    assert states == (0, 0, 7, 0, 0, 7, 1, 2, 7, 0, 0, 7, 1, 2, 7)

    headers = raw["headers"]
    diagnostic = json.loads((prior / "metadata.json").read_bytes())["metadata"]
    for name, header in headers.items():
        assert header["format"] == 9 and header["rustc"] == archived["tools"]["rustc"]["version"]
        assert header["crate"] == "llmlang_native" and header["tuple"] == "x86_64-unknown-linux-gnu"
        for key in ("bytes", "sha256"):
            assert header[key] == diagnostic[name]["sections"][".rmeta"][key]
    warm, fresh = (headers[route] for route in EDITED)
    assert warm["crate_hash"] == fresh["crate_hash"] != headers["warm_base"]["crate_hash"]
    assert warm["sha256"] != fresh["sha256"]
    result = {"positive_cases": len(cases) - len(REFUSALS), "refusals": REFUSALS,
              "distinct_output_per_group": identities, "five_state_tuples": [states[i:i + 3] for i in range(0, len(states), 3)],
              "metadata_delta_bytes": warm["bytes"] - fresh["bytes"],
              "root_offset_delta_bytes": warm["root_offset"] - fresh["root_offset"],
              "v2_hash": warm["crate_hash"], "v1_hash": headers["warm_base"]["crate_hash"],
              "full_archive_equivalence": "refuted under byte comparison",
              "untested_metadata_equivalence": "unknown", "criterion_disposition": "partial"}
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
