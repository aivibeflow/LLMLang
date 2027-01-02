"""Reconcile the registered corpus discrepancy cohorts at their exact Git checkpoint."""

import argparse
import contextlib
import csv
import gzip
import io
import json
import os
from functools import cache
from hashlib import sha256
from pathlib import Path
import re
import runpy
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
PIN = PROTOCOL["baseline"]
RT00 = Path("research/research-management/RT-00")
CONCEPT = Path("research/language-design/RT-01")
FORMAL = Path("research/formal-verification")
HEADING = re.compile(rb"^(#{2,3}) ([0-9]+[A-Z]?(?:\.[0-9]+)*)\. [^\r\n]+")
E_REPORT = RT00 / "RT-00-E-GLOBAL-LINK-AND-ANCHOR-AUDIT-2026-11-21.md"
SCENARIO = FORMAL / "RT-07/RESEARCH-SCENARIO-32-CANONICAL-TYPED-RELATIONAL-QUERY-IR.md"


def git(*args, payload=None):
    return subprocess.run(["git", *args], input=payload, capture_output=True, check=True).stdout


@cache
def source(path, revision=PIN):
    return git("show", f"{revision}:{path}")


def data(path):
    return json.loads(source(RT00 / path))


@cache
def identity(path, revision=PIN):
    blob = git("rev-parse", f"{revision}:{path}").decode().strip()
    raw = source(path, revision)
    assert blob == git("hash-object", "--stdin", payload=raw).decode().strip()
    return {"path": str(path), "revision": revision, "blob": blob, "sha256": sha256(raw).hexdigest()}


def dump(path, result):
    path.write_text(json.dumps(result, indent=2, sort_keys=True, ensure_ascii=False) + "\n")


def reports():
    registry = json.loads(source("research/research-management/registry/stage-0.json"))
    study, = (s for s in registry["studies"] if s["id"] == "corpus-reconciliation")
    expected = [f"r{n}" for n in range(1, 45)]
    assert list(study["reports"]) == expected
    with (HERE / "review.tsv").open(newline="") as handle:
        reviewed = list(csv.DictReader(handle, delimiter="\t"))
    assert [row["id"] for row in reviewed] == expected
    rows = []
    for row in reviewed:
        path = study["reports"][row["id"]]
        title, *_ = source(path).decode().splitlines()
        assert title.startswith("# ")
        rows.append({**row, "title": title[2:], **identity(path)})
    return rows


@cache
def sections(path, revision):
    lines = source(path, revision).splitlines(keepends=True)
    headings = [(n, match[2].decode()) for n, line in enumerate(lines)
                if (match := HEADING.match(line))]
    assert len(set(section for _, section in headings)) == len(headings)
    headings.append((len(lines), None))
    result = {}
    for (start, section), (stop, _) in zip(headings, headings[1:]):
        result[section] = {"lines": [start + 1, stop],
                           "sha256": sha256(b"".join(lines[start:stop])).hexdigest()}
    return result


def translations():
    older = data("BILINGUAL-COMPANIONS-01/evidence.json")
    audited = data("BILINGUAL-EXECUTION-ASSURANCE-01/evidence.json")
    referee = data("BILINGUAL-EXECUTION-ASSURANCE-01/protocol.json")
    legacy = {
        "3.4": "identical English text, localization open",
        "5.1": "explicit unsupported-evidence disposition missing from Russian wording",
        "18A.1": "recorded modality difference",
        "18A.4": "recorded modality difference",
        "18A.9": "candidate conditional-proof section and its RT-36 link omitted from Russian",
    }
    latest = {row["section"]: row for row in audited["review"]}
    paths = {"en": CONCEPT / "LLMLang-CONCEPT.md",
             "ru": CONCEPT / "LLMLang-CONCEPT.ru.md"}
    rows = []
    for section in [*legacy, *latest]:
        rev = older["baseline"] if section in legacy else referee["baseline"]
        row = {"section": section, "basis_report": "r4" if section in legacy else "r44",
               "finding": legacy[section] if section in legacy else latest[section]["meaning"],
               "disposition": "outstanding" if section in legacy else latest[section]["disposition"]}
        matches = {}
        for lang, path in paths.items():
            before = sections(path, rev).get(section)
            after = sections(path, PIN).get(section)
            exact = (before or {}).get("sha256") == (after or {}).get("sha256")
            matches[lang] = {"pinned": {**identity(path, rev), "section": before},
                             "baseline": {**identity(path), "section": after},
                             "same_section_presence_and_bytes": exact}
        row["baseline_transfer"] = ("unchanged_section" if all(
            item["same_section_presence_and_bytes"] for item in matches.values()
        ) else "changed_section_review_required")
        row["sources"] = matches
        rows.append(row)
    matrices = {}
    for suffix in ("", ".ru"):
        path = FORMAL / f"VERIFICATION-COVERAGE{suffix}.md"
        matrices[str(path)] = identity(path)
    return {"concept_sections": rows, "baseline_coverage_matrix_files": matrices,
            "coverage_matrix": {"basis_reports": ["r14", "r23"], "coverage_rows": 15,
                                "backend_rows": 7, "independent_language_sign_off": "open"}}


