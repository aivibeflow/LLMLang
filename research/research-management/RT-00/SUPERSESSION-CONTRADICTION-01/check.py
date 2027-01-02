#!/usr/bin/env python3
"""Build a bounded, provenance-linked research relationship review queue."""

import argparse
import ast
from collections import Counter, defaultdict
from functools import cache
from hashlib import sha256
from itertools import combinations
import json
from pathlib import PurePosixPath
import platform
import posixpath
import re
import subprocess
from urllib.parse import unquote, urlsplit
from pathlib import Path

import markdown_it
from markdown_it import MarkdownIt

PIN = "c85c8a892d035670601ee456259013083dc5a555"
RT00 = "research/research-management/RT-00"
OLD = f"{RT00}/RELATIONSHIP-CUE-ADJUDICATION-01/evidence.json"
CONTROLS = f"{RT00}/RT-00-B-13-KNOWN-RELATIONSHIP-CONTROLS-2026-11-25.json"
LEGACY = f"{RT00}/RT-00-B-06-UNIFIED-CONTRADICTIONS-AND-UNRESOLVED-REGISTER-2026-11-21.json"
OLD_MISSES = f"{RT00}/RELATIONSHIP-CONTINUATION-01/evidence.json"
RULES = {
    "replacement": re.compile(
        r"\b(?:supersed(?:e[sd]?|ing)|obsolet(?:e|ed)|deprecat(?:e[sd]?|ion)|"
        r"replac(?:e[sd]?|ing)\s+(?:by|the (?:previous|earlier|original))|"
        r"historical(?:/background)?\s+(?:only|background research)|"
        r"no longer (?:current|required|authoritative|applicable))\b", re.I),
    "conflict": re.compile(
        r"\b(?:contradict(?:s|ed|ing|ion(?:s)?)?|inconsisten(?:t|cy|cies)|"
        r"stale (?:status|claim|wording|statement|count|description)|"
        r"conflict(?:s|ed)? with|overstat(?:e[sd]?|ing))\b", re.I),
    "adjacency": re.compile(
        r"\b(?:follow[- ]up|predecessor|extends? (?:the|this|its|an?)|"
        r"revisits? (?:the|this|its|an?)|(?:earlier|previous|original) "
        r"(?:profile|observation|study|report|replay|experiment|fixture|comparison|audit)|"
        r"scoped (?:update|continuation)|historical companion)\b", re.I),
}
IDENTIFIER = re.compile(r"\b(?:Scenario\s+(\d+[A-Z]?)|ADR-(\d{3}))\b", re.I)
SCENARIO_PATH = re.compile(r"^RESEARCH-SCENARIO-(\d+[A-Z]?)(?:-|\.md)", re.I)
ADR_PATH = re.compile(r"^draft/adr/(\d{3})-[^/]+\.md$")
GITHUB_BLOB = re.compile(r"^/aivibeflow/llmlang/blob/([0-9a-f]{40})/(.+)$", re.I)
PARSER = MarkdownIt("gfm-like", {"html": True, "linkify": True})


def require(condition, detail):
    """Refuse invalid source evidence or mismatch with a stored receipt."""
    if not condition:
        raise SystemExit(f"Relationship evidence mismatch: {detail}")


def git(*arguments):
    """Read pinned repository objects without materializing their trees."""
    return subprocess.check_output(["git", *arguments])


def fold(line):
    """Hash canonical audit components without depending on runtime hash ordering."""
    return sha256(line.encode()).hexdigest()


def tree():
    """Enumerate all Markdown, including separate authorities and report sources."""
    docs = {}
    for row in git("ls-tree", "-r", "-z", PIN).decode().split("\0"):
        if row:
            metadata, path = row.split("\t", 1)
            _, kind, digest = metadata.split()
            if kind == "blob" and PurePosixPath(path).suffix.lower() in {".md", ".mdx"}:
                docs[path] = digest
    return docs


def document_stream(identities):
    """Read one exact Markdown blob at a time from the repository batch process."""
    with subprocess.Popen(["git", "cat-file", "--batch"], stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE) as batch:
        for path, digest in sorted(identities.items()):
            batch.stdin.write(f"{digest}\n".encode())
            batch.stdin.flush()
            actual, kind, size = batch.stdout.readline().decode().split()
            body = batch.stdout.read(int(size))
            require(actual == digest and kind == "blob" and batch.stdout.read(1) == b"\n",
                    ("blob framing", path))
            yield path, body.decode("utf-8")
        batch.stdin.close()
        require(batch.wait() == 0, "batch process")


