"""Independently recompute the local-proof and provider-admission comparison."""

import argparse
import json
from pathlib import Path


def normalize(raw):
    """Retain exact source and policy outcomes while leaving fresh snapshot-bound IDs in the raw ledger."""
    routes = {}
    queries = set()
    for version, row in raw["versions"].items():
        provider = row["provider"]
        selections = provider["selections"]
        delegated = [entry for entry in selections if entry["delegated"]]
        exceptional = [entry for entry in selections if entry["binding_scope"] != ["", ""]]
        assert len(selections) == raw["independently_checked_targets"] == 14
        assert len({tuple(entry["target"]) for entry in selections}) == 14
        assert len(exceptional) == 1 and exceptional[0]["target"] == ["aarch64", "macos"]
        assert exceptional[0]["independent_value"] == 81
        assert all(entry["independent_value"] == 37 for entry in selections if entry not in exceptional)
        assert row["local_status"] == "VERIFIED" and set(row["local_roles"].values()) == {"verified"}
        queries.add(row["local_query_sha256"])
        if version == "2":
            assert delegated == exceptional
            assert row["terminal_status"] == row["publication"] == "UnsupportedProfile"
            assert not row["recorded"] and row["published_run_count"] == 0
        else:
            assert not delegated and row["terminal_status"] == "VERIFIED"
            assert row["publication"] == "published" and row["published_run_count"] == 4
            assert {item["kind"] for item in row["recorded"]} == {"body_conformance", "public_refinement"}
        routes[version] = {
            "caller": row["caller"], "goal": row["goal"], "interface": provider["interface"],
            "required_contract": provider["required_contract"], "target_count": len(selections),
            "default_count": len(selections) - len(exceptional), "overrides": len(exceptional),
            "delegated_roots": len(delegated), "published_run_count": row["published_run_count"],
            "terminal_status": row["terminal_status"], "publication": row["publication"],
        }
    assert len({row["caller"] for row in routes.values()}) == len({row["goal"] for row in routes.values()}) == 1
    assert len({row["interface"] for row in routes.values()}) == len({row["required_contract"] for row in routes.values()}) == 1
    assert len({row["provider"]["provider_snapshot"] for row in raw["versions"].values()}) == 3
    assert queries == {raw["conditional_query"]["query_sha256"]}
    first, restored = [raw["versions"][key] for key in ("1", "3")]
    assert first["provider"]["selections"] == restored["provider"]["selections"]
    assert first["snapshot"] != restored["snapshot"]
    assert all(a["obligation_hash"] != b["obligation_hash"]
               and a["verification_context_hash"] != b["verification_context_hash"]
               for a, b in zip(first["recorded"], restored["recorded"], strict=True))
    return {"versions": routes, "local_query": raw["conditional_query"],
            "distinct_positive_contexts": 2, "target_selections_per_replay": sum(row["target_count"] for row in routes.values()),
            "terminal_publications_per_replay": sum(row["publication"] == "published" for row in routes.values())}


def main():
    """Recompute both replays and retain only their shared invariants."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("first", type=Path)
    parser.add_argument("second", type=Path)
    args = parser.parse_args()
    a, b = [normalize(json.loads(path.read_text())) for path in (args.first, args.second)]
    assert a == b
    print(json.dumps(a, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
