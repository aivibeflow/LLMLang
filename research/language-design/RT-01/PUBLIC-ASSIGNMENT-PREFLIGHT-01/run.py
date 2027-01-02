"""Audit public starter, staged disclosure and variant design coverage without opening private fixtures."""

from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import re
import runpy
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
TASKS = ROOT / "agent-test-tasks"
EXAMPLES = TASKS / "examples"
PUBLIC = runpy.run_path(str(TASKS / "assignment.py"))
IDS = tuple(f"T{number:02d}" for number in range(1, 70))


def hash_bytes(content):
    """Identify public source material used in a prepared fixture."""
    return sha256(content).hexdigest()


def variants():
    """Enumerate only the declared public two-dimensional design matrix."""
    rows = {}
    for line in (TASKS / "VARIANTS.md").read_text().splitlines():
        if not re.match(r"^\| T\d{2} \|", line):
            continue
        task, alternatives, conditions = (segment.strip() for segment in line.split("|")[1:-1])
        assert task not in rows
        dimensions = [item.strip() for item in alternatives.split(",")]
        conditions = conditions.split(" or ")
        assert len(set(dimensions)) == len(dimensions) == 5, task
        assert len(set(conditions)) == len(conditions) == 2, task
        rows[task] = {"rule_dimensions": dimensions, "fixture_conditions": conditions,
                      "planned_public_cells": len(dimensions) * len(conditions)}
    assert set(rows) == set(IDS)
    return rows


def availability(text):
    """Read the exact starter instructions and identify public parent and artifact anchors."""
    line, = re.findall(r"^\*\*Starting point\.\*\* (.+)$", text, flags=re.MULTILINE)
    tasks = sorted(set(re.findall(r"\bT\d{2}\b", line)))
    files = [ref for ref in re.findall(r"\]\(([^)]+)\)", line)
             if not re.match(r"T\d{2}-", ref) and "://" not in ref and "#" not in ref]
    assert all((EXAMPLES / file).is_file() for file in files), line
    if files:
        kind = "public-artifact-link"
    elif tasks:
        kind = "depends-on-public-assignment"
    elif "empty" in line.lower():
        kind = "explicit-empty-start"
    else:
        kind = "described-starter"
    return kind, tasks, files


def brief_check(task, release):
    """Check observable public-role disclosures from the ordinary assignment exporter."""
    rendered = PUBLIC["brief"](task, release)
    assert rendered.startswith("# " + task + ".")
    assert "**Change.**" in rendered
    assert all(marker not in rendered for marker in (
        "secret.md", "Independent check.", "Contract obligations.", "Additional minimum capability",
    ))
    assert not re.search(r"\bT\d{2}\.\d{2}\b", rendered)
    assert ("**Formal deliverable.**" in rendered) == ("T31" <= task <= "T55")
    if release is not None:
        assert re.findall(r"^\| (\d+) \|", rendered, flags=re.MULTILINE) == list(map(str, range(1, release + 1)))
    return {"release": release, "public_brief_sha256": hash_bytes(rendered.encode())}


def frozen_check(task, root):
    """Exercise ordinary preparation and read public file hashes for a frozen role."""
    workspace = root / task
    receipt = PUBLIC["workspace"](task, workspace, prepare=True)
    expected, output = PUBLIC["project"](task)
    assert receipt["output"] == output
    assert set(path.name for path in workspace.iterdir()) == {"brief.md", expected}
    assert all(path.stat().st_mode & 0o777 == 0o444 for path in workspace.iterdir())
    return {"project": expected, "role": "author" if output == "contract.md" else "auditor",
            "baseline_sha256": receipt["baseline_sha256"],
            "project_sha256": hash_bytes((workspace / expected).read_bytes())}


def depth(dependencies):
    """Order public parent edges without treating a task link as availability of an implementation."""
    levels = {}
    pending = set(dependencies)
    while pending:
        leaves = sorted(task for task in pending if all(parent in levels for parent in dependencies[task]))
        assert leaves, "The public assignment dependency declarations contain a cycle"
        for task in leaves:
            levels[task] = 1 + max((levels[parent] for parent in dependencies[task]), default=0)
            pending.remove(task)
    return levels


def main():
    """Produce a public preflight ledger for every base task and all five staged releases."""
    matrix = variants()
    work_map = (EXAMPLES / "README.md").read_text()
    assert tuple(re.findall(r"^\| (T\d{2}) \|", work_map, flags=re.MULTILINE)) == IDS
    records = {}
    dependencies = {}
    with TemporaryDirectory(prefix="llmlang-public-roster-") as temp:
        for task in IDS:
            source, = EXAMPLES.glob(f"{task}-*.md")
            text = source.read_text()
            availability_kind, parents, paths = availability(text)
            assert set(parents) <= set(IDS) - {task}
            dependencies[task] = parents
            releases = range(1, 6) if task == "T30" else (None,)
            record = {"source": str(source.relative_to(ROOT)), "source_sha256": hash_bytes(source.read_bytes()),
                      "starter_class": availability_kind, "starting_assignments": parents, "starting_files": paths,
                      "rendered_releases": [brief_check(task, release) for release in releases],
                      "public_design": matrix[task]}
            if "T56" <= task:
                record["frozen_role"] = frozen_check(task, Path(temp))
            records[task] = record
    levels = depth(dependencies)
    roles = [row["frozen_role"] for row in records.values() if "frozen_role" in row]
    pairs = paired_projects(roles)
    assert len(pairs) == 7
    print(json.dumps({
        "public_inputs": {str(p.relative_to(ROOT)): hash_bytes(p.read_bytes()) for p in (
            TASKS / "assignment.py", TASKS / "VARIANTS.md", EXAMPLES / "README.md", EXAMPLES / "FORMAL-RULES.md",
        )},
        "public_assignments": len(records), "rendered_packets": sum(len(record["rendered_releases"]) for record in records.values()),
        "public_design_cells": sum(row["public_design"]["planned_public_cells"] for row in records.values()),
        "starter_counts": dict(sorted(Counter(row["starter_class"] for row in records.values()).items())),
        "dependency_edges": sum(map(len, dependencies.values())), "maximum_parent_chain_tasks": max(levels.values()),
        "frozen_role_projects": pairs, "sealed_or_scored_cases_in_this_experiment": 0, "records": records,
    }, indent=2))


def paired_projects(roles):
    """Check that the two fixed roles share identical project bytes but distinct briefs."""
    result = {}
    for role in roles:
        project = role["project"]
        result.setdefault(project, []).append(role)
    for participants in result.values():
        assert {entry["role"] for entry in participants} == {"author", "auditor"}
        assert len({entry["project_sha256"] for entry in participants}) == 1
        assert len({entry["baseline_sha256"] for entry in participants}) == 2
    return result


if __name__ == "__main__":
    main()