def indexed_ids(docs):
    """Join literal Scenario or ADR numbers only to unique tracked documents."""
    paths = defaultdict(set)
    for path in docs:
        if path.startswith("research/"):
            result = SCENARIO_PATH.match(PurePosixPath(path).name)
            if result:
                paths[("Scenario", result[1].upper())].add(path)
        authority = ADR_PATH.match(path)
        if authority:
            paths[("ADR", authority[1])].add(path)
    return paths


@cache
def historical_blob(revision, path):
    """Resolve a forty-character repository history link against local Git history."""
    result = subprocess.run(["git", "rev-parse", "--verify", f"{revision}:{path}"],
                            capture_output=True, text=True, check=False)
    return result.stdout.strip() if result.returncode == 0 else ""


def link_target(source, href, docs):
    """Resolve relative or exact LLMLang revision links without fetching external sites."""
    parsed = urlsplit(href)
    if parsed.netloc:
        absolute = GITHUB_BLOB.match(parsed.path)
        if parsed.hostname == "github.com" and absolute:
            revision, path = absolute[1].lower(), unquote(absolute[2])
            if PurePosixPath(path).suffix.lower() in {".md", ".mdx"}:
                return path, historical_blob(revision, path), revision, parsed.fragment
        return None
    if not parsed.path or href.startswith("/") or parsed.scheme:
        return None
    path = posixpath.normpath(posixpath.join(posixpath.dirname(source), unquote(parsed.path)))
    if PurePosixPath(path).suffix.lower() not in {".md", ".mdx"}:
        return None
    return path, docs.get(path, ""), PIN, parsed.fragment


def inline_blocks(text):
    """Yield rendered inline prose and links, keeping their containing source spans."""
    lines = text.splitlines()
    for token in PARSER.parse(text):
        if token.type != "inline" or not token.map:
            continue
        prose = []
        links = []
        for child in token.children:
            if child.type == "link_open":
                links.append(child.attrGet("href"))
            elif child.type == "text":
                prose.append(child.content)
            elif child.type in {"softbreak", "hardbreak"}:
                prose.append(" ")
        line, end = token.map
        yield line + 1, end, "\n".join(lines[line:end]), "".join(prose), links


def cue_rows(source, text, docs, scenarios):
    """Collect each nominated source block and its eligible exact citation endpoints."""
    for start, end, raw, prose, links in inline_blocks(text):
        cues = {category: sorted({word.group(0).lower() for word in pattern.finditer(prose)})
                for category, pattern in RULES.items()}
        cues = {category: hits for category, hits in cues.items() if hits}
        if not cues:
            continue
        targets = defaultdict(set)
        for href in links:
            linked = link_target(source, href, docs)
            if linked and linked[0] != source:
                targets[linked].add("rendered_link")
        if cues.keys() & {"replacement", "conflict"}:
            for name in IDENTIFIER.finditer(prose):
                kind, code = ("Scenario", name[1].upper()) if name[1] else ("ADR", name[2])
                paths = scenarios[(kind, code)]
                if len(paths) == 1:
                    target = next(iter(paths))
                    if target != source:
                        targets[(target, docs[target], PIN, "")].add("literal_identifier")
        if targets or cues.keys() & {"replacement", "conflict"}:
            yield {"source": source, "blob": docs[source], "lines": [start, end],
                   "raw_block_sha256": fold(raw), "cues": cues,
                   "targets": [list(item) + [sorted(evidence)] for item, evidence in sorted(targets.items())]}


def occurrence_pairs(rows):
    """Index exact source blocks for direct nominations and scoped co-citations."""
    pairs = defaultdict(lambda: defaultdict(set))
    for index, row in enumerate(rows, start=1):
        row["id"] = index
        source = row["source"]
        eligible = sorted({(p, b, r) for p, b, r, _, _ in row["targets"] if b})
        for target, _, _ in eligible:
            pairs[tuple(sorted((source, target)))]["source_target"].add(index)
        if row["cues"].keys() & {"replacement", "conflict"} and 2 <= len(eligible) <= 4:
            for left, right in combinations(sorted({p for p, _, _ in eligible}), 2):
                pairs[(left, right)]["co_cited_strong_block"].add(index)
    return pairs


def old_evidence(document):
    """Read a prior evidence ledger at exactly the current checkpoint."""
    data = git("show", f"{PIN}:{document}")
    return json.loads(data), fold(data.decode())


