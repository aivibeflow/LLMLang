"""Protect open obligations and check evidence for newly satisfied criteria.

Only read Git objects and submitted files. Never execute a command from a report.
"""

from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import sys

from check_research_registry import REGISTRY, ROOT, git, load_registry, prose, require, unique_fields

CHECKER = "tools/check_research_transitions.py"
BLOCK = re.compile(r"^```research-verdict[ \t]*\n(.*?)^```[ \t]*$", re.M | re.S)
DSPY = "dspy-instruction-optimization"
PAIRED = {
    "source-blind-reconstruction", "backend-mode-alternatives", "context-recovery-trials",
    "syntax-profile-trials", "sglang-generation-and-branching", "lmql-operation-constraints",
    "baml-client-parsing", "guidance-dependent-fields", "outlines-typed-schemas",
    "xgrammar-conformance", DSPY, "vllm-sglang-prefix-reuse",
}


def commit_id(value):
    require(isinstance(value, str) and re.fullmatch("[a-f0-9]{40}", value),
            "expected a full Git commit ID")
    return value


def registry_at(root, revision):
    paths = git(root, "ls-tree", "-r", "--name-only", commit_id(revision), REGISTRY)
    return {s["id"]: s for path in paths.splitlines() if path.endswith(".json")
            for s in json.loads(git(root, "show", f"{revision}:{path}"))["studies"]}


def comparisons(root, base, previous, upstream=None):
    """During registry rollout the PR base has no studies. Anchor at first enforcement."""
    head = git(root, "rev-parse", "HEAD").strip()
    refs = {head}
    if upstream:
        refs.add(commit_id(upstream))
    if base:
        refs.add(commit_id(base))
    if previous:
        refs.add(commit_id(previous))
    if base and not git(root, "ls-tree", base, CHECKER):
        introduced = git(root, "log", "--diff-filter=A", "--format=%H", "HEAD", "--", CHECKER)
        if introduced:
            refs.add(introduced.splitlines()[-1])
    for rev in sorted(refs):
        old = registry_at(root, rev)
        if old:
            yield rev, old


def artifact(root, path):
    require(isinstance(path, str) and path.startswith("research/")
            and not path.startswith(("research/templates/", "research/references/", REGISTRY + "/"))
            and Path(path).as_posix() == path and ".." not in Path(path).parts
            and not re.search(r"[\s\\:*?\[\]]", path), f"invalid research artifact {path!r}")
    file = root / path
    require(file.resolve() == file and file.is_file() and file.stat().st_size > 0
            and git(root, "ls-files", "--", path).strip() == path,
            f"expected a tracked, nonempty research artifact at {path}")
    return path


def ancestor(root, before, after):
    require(git(root, "merge-base", before, after).strip() == before and before != after,
            f"{before} must precede {after}")


def published(root, pin):
    require(isinstance(pin, dict) and set(pin) == {"commit", "path"}, "need commit and path")
    rev, path = commit_id(pin["commit"]), artifact(root, pin["path"])
    require(git(root, "merge-base", rev, "HEAD").strip() == rev, f"unreachable commit {rev}")
    require(git(root, "rev-parse", f"{rev}:{path}") == git(root, "hash-object", "--", path),
            f"changed after publication at {rev}: {path}")
    return rev


def evidence_blocks(text):
    for block in BLOCK.findall(text):
        item = json.loads(block, object_pairs_hook=unique_fields)
        require(isinstance(item, dict), "expected a research-verdict object")
        yield item


def check_verdict(root, study, criterion, revisions, previous, inherited_base=None):
    key, cid = study["id"], criterion["id"]
    where = f"{key}/{cid}"
    matches = []
    for rid in criterion["evidence"]:
        report = study["reports"][rid]
        for block in evidence_blocks((root / report).read_text(encoding="utf-8")):
            if (block.get("study"), block.get("criterion")) == (key, cid):
                matches.append((report, block))
    require(len(matches) == 1, f"{where}: need one research-verdict in cited evidence")
    report, item = matches[0]
    for rev in revisions:
        if git(root, "ls-tree", rev, "--", report):
            old = git(root, "show", f"{rev}:{report}")
            for prior in evidence_blocks(old):
                if (prior.get("study"), prior.get("criterion")) == (key, cid):
                    require(prior.get("observations") != item.get("observations"),
                            f"{where}: supply new observations after reopening")
    fields = ["outcome", "limitations"]
    if key in PAIRED:
        fields += ["controls", "paired_analysis", "cost"]
    for field in fields:
        require(prose(item.get(field)), f"{where}: missing {field}")
    rev = published(root, item.get("protocol"))
    initial = registry_at(root, rev).get(key, {})
    require(initial.get("goal") == study["goal"] and any(
        c["id"] == cid and c["status"] == "open" and c["test"] == criterion["test"]
        for c in initial.get("criteria", [])), f"{where}: register this open test before measuring")
    separate = [report, item["protocol"]["path"], artifact(root, item.get("independent_check"))]
    if (key, cid) == (DSPY, "c2") or "selection" in item:
        freeze = published(root, item.get("selection"))
        ancestor(root, rev, freeze)
        require(not git(root, "ls-tree", rev, "--", item["selection"]["path"]),
                f"{where}: selection must be produced after the protocol")
        rev = freeze
        separate.append(item["selection"]["path"])
    if previous in revisions:
        # A result published on the base after the PR diverged must be
        # preregistered on that line of history. Keep all other checks,
        # including retention against both parents and observation ancestry.
        boundary = previous
        if inherited_base and not git(root, "diff", "--name-only", inherited_base, "--", report):
            boundary = inherited_base
        require(git(root, "merge-base", rev, boundary).strip() == rev,
                f"{where}: publish the protocol and selection before submitting results")
    observations = item.get("observations")
    require(isinstance(observations, list) and observations, f"{where}: missing observations")
    for value in observations:
        path = artifact(root, value)
        separate.append(path)
        # Staged new files have no commits yet. In CI every addition must follow the protocol.
        added = git(root, "log", "--full-history", "--diff-filter=A", "--format=%H", "HEAD", "--", path)
        for commit in added.splitlines():
            ancestor(root, rev, commit)
    blobs = git(root, "hash-object", "--", *separate).splitlines()
    require(len(set(blobs)) == len(separate), f"{where}: expected distinct evidence files")


