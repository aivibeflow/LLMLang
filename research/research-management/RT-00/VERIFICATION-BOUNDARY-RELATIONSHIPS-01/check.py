#!/usr/bin/env python3
"""Review a third tranche of frozen research relationships."""

import argparse
from collections import defaultdict
import importlib.util
import json
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
FIRST = HERE.parent / "PLAN-AUTHORITY-RELATIONSHIPS-01"
SECOND = HERE.parent / "RUNTIME-GATE-RELATIONSHIPS-01"
spec = importlib.util.spec_from_file_location("frozen_queue", FIRST / "check.py")
source = importlib.util.module_from_spec(spec)
spec.loader.exec_module(source)
digest, git, read, require = source.digest, source.git, source.read, source.require

PIN = "a8e39b3b93aea8b4dde7aded2c316946b741ad01"
APPLICABILITY = "caca483f3b6f4c827556fcd5c0e981ccb2e6c29e"
PROTOTYPE = "research/PROTOTYPES/DEPENDENCY-GRAPH-01"
LOGOS = f"{PROTOTYPE}/logos_binding"
RT07 = "research/formal-verification/RT-07"
SC34 = f"{RT07}/RESEARCH-SCENARIO-34-SOURCE-TO-QUERY-SEMANTIC-CORRESPONDENCE.md"
AUTHORITY_PINS = ("f796e3c5e13783924367f4662848ca0a69a36182",
                  "7bfb1d878fafc70600222c45443b1b8ebe990eb0", PIN)
GROUPS = {
    "query_correspondence": [322, 323, 327, 338, 339, 349, 350, 354, 356, 396, 397, 400, 405, 407,
                             408, 409, 441, 446, 464, 494, 564, 565],
    "decision_authority_history": [17, 324, 336, 344, 351, 416, 417, 419, 559],
    "verification_evidence_layers": [48, 114, 151, 423, 424, 468, 469],
}


def selected(tracked):
    """Select from the original pair queue after removing both completed tranches."""
    frozen = {name: (source.QUEUE / name).read_bytes() for name in ("pairs.jsonl", "occurrences.jsonl")}
    older = (FIRST / "evidence.json").read_bytes()
    newer = (SECOND / "evidence.json").read_bytes()
    first = json.loads(older)
    second = json.loads(newer)
    pair_hash = digest(frozen["pairs.jsonl"])
    cue_hash = digest(frozen["occurrences.jsonl"])
    require(first["queue"]["pairs_sha256"] == pair_hash and first["queue"]["occurrences_sha256"] == cue_hash and
            second["selection"]["queue_inputs_sha256"] == {"pairs.jsonl": pair_hash, "occurrences.jsonl": cue_hash} and
            second["selection"]["previous_tranche_sha256"] == digest(older), "exact chain of earlier receipt bytes")
    prior_pairs = {tuple(row["paths"]) for cohort in first["review"].values() for row in cohort["pairs"]}
    second_pairs = {tuple(row["paths"]) for cohort in second["reviewed"].values() for row in cohort["pairs"]}
    require(len(prior_pairs) == 26 and len(second_pairs) == 29 and not (prior_pairs & second_pairs),
            "nonoverlapping completed tranches")
    candidates = [row for row in map(json.loads, frozen["pairs.jsonl"].splitlines())
                  if row["state"] == "pending" and source.STRONG.intersection(row["cues"])
                  and tuple(row["paths"]) not in prior_pairs | second_pairs]
    cues = {r["id"]: r for r in map(json.loads, frozen["occurrences.jsonl"].splitlines())}
    for ids in GROUPS.values():
        for index in ids:
            block = cues[index]
            first_line, last_line = block["lines"]
            original = read(block["source"], tracked, source.BASE).decode().splitlines()
            require(digest("\n".join(original[first_line - 1:last_line]).encode()) == block["raw_block_sha256"],
                    (index, "reconstructed frozen occurrence"))
    review = defaultdict(list)
    for row in candidates:
        available = {i for occurrences in row["occurrences_by_signal"].values() for i in occurrences}
        for name, ids in GROUPS.items():
            if available.intersection(ids):
                review[name].append({"paths": row["paths"], "source_blocks": sorted(available.intersection(ids))})
    counts = {name: len(rows) for name, rows in review.items()}
    require(counts == {"query_correspondence": 31, "decision_authority_history": 10,
                       "verification_evidence_layers": 10}, "exact tranche")
    require(len(candidates) == 83 and len({tuple(row["paths"]) for rows in review.values() for row in rows}) == 51,
            "remaining strong-pair denominator and grouped selection")
    return review, {"original_queue_sha256": pair_hash, "source_occurrences_sha256": cue_hash,
                    "first_tranche_sha256": digest(older), "second_tranche_sha256": digest(newer),
                    "remaining_before": 83, "reviewed": 51, "remaining_after": 32, "pairs_by_group": counts,
                    "source_block_ids": GROUPS}


