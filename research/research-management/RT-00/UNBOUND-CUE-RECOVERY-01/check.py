#!/usr/bin/env python3
"""Resolve only exact same-block identifiers in frozen RT-00 unbound cue blocks."""

from collections import Counter, defaultdict
import csv
from hashlib import sha256
import json
from pathlib import Path, PurePosixPath
import platform
import posixpath
import re
import subprocess

HERE = Path(__file__).resolve().parent
BASE = "c85c8a892d035670601ee456259013083dc5a555"
PIN = "04f9aaac6050cefc3edf97aad24be4bf406362e8"
QUEUE = "research/research-management/RT-00/SUPERSESSION-CONTRADICTION-01"
STRONG = {"conflict", "replacement"}
FILE = re.compile(r"(?<![\w/.-])(?:[\w.-]+/)*[\w.-]+\.mdx?(?![\w/.-])", re.IGNORECASE)
IDENTIFIER = re.compile(r"(?<![\w-])(?:SCW|COR)-[0-9]{2}(?![\w-])", re.IGNORECASE)
ID_BASENAME = re.compile(r"(?:RESEARCH-)?((?:SCW|COR)-[0-9]{2})(?:-|\.mdx?$)", re.IGNORECASE)
URL = re.compile(r"https?://[^\s<>\])]+", re.IGNORECASE)


def require(condition, reason):
    if not condition:
        raise SystemExit(f"Unbound evidence mismatch: {reason}")


def git(*args):
    return subprocess.check_output(["git", *args])


def digest(data):
    return sha256(data).hexdigest()


def tracked_roster():
    """Keep the original first-party research document and ADR path multimap."""
    paths = {}
    for line in git("ls-tree", "-r", "-z", BASE, "research", "draft/adr", "PLAN.md").decode().split("\0"):
        if not line:
            continue
        metadata, path = line.split("\t", 1)
        _, kind, oid = metadata.split()
        if kind == "blob" and PurePosixPath(path).suffix.lower() in {".md", ".mdx"} and (
                not path.startswith("research/references/")):
            paths[path] = oid
    return paths


def stream_git_objects(paths):
    """Stream each selected blob by exact ID without unpacking a checkout."""
    with subprocess.Popen(["git", "cat-file", "--batch"], stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE) as proc:
        for path, oid in sorted(paths.items()):
            proc.stdin.write(f"{oid}\n".encode())
            proc.stdin.flush()
            actual, kind, size = proc.stdout.readline().decode().split()
            body = proc.stdout.read(int(size))
            require(actual == oid and kind == "blob" and proc.stdout.read(1) == b"\n", path)
            yield path, body
        proc.stdin.close()
        require(proc.wait() == 0, "Git batch reader")


def normalize(text):
    return " ".join(text.casefold().split())


def indexes(blobs):
    """Index exact filename, long top-level title and registered work-package spelling."""
    by_path, by_name, by_title, by_id = (defaultdict(list) for _ in range(4))
    for path, body in blobs:
        name = PurePosixPath(path).name
        by_path[path.casefold()].append(path)
        by_name[name.casefold()].append(path)
        heading = re.search(r"(?m)^# +(\S[^\r\n]*)$", body.decode("utf-8"))
        if heading is not None:
            title = normalize(heading[1])
            if len(title) >= 30 and len(re.findall(r"\b\w+\b", title)) >= 5:
                by_title[title].append(path)
        match = ID_BASENAME.match(name)
        if match:
            by_id[match[1].casefold()].append(path)
    return by_path, by_name, by_title, by_id


def extract(text, lookup, relative_to=None):
    """Return separate candidates and unresolved explicit names from one exact source block."""
    by_path, by_name, by_title, by_id = lookup
    text = URL.sub("", text)
    folded = normalize(text)
    refs = {}
    missing = []
    for match in FILE.finditer(text):
        token = match[0]
        target = token
        if relative_to and token.startswith(("./", "../")):
            target = posixpath.normpath(posixpath.join(posixpath.dirname(relative_to), token))
        table = by_path if "/" in target else by_name
        paths = table.get(target.casefold(), [])
        if "/" in target:
            paths = [path for path in paths if path == target]
        if paths:
            refs[("filename", token)] = paths
        else:
            missing.append(token)
    for match in IDENTIFIER.finditer(text):
        token = match[0]
        paths = by_id.get(token.casefold(), [])
        if paths:
            refs[("study-id", token)] = paths
        else:
            missing.append(token)
    for title, paths in by_title.items():
        if title in folded and re.search(r"(?<!\w)" + re.escape(title) + r"(?!\w)", folded):
            refs[("title", title)] = paths
    return sorted(refs.items()), sorted(set(missing))