def retain_evidence(root, revision, before, records):
    """A later PR may update prose, but must reopen a verdict if its inputs change."""
    if not git(root, "ls-tree", revision, CHECKER):
        return
    changed = set(git(root, "diff", "--no-renames", "--name-only", "-z",
                      revision, "--", "research").split("\0"))
    if not any(changed):
        return
    reports = {s["reports"][rid] for s in before.values() for c in s["criteria"]
               if c["status"] == "met" for rid in c["evidence"]}
    # Read only reports with receipts. Older studies have no verdict block.
    hits = subprocess.run(["git", "grep", "-l", "-F", "```research-verdict", revision,
                           "--", "research/*.md"], cwd=root, text=True, capture_output=True)
    require(hits.returncode in (0, 1), hits.stderr)
    for source in hits.stdout.splitlines():
        path = source.split(":", 1)[1]
        if path not in reports:
            continue
        current = list(evidence_blocks((root / path).read_text(encoding="utf-8")))
        for item in evidence_blocks(git(root, "show", source)):
            key, cid = item["study"], item["criterion"]
            if not any(c["id"] == cid and c["status"] == "met"
                       for c in before[key]["criteria"]):
                continue
            if not any(c["id"] == cid and c["status"] == "met"
                       for c in records[key]["criteria"]):
                continue
            inputs = [item["protocol"]["path"], item["independent_check"], *item["observations"]]
            if "selection" in item:
                inputs.append(item["selection"]["path"])
            require(item in current and not changed.intersection(inputs),
                    f"{key}/{cid}: reopen before changing verdict or supporting artifacts")


def check(root, base=None, previous=None):
    folder = root / "research/research-management/planning-and-synthesis"
    for path in folder.glob("PLAN-*"):
        require(not re.match(r"PLAN-(CONTINUATION|RECONCILIATION|SNAPSHOT)-", path.name)
                or (path.is_dir() and not any(path.iterdir())),
                f"{path.name}: remove plan archives and record evidence in the live study")
    records, _ = load_registry(root)
    newly_met = {}
    inherited = set()
    parents = git(root, "show", "-s", "--format=%P", "HEAD").split()
    # The event base can lag main. Only GitHub's checked-out PR merge
    # attests the first parent when it differs from the supplied base.
    # Retain both original comparisons and add that parent, including its
    # evidence retention checks, before classifying any inherited verdict.
    upstream = None
    if base and previous and len(parents) == 2:
        candidate = parents[0]
        github_merge = (os.getenv("GITHUB_EVENT_NAME") == "pull_request"
                        and re.fullmatch(r"refs/pull/[0-9]+/merge", os.getenv("GITHUB_REF", ""))
                        and os.getenv("GITHUB_SHA") == git(root, "rev-parse", "HEAD").strip())
        if ((candidate == base or (github_merge and
                                   git(root, "merge-base", commit_id(base), candidate).strip() == base))
                and git(root, "ls-tree", candidate, CHECKER)
                and git(root, "merge-base", commit_id(previous), parents[1]).strip() == previous):
            upstream = candidate
    for revision, before in comparisons(root, base, previous, upstream):
        require(before.keys() <= records.keys(), f"lost studies {sorted(before.keys() - records.keys())}")
        for key, study in records.items():
            old = before.get(key, {})
            if revision == upstream and study == old:
                inherited.add(key)
            require(not old or old["goal"] == study["goal"], f"{key}: retain the original goal")
            prior = {c["id"]: c for c in old.get("criteria", [])}
            current = {c["id"]: c for c in study["criteria"]}
            require(prior.keys() <= current.keys(), f"{key}: lost criteria {sorted(prior.keys() - current.keys())}")
            for cid, criterion in current.items():
                was = prior.get(cid, {})
                require(not was or was["test"] == criterion["test"],
                        f"{key}/{cid}: retain original test and append any new scope")
                cited = {study["reports"][rid] for rid in criterion["evidence"]}
                retained = {old["reports"][rid] for rid in was.get("evidence", [])}
                require(retained <= cited, f"{key}/{cid}: lost supporting reports")
                if criterion["status"] == "met" and was.get("status") != "met":
                    newly_met.setdefault((key, cid), set()).add(revision)
        retain_evidence(root, revision, before, records)
    for (key, cid), revisions in newly_met.items():
        criterion = next(c for c in records[key]["criteria"] if c["id"] == cid)
        check_verdict(root, records[key], criterion, revisions, previous,
                      upstream if key in inherited else None)
    print(f"Research obligations retained, {len(newly_met)} new criterion verdicts verified")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base")
    parser.add_argument("--previous")
    args = parser.parse_args()
    try:
        check(ROOT, args.base, args.previous)
    except (ValueError, OSError, subprocess.CalledProcessError, TypeError, KeyError) as error:
        sys.exit(f"Research transitions: {error}")
