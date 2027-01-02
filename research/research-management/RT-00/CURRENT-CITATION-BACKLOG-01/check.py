"""Reconstruct the pinned external citation delta and validate its HEAD ledger."""

import argparse
from collections import Counter
import contextlib
from functools import cache
from hashlib import sha1, sha256
import io
import json
from pathlib import Path
import runpy
import subprocess
from urllib.parse import urlsplit

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
OLD = PROTOCOL["historical_revision"]
PIN = PROTOCOL["applicability_revision"]
PARSER_DIR = HERE.parent / "CORPUS-CITATION-REACHABILITY-01"
ARCHIVE = HERE.parent / "CITATION-VERIFICATION-DELTA-01/catalog.json"


def git_show(revision, path):
    """Read the exact bytes in a pinned Git tree."""
    return subprocess.check_output(["git", "show", f"{revision}:{path.relative_to(ROOT)}"], cwd=ROOT)


def historical_tool(name):
    """Use the same catalog and probe as the earlier acquisition checkpoint."""
    path = PARSER_DIR / name
    assert path.read_bytes() == git_show(PIN, path)
    return runpy.run_path(str(path))


def parse(revision):
    """Run the preserved token walker against a named repository revision."""
    main = historical_tool("catalog.py")["main"]
    main.__globals__["BASELINE"] = revision
    with contextlib.redirect_stdout(io.StringIO()) as capture:
        main()
    return json.loads(capture.getvalue())


def encode(data):
    """Give the probe and offline verifier the same serialized catalog bytes."""
    return (json.dumps(data, ensure_ascii=False, indent=2, sort_keys=True) + "\n").encode()


def check_outcomes(meta, rows, payload, urls):
    """Reject missing, contradictory or detached observations."""
    assert meta["baseline"] == PIN
    assert meta["catalog_sha256"] == sha256(payload).hexdigest()
    assert len(rows) == len(urls)
    assert sorted(row["url"] for row in rows) == sorted(urls)
    assert meta["results"] == dict(Counter(row["category"] for row in rows))
    assert meta["utc_start"] <= meta["utc_end"]
    exclusion = historical_tool("probe.py")["exclusion"]
    for row in rows:
        excluded = exclusion(urlsplit(row["url"]))
        if excluded:
            assert row["category"] == "excluded" and row["reason"] == excluded
            assert "http_status" not in row
            continue
        code = row["http_status"]
        category = row["category"]
        if category == "transport_error":
            assert row["curl_exit"] > 0
            assert code is None or 0 <= code <= 599
            continue
        assert 100 <= code <= 599
        expected = {
            401: "restricted", 403: "restricted", 429: "restricted",
            404: "missing_response", 410: "missing_response",
            405: "head_unsupported", 501: "head_unsupported",
        }
        if code // 100 == 2:
            assert category == "reachable"
        elif code // 100 == 3:
            assert category == "redirect"
        else:
            assert category == expected.get(code, "other_http")


@cache
def pinned_document(revision, path):
    """Independently derive the content identity from Git path bytes."""
    data = git_show(revision, ROOT / path)
    identity = sha1(f"blob {len(data)}\0".encode() + data, usedforsecurity=False).hexdigest()
    return identity, data.decode().splitlines()


def affected_block(revision, occurrence):
    """Recover a short source context for the recorded containing block."""
    actual, lines = pinned_document(revision, occurrence["path"])
    start = occurrence["block_start_line"] - 1
    assert occurrence["blob"] == actual
    assert 0 <= start < len(lines) and lines[start].strip()
    return {**occurrence, "source_excerpt": lines[start:start + 3]}


def refused(test):
    """Require a deliberate change to fail the independent checks."""
    try:
        test()
    except AssertionError:
        return True
    raise RuntimeError("Invalid control was accepted")


def main():
    """Write the new-request catalog and optionally validate an acquisition."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("catalog", type=Path)
    parser.add_argument("--observations", type=Path)
    args = parser.parse_args()
    old = parse(OLD)
    current = parse(PIN)
    historical_delta = json.loads(git_show(PIN, ARCHIVE))
    assert historical_delta["baseline"] == OLD
    assert all(old["urls"][url] == locations
               for url, locations in historical_delta["urls"].items())
    assert (old["documents"], old["unique_request_urls"], old["occurrences"]) == (1512, 1254, 2535)
    earlier = old["urls"]
    now = current["urls"]
    added = now.keys() - earlier.keys()
    removed = earlier.keys() - now.keys()
    common = earlier.keys() & now.keys()
    assert common | added == now.keys() and common | removed == earlier.keys()
    urls = {url: now[url] for url in sorted(added)}
    payload = encode({"baseline": PIN, "urls": urls})
    args.catalog.write_bytes(payload)
    if args.observations is None:
        return

    meta, *rows = (json.loads(line) for line in args.observations.read_text().splitlines())
    check_outcomes(meta, rows, payload, added)
    gains = [
        {**row, "affected": [affected_block(PIN, occurrence) for occurrence in urls[row["url"]]]}
        for row in rows
    ]
    losses = {
        url: [affected_block(OLD, occurrence) for occurrence in earlier[url]]
        for url in sorted(removed)
    }
    seed = next(iter(urls.values()))[0]
    historical_sources = json.loads(git_show(PIN, ARCHIVE.with_name("sources.json")))
    replacements = {}
    for url, recorded in historical_sources["pinned_replacements"].items():
        if url in losses and recorded["source"] in now:
            source = recorded["source"]
            replacements[url] = {**recorded, "current_occurrences": now[source]}
            for occurrence in now[source]:
                affected_block(PIN, occurrence)
    controls = {
        "omitted_head_row_refused": refused(lambda: check_outcomes(meta, rows[1:], payload, added)),
        "wrong_containing_blob_refused": refused(
            lambda: affected_block(PIN, {**seed, "blob": "0" * 40})
        ),
    }
    affected = [occurrence for row in gains for occurrence in row["affected"]]
    affected.extend(occurrence for rows in losses.values() for occurrence in rows)
    summaries = {}
    for label, catalog in (("earlier", old), ("current", current)):
        summaries[label] = {key: catalog[key] for key in
                            ("baseline", "documents", "occurrences", "unique_request_urls")}
    result = {
        "snapshots": summaries,
        "common_url_count": len(common),
        "new_occurrence_count": sum(map(len, urls.values())),
        "removed_occurrence_count": sum(map(len, losses.values())),
        "receipt": meta,
        "new_requests": gains,
        "removed_requests": losses,
        "historical_source_replacements_in_current_tree": replacements,
        "negative_controls": controls,
        "distinct_source_blobs_checked": len({occurrence["blob"] for occurrence in affected}),
    }
    print(encode(result).decode(), end="")


if __name__ == "__main__":
    main()