def recovery_status(source, refs, missing):
    external = sorted({path for _, paths in refs for path in paths} - {source})
    if len(external) > 1:
        status = "ambiguous"
    elif missing:
        status = "explicit-target-unresolved"
    elif len(external) == 1:
        status = "unique"
    elif refs:
        status = "self-only"
    else:
        status = "no-explicit-target"
    return status, external


def negative_controls():
    """Exercise unique, duplicate, absent, self and boundary behavior with a separate tiny corpus."""
    first = "research/one/REPORT.md"
    duplicate = "research/two/REPORT.md"
    own = "research/COR-27-DESIGN.md"
    title = b"# Candidate semantics report for native replay"
    lookup = indexes([
        (first, title), (duplicate, b"# Distinct claims for another report"),
        (own, b"# Candidate scope for a helper caller"),
    ])
    cases = {
        "qualified": ("replaces research/one/REPORT.md", "unique", [first]),
        "ambiguous": ("replaces REPORT.md", "ambiguous", [first, duplicate]),
        "absent": ("replaces MISSING.md", "explicit-target-unresolved", []),
        "bare-self": ("conflicts inside COR-27", "self-only", []),
        "literal-title": ("compare Candidate semantics report for native replay", "unique", [first]),
        "substring": ("compare XCandidate semantics report for native replay", "no-explicit-target", []),
        "foreign-url": ("replaces https://example.test/REPORT.md", "no-explicit-target", []),
        "unique-plus-absent": ("replaces research/one/REPORT.md and MISSING.md",
                               "explicit-target-unresolved", [first]),
    }
    reported = {}
    for name, (case, expected_status, expected_paths) in cases.items():
        actual = recovery_status(own, *extract(case, lookup))
        require(actual == (expected_status, expected_paths), (name, actual))
        reported[name] = expected_status
    resolved = extract("updates ../two/REPORT.md", lookup, relative_to="research/one/SOURCE.md")
    escaped = extract("updates ../../../REPORT.md", lookup, relative_to="research/one/SOURCE.md")
    require(recovery_status(own, *resolved) == ("unique", [duplicate]), "source-relative destination")
    require(recovery_status(own, *escaped) == ("explicit-target-unresolved", []), "relative path root escape")
    return dict(reported, source_relative="unique", source_relative_escape="explicit-target-unresolved")


def recover():
    """Reconstruct the exact selected source spans and join explicit matches."""
    data = {}
    for name in ("occurrences.jsonl", "pairs.jsonl", "evidence.json"):
        data[name] = git("show", f"{PIN}:{QUEUE}/{name}")
    occurrences = [json.loads(line) for line in data["occurrences.jsonl"].splitlines()]
    unbound = [row for row in occurrences if not row["targets"] and STRONG.intersection(row["cues"])]
    summary = json.loads(data["evidence.json"])
    require(len(occurrences) == summary["cue_blocks"] == 767 and summary["checkpoint"] == BASE,
            "original occurrence population")
    require(len(unbound) == summary["cue_blocks_without_targets"] == 379 and
            len({row["id"] for row in unbound}) == len(unbound), "unbound population")
    pairs = {tuple(row["paths"]): {"ordinal": i, "state": row["state"], "cues": row["cues"]}
             for i, row in enumerate(map(json.loads, data["pairs.jsonl"].splitlines()), 1)}
    require(len(pairs) == summary["candidate_pairs"] == 671, "original pair keys")
    roster = tracked_roster()
    initial = {path: oid for path, oid in roster.items() if path != "PLAN.md"}
    lookup = indexes(stream_git_objects(initial))
    extended_lookup = tuple(mapping.copy() for mapping in lookup)
    plan_lookup = indexes(stream_git_objects({"PLAN.md": roster["PLAN.md"]}))
    for group, plan_group in zip(extended_lookup, plan_lookup, strict=True):
        for key, paths in plan_group.items():
            group[key] = [*group.get(key, []), *paths]
    spans_by_source = defaultdict(list)
    for row in unbound:
        spans_by_source[row["source"]].append(row)
    identities = {path: git("rev-parse", f"{BASE}:{path}").decode().strip() for path in spans_by_source}
    results = {}
    for path, body in stream_git_objects(identities):
        lines = body.decode("utf-8").splitlines()
        for row in spans_by_source[path]:
            first, last = row["lines"]
            block = "\n".join(lines[first - 1:last])
            require(row["blob"] == identities[path] and digest(block.encode()) == row["raw_block_sha256"],
                    (row["id"], "exact archived block"))
            original_status, _ = recovery_status(path, *extract(block, lookup))
            refs, missing = extract(block, extended_lookup, relative_to=path)
            status, external = recovery_status(path, refs, missing)
            results[row["id"]] = {
                "source": path, "source_blob": row["blob"], "lines": row["lines"],
                "raw_block_sha256": row["raw_block_sha256"], "cues": row["cues"],
                "status": status, "original_rule_status": original_status, "matches": [[kind, token, paths] for (kind, token), paths in refs],
                "unresolved_names": missing, "endpoint_candidates": [[item, roster[item]] for item in external],
                "prior_pair": pairs.get(tuple(sorted([path, external[0]]))) if status == "unique" else None,
            }
    require(len(results) == len(unbound), "all original source records accounted for")
    return results, roster, {name: digest(blob) for name, blob in data.items()}


