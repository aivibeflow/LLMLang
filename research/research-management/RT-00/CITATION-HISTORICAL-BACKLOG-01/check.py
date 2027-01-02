"""Match current citation occurrences to dated, exact-URL acquisition receipts."""

import argparse
from collections import Counter
import contextlib
from hashlib import sha256
import io
import json
from pathlib import Path
import runpy
import subprocess
from urllib.parse import urlsplit

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
PIN = PROTOCOL["current_revision"]
HISTORICAL = HERE.parent / "CORPUS-CITATION-REACHABILITY-01"
GAP = "never_observed"


def git(*args):
    """Read exact Git object data without requiring full sparse materialization."""
    return subprocess.check_output(["git", *args], cwd=ROOT)


def object_source(revision, path):
    """Recover a ledger artifact at the pinned synthesis revision."""
    return git("show", f"{revision}:{path.relative_to(ROOT)}")


def tree(revision):
    """Build the independent path-to-blob lookup from pinned Git tree entries."""
    mapping = {}
    for row in git("ls-tree", "-rz", revision, "--", "research").split(b"\0"):
        if row:
            meta, path = row.decode().split("\t", 1)
            _, kind, identity = meta.split()
            if kind == "blob":
                mapping[path] = identity
    return mapping


def verify_locations(urls, objects):
    """Reject stale containing identities and malformed excerpt coordinates."""
    for locations in urls.values():
        for location in locations:
            assert objects.get(location["path"]) == location["blob"]
            assert location["block_start_line"] >= 1


def catalog_current():
    """Replay the pinned citation parser over the current research tree."""
    script = HISTORICAL / "catalog.py"
    assert script.read_bytes() == object_source(PIN, script)
    main = runpy.run_path(str(script))["main"]
    main.__globals__["BASELINE"] = PIN
    with contextlib.redirect_stdout(io.StringIO()) as out:
        main()
    return json.loads(out.getvalue())


def verify_receipt(payload, catalog, meta, rows):
    """Bind the acquisition to the original catalog bytes and expected URLs."""
    assert meta["baseline"] == catalog["baseline"]
    assert meta["catalog_sha256"] == sha256(payload).hexdigest()
    assert sorted(row["url"] for row in rows) == sorted(catalog["urls"])
    assert meta["results"] == Counter(row["category"] for row in rows)
    assert meta["utc_start"] <= meta["utc_end"]


def ledgers():
    """Yield dated complete acquisition inputs in the registered order."""
    for name in PROTOCOL["ledger_directories"]:
        base = HERE.parent / name
        payload = object_source(PIN, base / "catalog.json")
        raw = object_source(PIN, base / "heads.ndjson")
        catalog = json.loads(payload)
        meta, *rows = map(json.loads, raw.splitlines())
        verify_receipt(payload, catalog, meta, rows)
        verify_locations(catalog["urls"], tree(meta["baseline"]))
        yield name, payload, catalog, meta, rows, sha256(raw).hexdigest()


def rejected(check):
    """Report a failing negative control without suppressing other errors."""
    try:
        check()
    except AssertionError:
        return True
    raise RuntimeError("Invalid evidence was accepted")


def current_row(url, locations, latest):
    """Keep historical acquisition distinct from current citation provenance."""
    entry = latest.get(url)
    if entry is None:
        return {"url": url, "category": GAP, "current_locations": locations}
    inherited = set(map(coordinate, entry["original_locations"]))
    unchanged = sum(coordinate(row) in inherited for row in locations)
    return {"url": url, "category": entry["category"], "current_locations": locations,
            "observation": entry, "exact_old_coordinate_count": unchanged}


def coordinate(row):
    """Compare one immutable source coordinate including citation fragment."""
    return tuple(row[key] for key in ("path", "blob", "block_start_line", "kind", "fragment"))


def main():
    """Write gap-level raw records and emit independently reconciled totals."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("backlog", type=Path)
    args = parser.parse_args()
    snapshot = catalog_current()
    current = snapshot["urls"]
    current_tree = tree(PIN)
    verify_locations(current, current_tree)
    latest = {}
    provenance = []
    all_observed = []
    previous = ""
    for name, payload, catalog, meta, rows, source_digest in ledgers():
        assert previous < meta["utc_start"]
        previous = meta["utc_end"]
        provenance.append({"directory": name, "receipt_sha256": source_digest, **meta})
        all_observed.append(set(catalog["urls"]))
        for item in rows:
            url = item["url"]
            latest[url] = {"ledger": name, "revision": meta["baseline"],
                           "observed_end_utc": previous, **item,
                           "original_locations": catalog["urls"][url]}
    coverage = set().union(*all_observed)
    assert coverage == latest.keys()
    assert len(current.keys() & coverage) + len(current.keys() - coverage) == len(current)
    current_rows = [current_row(url, locations, latest) for url, locations in current.items()]
    gaps = [row for row in current_rows if row["category"] != "reachable"]
    removed_gaps = [latest[url] for url in sorted(coverage - current.keys())
                    if latest[url]["category"] != "reachable"]
    categories = Counter(row["category"] for row in current_rows)
    occurrences = Counter()
    for row in current_rows:
        occurrences[row["category"]] += len(row["current_locations"])
    assert categories[GAP] == len(current.keys() - coverage)
    assert len(current) == sum(categories.values()) == snapshot["unique_request_urls"]
    assert sum(occurrences.values()) == snapshot["occurrences"]
    choice = next(iter(current.values()))[0]
    controls = {
        "altered_current_blob_refused": rejected(lambda: verify_locations(
            {"control": [{**choice, "blob": "0" * 40}]}, current_tree
        )),
        "removed_archive_row_refused": rejected(
            lambda: verify_receipt(payload, catalog, meta, rows[1:])
        ),
    }
    raw = {"revision": PIN, "current_gaps": gaps, "removed_historical_gaps": removed_gaps}
    args.backlog.write_text(json.dumps(raw, sort_keys=True, separators=(",", ":")) + "\n")
    summary = {
        "revision": PIN, "archived_acquisitions": provenance,
        "current_documents": snapshot["documents"],
        "current_urls": len(current), "current_occurrences": snapshot["occurrences"],
        "current_url_dispositions": dict(categories),
        "current_occurrence_dispositions": dict(occurrences),
        "archived_observed_urls": len(coverage),
        "removed_historical_urls": len(coverage - current.keys()),
        "removed_historical_gaps": len(removed_gaps),
        "current_gaps_with_exact_historical_coordinate_count": sum(
            row.get("exact_old_coordinate_count", 0) > 0 for row in gaps
        ),
        "current_distinct_affected_docs": len({
            occurrence["path"] for row in gaps for occurrence in row["current_locations"]
        }),
        "current_gap_host_counts": dict(Counter(urlsplit(row["url"]).hostname for row in gaps)),
        "backlog_sha256": sha256(args.backlog.read_bytes()).hexdigest(),
        "negative_controls": controls,
    }
    print(json.dumps(summary, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