def reviewed(groups, inputs):
    """Bind semantic dispositions and dated archive readings to exact sources."""
    analysis = json.loads((HERE / "review.json").read_bytes())
    require(analysis.keys() == groups.keys(), "all selected groups reviewed")
    review = {}
    for group, pairs in groups.items():
        item = analysis[group]
        dependencies = item["markers"]
        require({path for row in pairs for path in row["paths"]} <= dependencies.keys(),
                (group, "all candidate endpoints checked"))
        markers = {}
        for path, marker in dependencies.items():
            text = read(path, inputs, PIN).decode()
            require(text.count(marker) == 1, (path, marker, "unique exact reviewed excerpt"))
            markers[path] = {"excerpt": marker, "line": text[:text.index(marker)].count("\n") + 1}
        overrides = {tuple(values["paths"]): values["disposition"] for values in item["pair_specific"]}
        require(overrides.keys() <= {tuple(row["paths"]) for row in pairs}, (group, "specific dispositions"))
        review[group] = {
            "finding": item["finding"], "decision_boundary": item["decision_boundary"], "markers": markers,
            "pairs": [{**pair, "disposition": overrides.get(tuple(pair["paths"]), item["classification"])}
                      for pair in pairs],
        }
    return review


def historical_adapter(tracked):
    """Re-run only the two source-pinned historical fake-executable adapter modules."""
    ledger = json.loads(read("research/quality-audit/2026-11-23-publication-provenance.json", tracked, PIN))
    match, = [row for row in ledger["reports"] if row["id"] == "scenario-29"]
    pin = match["snapshot"]
    require(not match["original_execution_snapshot_verified"] and len(match["sources"]) == 2,
            "original execution evidence remains separate")
    with TemporaryDirectory(prefix="llmlang-proof-adapter-") as directory:
        root = Path(directory)
        for row in match["sources"]:
            path = row["path"]
            data = read(path, tracked, pin)
            require(row["blob"] == tracked[f"{pin}:{path}"]["blob"], (path, "archived source pin"))
            local = root / Path(path).relative_to(PROTOTYPE)
            local.parent.mkdir(parents=True, exist_ok=True)
            local.write_bytes(data)
        result = subprocess.run([sys.executable, "-B", "-m", "unittest", "discover", "-s", "tests",
                                 "-p", "test_logos_runner.py", "-q"],
                                cwd=directory, text=True, capture_output=True, check=False,
                                env={"LC_ALL": "C", "PATH": str(Path(sys.executable).parent) + ":/usr/bin:/bin"},
                                timeout=30)
        passed = re.search(r"(?m)^Ran (\d+) tests in", result.stderr)
        require(passed and int(passed[1]) == 15 and result.returncode == 0 and result.stderr.rstrip().endswith("OK"),
                "fresh 15 historical fake-adapter tests")
    return {"historical_source_snapshot": pin, "fresh_tests_passed": int(passed[1]),
            "proof_runtime_executed": False, "original_execution_identity_verified": False}