def judgments(rows):
    """Require a semantic reading for all unique pairs and the entire author-scope census."""
    definitions = (
        ("source-roles.tsv", "role",
         {key for key, row in rows.items() if row["source"].startswith("research/research-management/")}),
        ("recovered-pairs.tsv", "disposition",
         {key for key, row in rows.items() if row["status"] == "unique"}),
    )
    categories = {
        "role": {"document", "historical", "method", "technical"},
        "disposition": {"checklist-context", "evidence-pointer", "known-lineage-context"},
    }
    counts = {}
    for filename, category, expected in definitions:
        review_file = HERE / filename
        seen = set()
        totals = Counter()
        with review_file.open() as handle:
            for item in csv.DictReader(handle, delimiter="\t"):
                identifier = int(item["id"])
                value = item[category]
                statement = item["reading" if category == "role" else "scope"]
                require(identifier in expected - seen and value in categories[category] and statement,
                        (filename, identifier, "explicit and unique adjudication"))
                rows[identifier][category] = value
                totals[value] += 1
                seen.add(identifier)
        require(seen == expected, (filename, "missing readings"))
        counts[category] = {"counts": totals, "sha256": digest(review_file.read_bytes())}
    return counts


def applicability(rows):
    """Keep the exact checkpoint endpoint blobs separate from the recovered archival identities."""
    evidence = {}
    for key, row in rows.items():
        if row["status"] != "unique":
            continue
        path, archived = row["endpoint_candidates"][0]
        from_before = git("rev-parse", f"{BASE}:{path}").decode().strip()
        from_after = git("rev-parse", f"{PIN}:{path}").decode().strip()
        source_before = row["source_blob"]
        source_after = git("rev-parse", f"{PIN}:{row['source']}").decode().strip()
        require(archived == from_before and row["prior_pair"] is None, (key, "recovered archival pair"))
        require(from_after == archived or path == "PLAN.md", (key, "changed destination needs fresh scope review"))
        require(source_after == source_before, (key, "changed source needs fresh scope review"))
        evidence[key] = {"current_source_blob": source_after, "current_endpoint_blob": from_after}
    require(len(evidence) == 8, "eight unique reviewed pairs")
    return evidence


def main():
    controls = negative_controls()
    rows, roster, inputs = recover()
    final_counts = Counter(row["status"] for row in rows.values())
    initial_counts = Counter(row["original_rule_status"] for row in rows.values())
    require(final_counts == {"unique": 8, "ambiguous": 5, "explicit-target-unresolved": 4,
                             "self-only": 2, "no-explicit-target": 360}, "final observed categories")
    addressed = judgments(rows)
    require(sum(addressed["role"]["counts"].values()) == 157, "author-scope denominator")
    output = {
        "schema": "llmlang.rt00.unbound-cue-recovery.v1", "baseline": BASE, "review_checkpoint": PIN,
        "git": git("--version").decode().strip(), "python": platform.python_version(),
        "initial_counts": initial_counts, "counts": final_counts, "rows": rows, "roster_size": len(roster),
        "roster_sha256": digest(json.dumps(roster, sort_keys=True).encode()), "input_digests": inputs,
        "controls": controls, "reviewed": addressed, "unique_pair_current_endpoints": applicability(rows),
    }
    print(json.dumps(output, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
