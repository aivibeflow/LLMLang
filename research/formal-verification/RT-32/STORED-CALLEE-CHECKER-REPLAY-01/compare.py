"""Recompute history membership and current ordinary disposition for the exact stored call."""

import argparse
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path


def read(path):
    return json.loads(path.read_bytes())


def key(value):
    return sha256(json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def verify_rows(rows, obligation):
    """Check exact ordinary run identities rather than trusting their display labels."""
    assert len({row["runId"] for row in rows}) == len(rows)
    for row in rows:
        assert row["obligationHash"] == obligation and "certificate" not in row
        components = ["llmlang-verification-run/v2", obligation, row["status"], row["toolchainDigest"], row["checkedAt"]]
        assert key(components) == row["runId"]


def apply_receipt(receipt, sidecar):
    """Distinguish retained verified history from freshly recorded outcomes."""
    wanted = receipt["exact"]["obligationHash"]
    archive = sidecar["origin_archive"]
    verify_rows(archive, wanted)
    assert len(archive) == 2 and all(row["status"] == "VERIFIED" for row in archive)
    assert {row["toolchainDigest"] for row in archive} == {receipt["origin_toolchain"]}
    assert sidecar["origin_snapshot"] != sidecar["published_snapshot"]
    assert sidecar["unchanged_revision"] == 0 and sidecar["candidate_revision"] == 1
    assert sidecar["rows_after_version_edit"] == 0
    bindings = sidecar["binding_rows"]
    assert bindings["origin"] != bindings["candidate"] and bindings["candidate"] == bindings["published"]
    projection = lambda rows: sorted({(row["interfaceHash"], row["implHash"], row["arch"], row["os"])
                                      for row in rows.values()})
    assert len({key(projection(rows)) for rows in bindings.values()}) == 1
    assert key(projection(bindings["origin"])) == receipt["fixed_tables"]["binding_payload_without_version"]
    previous = archive
    summary = {}
    for name, status in (("cold_missing", "ERROR"), ("first_B", "VERIFIED"), ("repeat_B", "VERIFIED"),
                         ("warm_missing", "ERROR"), ("restored_B", "VERIFIED"),
                         ("version_missing_commit", "ERROR"), ("restored_commit", "VERIFIED")):
        if name == "version_missing_commit":
            previous = []
        raw = sidecar["checks"][name]
        verify_rows(raw["retained"], wanted)
        fresh, = raw["new"]
        assert all(row in raw["retained"] for row in previous)
        assert [row for row in raw["retained"] if row not in previous] == [fresh]
        assert fresh["status"] == status
        report = receipt["ordinary_phases"][name]
        assert report["status"] == status and report["cache_stats"]["verification_runs"]["package_rows"] == 0
        assert report["cache_stats"]["verification_runs"]["solver_checks_avoided"] == 0
        assert report["cache_stats"]["verification_runs"]["certificates_rechecked"] == 0
        if name != "restored_commit":
            assert report["current_run_summaries"] == [[fresh["status"], fresh["toolchainDigest"]]]
        if status == "ERROR":
            assert "Z3 was not found through the Z3 environment variable" in report["diagnostic"]
        summary[name] = {"new_status": status, "toolchain": fresh["toolchainDigest"],
                         "retained_status_counts": dict(Counter(row["status"] for row in raw["retained"])),
                         "action": report["called_gate"]}
        previous = raw["retained"]
    original = receipt["origin_toolchain"]
    replacement = summary["first_B"]["toolchain"]
    assert original != replacement
    assert all(summary[stage]["toolchain"] == replacement for stage in ("repeat_B", "restored_B", "restored_commit"))
    assert not any(row["toolchainDigest"] == original for row in previous)
    return summary


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("receipt", "seed37", "seed91"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    receipt = read(args.receipt)
    first, second = (apply_receipt(receipt, read(sidecar)) for sidecar in (args.seed37, args.seed91))
    assert first == second
    query = sha256(receipt["exact_source_wire"].encode()).hexdigest()
    assert all(phase.get("query", query) == query for phase in receipt["ordinary_phases"].values())
    print(json.dumps({"call_obligation": receipt["exact"]["obligationHash"], "query_sha256": query,
                      "original_toolchain": receipt["origin_toolchain"], "phases": first,
                      "native_retirement": "no maintained issuer retirement or Lean evidence admission observed"},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