def correspondence_boundary(tracked):
    """Check the current SCW statuses, JSON fixtures, and archived theorem reports."""
    text = read(SC34, tracked, PIN).decode()
    states = dict((int(number), marker) for marker, number in re.findall(r"(?m)^- \[([ x])\] \*\*SCW-(\d+)", text))
    require(all(states[n] == "x" for n in range(29, 34)) and
            all(states[n] == " " for n in range(34, 42)), "SCW opening/closing boundary")
    require("JSON correspondence and source-derived CPC binding remain open." in text.splitlines()[2],
            "stale overview wording at fixed pin")
    sources = {
        "SourceQueryEnvelope.lean": ("decodeSourceEnvelope_typed", "decodeSourceEnvelope_matches"),
        "LogosProgramBridge.lean": ("acceptedAssumptions_sourcePair",),
    }
    for filename, symbols in sources.items():
        lean = read(f"{LOGOS}/{filename}", tracked, PIN).decode()
        require(all(f"theorem {symbol} " in lean for symbol in symbols), (filename, "exact theorem entry points"))
    typed_report = read(f"{LOGOS}/evidence/typed-json/axioms.txt", tracked, PIN).decode()
    program_report = read(f"{LOGOS}/evidence/logos-program-bridge/axioms.txt", tracked, PIN).decode()
    for symbol in sources["SourceQueryEnvelope.lean"]:
        require(symbol in typed_report, ("typed archived axiom report", symbol))
    require("acceptedAssumptions_sourcePair" in program_report and "Classical.choice" in program_report,
            "retained program bridge theorem and its scope")
    raw = read(f"{LOGOS}/evidence/typed-json/envelopes.jsonl", tracked, PIN)
    factors = {}
    for envelope in map(json.loads, raw.splitlines()):
        declarations = {row["name"]: row["sort"] for row in envelope["declarations"]}
        require(envelope["schema"] == "llmlang.qf_lia.relational-query/2" and
                len(envelope["declarations"]) == len(declarations) and
                envelope["factor_left"] != envelope["factor_right"], "two exact typed declaration contexts")
        left, right = declarations[envelope["factor_left"]], declarations[envelope["factor_right"]]
        require(left == right and envelope["factor_difference"]["sort"] ==
                envelope["observations_differ"]["sort"] == "Bool", "ordered Bool observations and equal factor sorts")
        factors[envelope["factor"]] = left
    require(sorted(factors.values()) == ["Bool", "Int"], "Int and Bool admitted envelope fixtures")
    return {"checked_off": list(range(29, 34)), "still_open": list(range(34, 42)),
            "archived_factor_sorts": factors, "typed_json_fixture_sha256": digest(raw),
            "typed_axiom_report": typed_report.splitlines(),
            "program_axiom_report": program_report.splitlines()}


def architecture_timeline(tracked):
    """Separate the exact pre-acceptance and current ADR text by source revision."""
    adr14 = "draft/adr/014-git-semantic-merge.md"
    statuses = []
    for revision in AUTHORITY_PINS:
        text = read(adr14, tracked, revision).decode()
        status, = [m.group() for line in text.splitlines() if "**Status" in line
                   if (m := re.search(r"\b(?:Proposed|Accepted)\b", line))]
        statuses.append((revision, status))
    require([value for _, value in statuses] == ["Proposed", "Accepted", "Accepted"], "exact authority chronology")
    adr17 = read("draft/adr/017-mcp-agent-object-format.md", tracked, PIN).decode()
    require("**Status** — Accepted" in adr17 and
            "Repository canonicalization and Content Hash remain separate design decisions." in adr17,
            "accepted MCP JSON without repository serialization selection")
    return {"ADR-014_timeline": statuses, "ADR-017_scope": "agent-facing MCP SPG-object exchange"}


def check():
    """Rebuild selections, source pins and independent bounded checks."""
    tracked = {}
    groups, queue = selected(tracked)
    review = reviewed(groups, tracked)
    compared = [SC34, f"{RT07}/RESEARCH-SCENARIO-32-CANONICAL-TYPED-RELATIONAL-QUERY-IR.md",
                f"{LOGOS}/SourceQueryEnvelope.lean", f"{LOGOS}/LogosProgramBridge.lean",
                "draft/adr/014-git-semantic-merge.md", "draft/adr/017-mcp-agent-object-format.md"]
    applicability = git("rev-parse", APPLICABILITY).decode().strip()
    for path in compared:
        require(read(path, tracked, applicability) == read(path, tracked, PIN),
                ("applicability snapshot differs", path))
    return {
        "schema": "llmlang.rt00.verification-boundary-relationships.v1", "checkpoint": PIN, "queue": queue,
        "applicability_recheck": {"checkpoint": applicability, "unchanged_paths": compared},
        "reviewed": review, "historical_process_adapter_replay": historical_adapter(tracked),
        "source_correspondence_boundary": correspondence_boundary(tracked),
        "architecture_timeline": architecture_timeline(tracked), "inputs": tracked,
        "python": ".".join(map(str, sys.version_info[:3])),
    }


def main():
    """Emit or verify the standalone deterministic review receipt."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--verify", type=Path)
    options = parser.parse_args()
    data = json.dumps(check(), indent=2, ensure_ascii=False, sort_keys=True) + "\n"
    if options.verify:
        require(options.verify.read_text(encoding="utf-8") == data, "archived review receipt")
    else:
        print(data, end="")


if __name__ == "__main__":
    main()