def checked_historical(docs, pairs):
    """Preserve prior review coverage without extrapolating to changed endpoint bytes."""
    older, previous_digest = old_evidence(OLD)
    prior = {}
    for row in older["reviewed"]:
        left, right = row["first"], row["second"]
        pair = tuple(sorted((left, right)))
        unchanged = docs.get(left) == row["first_blob"] and docs.get(right) == row["second_blob"]
        if pair in pairs:
            prior[pair] = {"candidate": row["candidate"], "disposition": row["disposition"],
                           "both_endpoint_blobs_unchanged": unchanged}
    return prior, previous_digest


def controls(rows, pairs):
    """Compare recall against previous development controls and test fenced/negated syntax."""
    previous, previous_digest = old_evidence(CONTROLS)
    missed, missed_digest = old_evidence(OLD_MISSES)
    broad, focused = [], []
    for row in previous["controls"]:
        endpoints = sorted(row["paths"])
        broad.append({"paths": endpoints, "nominated_by": sorted(pairs.get(tuple(endpoints), ()))})
    for row in missed["missed_controls"]:
        endpoints = sorted((row["source"], row["target"]))
        focused.append({"paths": endpoints, "nominated_by": sorted(pairs.get(tuple(endpoints), ()))})

    source_a = "research/a.md"
    source_b = "research/b.md"
    docs = {source_a: "synthetic-a", source_b: "synthetic-b"}
    sample = ("[first citation][ref] does not supersede the historical counterpart.\n\n"
              "[ref]: b.md\n\n~~~md\nthis replaces the previous [fenced target](b.md)\n~~~\n")
    synthetic = list(cue_rows(source_a, sample, docs, indexed_ids(docs)))
    require(len(synthetic) == 1 and synthetic[0]["targets"][0][0] == source_b,
            "reference link, negation, and fenced example control")
    return {
        "previous_control_ledger_sha256": previous_digest,
        "previous_misses_ledger_sha256": missed_digest,
        "known_controls": broad, "previous_misses": focused,
        "synthetic_fenced_control_excluded": True,
        "synthetic_negation_only_nominated": True,
        "contradiction_cues_without_endpoint": sum(not row["targets"] and "conflict" in row["cues"] for row in rows),
    }


def adjudications(review, docs, pairs):
    """Validate manually scoped dispositions against their exact source excerpts."""
    results = []
    handled = set()
    for item in review:
        markers = []
        for pointer in item["evidence"]:
            path, text = pointer["path"], pointer["excerpt"]
            data = git("show", f"{PIN}:{path}").decode()
            require(data.count(text) == 1, (item["id"], path, "unique reviewed excerpt"))
            markers.append({"path": path, "blob": docs[path],
                            "line": data[:data.index(text)].count("\n") + 1, "excerpt": text})
        nominations = []
        for endpoints in item["pair_dispositions"]:
            pair = tuple(sorted(endpoints))
            require(len(pair) == 2 and any(m["path"] == pair[0] for m in markers) and
                    any(m["path"] == pair[1] for m in markers), (item["id"], pair))
            nominated = sorted(pairs.get(pair, ()))
            if nominated:
                handled.add(pair)
            nominations.append({"paths": list(pair), "nominated_by": nominated})
        results.append({**item, "evidence": markers, "pair_dispositions": nominations})
    return results, handled