def upstream():
    omitted = data("OMITTED-SNAPSHOT-TARGETS-01/evidence.json")
    entries = []
    for row in omitted["occurrences"]:
        containing = identity(row["source"])
        exact = containing["blob"] == row["source_blob"]
        target = git("ls-tree", PIN, "--", row["local_path"]).decode().strip()
        if exact:
            anchor = source(row["source"]).decode().splitlines()[row["line"] - 1]
            assert row["raw"] in anchor, (row, anchor)
        entries.append({**row, "baseline_source": containing, "source_blob_unchanged": exact,
                        "baseline_local_target_entry": target or None})
    mcp = data("SNAPSHOT-ROUTES-01/renderer-evidence.json")
    mcp_files = {role: identity(Path("research/references/snapshots/MCP") / name)
                 for role, name in {"source": "transports.mdx", "target": "basic-index.mdx"}.items()}
    assert len(entries) == 38
    assert len({row["upstream_target"]["sha"] for row in entries}) == 13
    return {
        "omitted_snapshot_targets": entries,
        "omitted_targets_prior_local_revision": omitted["baseline"],
        "alive2_build_boundary": omitted["build_boundary"],
        "mcp_fragment": {"record": mcp, "baseline_files": mcp_files, "source_blobs_unchanged": all(
            mcp_files[role]["blob"] == blob for role, blob in mcp["blobs"].items()
        )},
    }


def attribution():
    old = data("ATTRIBUTION-DISCREPANCY-01/evidence.json")
    current = data("CITATION-ACTIONS-ARCHIVE-BYTES-01/connector-observations.json")
    related = {row["artifact_id"]: row for row in current["rows"]}
    joined = []
    for revision, prior in old["link_attribution"]["observations"].items():
        newer = related.get(prior["artifact_id"])
        if newer:
            assert newer["run_id"] == prior["run_id"]
            assert newer["received_sha256"] == prior["artifact_digest_metadata"].removeprefix("sha256:")
            assert newer["expected_bytes"] == newer["received_bytes"]
            assert newer["is_zip"]
        joined.append({"scan_revision": revision, "prior": prior, "later_exact_zip_receipt": newer,
                       "current_affected_report": identity(E_REPORT)})
    assert len(joined) == 4 and len(current["rows"]) == 31
    citation_delta = data("CURRENT-CITATION-BACKLOG-01/evidence.json")
    named_failures = [row for row in citation_delta["new_requests"] if row["category"] != "reachable"]
    assert len(named_failures) == 4
    return {
        "link_audit_scans": joined, "exact_zip_baseline": current["revision"],
        "attribution_baseline": old["baseline"],
        "compatibility_and_lean": {"current_affected_claim": identity(SCENARIO),
                                   "pinned_affected_claim": identity(SCENARIO, old["baseline"]),
                                   "historical_evidence": old["qf_lia"],
                                   "outstanding": ["original compatibility fixture and log", "raw Lean job logs"]},
        "named_r39_request_gaps": named_failures,
    }


def relationship_remainder():
    receipt = "LANGUAGE-ADJACENCY-01/evidence.json"
    recorded = data(receipt)
    remaining = recorded["adjacency"]
    unreviewed = set(remaining["retained_outside"])
    reviewed = {row["ordinal"] for row in remaining["reviewed"]}
    eligible = set(remaining["eligible"])
    assert reviewed <= eligible and not (reviewed & unreviewed)
    assert eligible - reviewed <= unreviewed
    assert len(unreviewed) == (remaining["all_adjacency_only"] - remaining["reviewed_scenario"]
                              - remaining["reviewed_toolchain"] - len(reviewed))
    return {"basis": identity(RT00 / receipt), "applicability_revision": recorded["baseline"],
            "frozen_queue_revision": remaining["frozen_queue"],
            "remaining_adjacency_ordinals": sorted(unreviewed),
            "deferred_eligible_ordinals": sorted(eligible - reviewed)}


def unobserved_local_sources(current):
    prefix = "https://github.com/aivibeflow/LLMLang/blob/"
    rows = []
    for url, row in current.items():
        if row["category"] != "never_observed":
            continue
        assert url.startswith(prefix)
        revision, path = url[len(prefix):].split("/", 1)
        match = git("ls-tree", revision, "--", path).decode().strip()
        rows.append({"request_url": url, "target_revision": revision, "target_path": path,
                     "local_target": identity(path, revision) if match else None,
                     "affected_claim_coordinates": row["current_locations"]})
    return rows


def citation_join(out):
    runner = RT00 / "CITATION-HISTORICAL-BACKLOG-01/check.py"
    protocol = runner.with_name("protocol.json")
    for path in (runner, protocol):
        assert source(path) == path.read_bytes()
    main = runpy.run_path(str(runner))["main"]
    main.__globals__["PIN"] = PIN
    original_argv = sys.argv
    with tempfile.TemporaryDirectory() as tmp, contextlib.redirect_stdout(io.StringIO()) as log:
        raw = Path(tmp) / "citations.json"
        sys.argv = [str(runner), str(raw)]
        try:
            main()
        finally:
            sys.argv = original_argv
        content = raw.read_bytes()
    summary = json.loads(log.getvalue())
    assert sha256(content).hexdigest() == summary["backlog_sha256"]
    (out / "citations.json.gz").write_bytes(gzip.compress(content, compresslevel=9, mtime=0))
    dump(out / "citations-summary.json", summary)
    return json.loads(content)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    out = args.output.resolve()
    out.mkdir(parents=True, exist_ok=True)
    os.chdir(git("rev-parse", "--show-toplevel").decode().strip())
    rows = reports()
    result = {"revision": PIN, "registered_reports": rows, "translation": translations(),
              "upstream": upstream(), "historical_attribution": attribution(),
              "historical_relationship_remainder": relationship_remainder()}
    gaps = citation_join(out)
    current = {row["url"]: row for row in gaps["current_gaps"]}
    result["unobserved_local_github_sources"] = unobserved_local_sources(current)
    for row in result["historical_attribution"]["named_r39_request_gaps"]:
        row["baseline_citation_join"] = current.get(row["url"])
    dump(out / "ledger.json", result)


if __name__ == "__main__":
    main()