def technical_checks():
    """Check selected claims using separate analyses of pinned sources and receipts."""
    artifacts = {}

    def text(path):
        data = git("show", f"{PIN}:{path}").decode()
        artifacts[path] = {"blob": git("rev-parse", f"{PIN}:{path}").decode().strip(),
                           "sha256": fold(data)}
        return data

    test_root = "research/PROTOTYPES/RT-04-01"
    test_files = ("test_rt03_feasibility_outcomes.py", "test_rt03_sympy_predicate_paths.py")
    tests = {}
    for name in test_files:
        parsed = ast.parse(text(f"{test_root}/{name}"))
        tests[name] = sorted(node.name for node in ast.walk(parsed)
                             if isinstance(node, ast.FunctionDef) and node.name.startswith("test_"))
    require([len(tests[name]) for name in test_files] == [8, 3], "distinct Scenario 102 test inventories")

    copied = text("research/references/snapshots/REAPI/remote_execution.proto")
    reapi = json.loads(text(f"{RT00}/REAPI-IMPORT-CLOSURE-01/evidence.json"))
    root = "build/bazel/remote/execution/v2/remote_execution.proto"
    imported = sorted(re.findall(r'(?m)^import "([^"]+)";', copied))
    require(imported == sorted(reapi["inputs"][root]["imports"]) and
            fold(copied) == reapi["inputs"][root]["sha256"], "exact local REAPI source and direct imports")
    pending = [root]
    seen = set()
    edges = set()
    while pending:
        path = pending.pop()
        if path not in seen:
            seen.add(path)
            for dependency in reapi["inputs"][path]["imports"]:
                edges.add((path, dependency))
                pending.append(dependency)
    require(len(imported) == 8 and len(seen) == len(reapi["inputs"]) == reapi["protoc"]["file_descriptors"] == 15 and
            len(edges) == 23, "REAPI import closure")
    included = git("ls-tree", "-r", "--name-only", PIN, "--", "research/references/snapshots/REAPI").decode().splitlines()
    require(not any(file.endswith("/" + path) for file in included for path in imported),
            "direct imports remain outside the local reference snapshot")

    scoped = json.loads(text("research/language-design/RT-02/SCOPED-PROVENANCE-01/evidence.json"))
    comparisons = {}
    for label, local_override in (("implicit_narrower_rule", False), ("exact_local_override", True)):
        predicted = {}
        for audience, result in scoped["contexts"]:
            allowed = ["forbidden"] if result == "failed" else ["5"]
            if audience == "retail" and result == "succeeded":
                allowed = ["7"] if local_override else ["5", "7"]
            predicted[f"{audience}/{result}"] = {"alternatives": allowed,
                                                 "status": "GROUNDED" if len(allowed) == 1 else "CONFLICT"}
        observed = {name: {key: cell[key] for key in ("alternatives", "status")}
                    for name, cell in scoped["cases"][label]["cells"].items()}
        require(observed == predicted, ("authority scope", label))
        comparisons[label] = predicted

    source_rt38 = "research/runtime-and-systems/RT-38"
    earlier = json.loads(text(f"{source_rt38}/SEL4-X64-BOCHS-BOOT-01/evidence.json"))
    later = json.loads(text(f"{source_rt38}/SEL4-X64-LOADER-MATERIAL-01/evidence.json"))
    profiles = {}
    for name, row in later["profiles"].items():
        require(row["media"] == earlier["results"][name]["media"], ("exact GRUB media", name))
        segments = sorted(row["segments"], key=lambda segment: segment["physical"])
        require(len(segments) == 3 and all(a["physical"] + a["memory_bytes"] <= b["physical"]
                                          for a, b in zip(segments, segments[1:])),
                ("segment nonoverlap", name))
        require(all(piece["file_bytes"] + piece["zero_tail_bytes"] == piece["memory_bytes"]
                    and set(piece["negative_controls"].values()) == {"refused"} for piece in segments),
                ("segment receipt accounting", name))
        profiles[name] = {
            "file_prefix_bytes": sum(segment["file_bytes"] for segment in segments),
            "zero_tail_bytes": sum(segment["zero_tail_bytes"] for segment in segments),
            "total_memory_bytes": sum(segment["memory_bytes"] for segment in segments),
            "reported_refused_byte_mutations": sum(len(segment["negative_controls"]) for segment in segments),
        }
        require(profiles[name]["total_memory_bytes"] == 8582485, ("complete checked byte count", name))

    scw5_source = text("research/PROTOTYPES/DEPENDENCY-GRAPH-01/logos_binding/"
                       "SCW-05-DECLARATION-CONTEXT-BREAKDOWN.md")
    complete = re.findall(r"(?m)^- \[x\] \*\*SCW-05\.([1-7])", scw5_source)
    require(complete == list("1234567") and "**Status:** Complete" in scw5_source, "historic SCW-05 status repair")
    return {"artifacts": artifacts, "scenario_102_test_methods": tests,
            "completed_scw_05_task_rows_at_pin": len(complete),
            "reapi_reconstructed_graph": {"direct_import_files_absent_locally": imported,
                                          "reachable_files": len(seen), "direct_plus_transitive_edges": len(edges)},
            "scoped_requirement_cases_independently_derived": comparisons,
            "grub_material_receipt_totals": profiles}


def historical_register(review):
    """Retain every old register row and identify the portions inspected in this pass."""
    previous, digest = old_evidence(LEGACY)
    by_id = defaultdict(list)
    for item in review:
        for old_id in item["legacy_register_ids"]:
            by_id[old_id].append(item["id"])
    require(set(by_id) <= {row["id"] for row in previous["records"]}, "legacy register links")
    return {"source_sha256": digest, "source": LEGACY,
            "rows": [{"id": row["id"], "historical_status": row["status"], "historical_class": row["class"],
                      "topic": row["topic"], "scoped_review_links": by_id.get(row["id"], [])}
                     for row in previous["records"]]}


def generate(review, strong_review):
    """Emit the complete machine queue and the portion given exact substantive dispositions."""
    docs = tree()
    sources = {path: oid for path, oid in docs.items() if path.startswith("research/")}
    id_index = indexed_ids(docs)
    rows = [row for source, text in document_stream(sources)
            for row in cue_rows(source, text, docs, id_index)]
    pairs = occurrence_pairs(rows)
    triage = {int(index): (category, digest)
              for category, findings in strong_review.items() for index, digest in findings.items()}
    strong_with_targets = {row["id"] for row in rows
                           if row["targets"] and row["cues"].keys() & {"replacement", "conflict"}}
    require(triage.keys() == strong_with_targets and len(triage) == sum(map(len, strong_review.values())),
            "exhaustive reviewed strong blocks with target candidates")
    for row in rows:
        if row["id"] in triage:
            category, digest = triage[row["id"]]
            require(row["raw_block_sha256"] == digest, (row["id"], "reviewed strong block bytes"))
            row["strong_block_reading"] = category
    inherited, inherited_digest = checked_historical(docs, pairs)
    judgments, handled = adjudications(review, docs, pairs)
    pending = []
    state_counts = Counter()
    for pair, signals in sorted(pairs.items()):
        previous = inherited.get(pair)
        unchanged = previous and previous["both_endpoint_blobs_unchanged"]
        state = "pending"
        if pair in handled:
            state = "scoped_disposition_this_pass"
        elif unchanged:
            state = "earlier_review_same_endpoint_blobs"
        references = {signal: sorted(indices) for signal, indices in sorted(signals.items())}
        eligible = {index for indices in signals.values() for index in indices}
        categories = sorted({cue for index in eligible for cue in rows[index - 1]["cues"]})
        state_counts[state] += 1
        pending.append({"paths": pair, "occurrences_by_signal": references, "cues": categories,
                        "state": state, "older_review": previous})
    summary = {
        "schema": "llmlang.rt00.supersession-contradiction.v1",
        "checkpoint": PIN, "python": platform.python_version(), "markdown_it": markdown_it.__version__,
        "documents": len(sources),
        "cue_blocks": len(rows), "cues_by_category": Counter(cue for row in rows for cue in row["cues"]),
        "cue_blocks_without_targets": sum(not row["targets"] for row in rows),
        "unresolved_endpoint_occurrences": sum(not blob for row in rows for _, blob, _, _, _ in row["targets"]),
        "candidate_pairs": len(pairs), "pair_states": state_counts,
        "candidate_pairs_by_signal": Counter("+".join(row["occurrences_by_signal"]) for row in pending),
        "pending_distinct_strong_pairs": sum(
            row["state"] == "pending" and bool({"replacement", "conflict"} & set(row["cues"]))
            for row in pending
        ),
        "adjudicated_pair_count": sum(len(row["pair_dispositions"]) for row in judgments),
        "target_occurrences_at_historical_commit": sum(
            revision != PIN for row in rows for _, _, revision, _, _ in row["targets"]
        ),
        "prior_pair_ledger_sha256": inherited_digest,
        "adjudicated_clusters": judgments, "controls": controls(rows, pairs),
        "legacy_register": historical_register(judgments),
        "reviewed_targeted_strong_blocks_by_reading": Counter(category for category, _ in triage.values()),
        "selected_independent_checks": technical_checks(),
        "pending_by_cue": Counter(
            type_ for row in pending if row["state"] == "pending" for type_ in row["cues"]
        ),
    }
    return summary, rows, pending


def formatted_artifact(data):
    """Serialize the machine queue compactly with one JSON row per occurrence or pair."""
    return "".join(json.dumps(row, ensure_ascii=False, separators=(",", ":"), sort_keys=True) + "\n" for row in data)


def main():
    """Replay the inventory and compare or write the three evidence files."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("artifact_dir", type=Path)
    parser.add_argument("--verify", action="store_true")
    args = parser.parse_args()
    source = Path(__file__).with_name("review.json")
    strong = source.with_name("strong-block-review.json")
    summary, rows, pending = generate(json.loads(source.read_bytes()), json.loads(strong.read_bytes()))
    artifacts = {
        "evidence.json": json.dumps(summary, ensure_ascii=False, indent=2, sort_keys=True) + "\n",
        "occurrences.jsonl": formatted_artifact(rows), "pairs.jsonl": formatted_artifact(pending),
    }
    for filename, data in artifacts.items():
        target = args.artifact_dir / filename
        if args.verify:
            require(target.read_text(encoding="utf-8") == data, target)
        else:
            target.write_text(data, encoding="utf-8")


if __name__ == "__main__":
    main()
