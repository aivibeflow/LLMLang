"""Validate the implementation plan registers directly in Markdown."""
from collections import Counter
from graphlib import CycleError, TopologicalSorter
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[1]
HEADER = "| ID | Status | Depends on | ADRs | Edition / profile | Acceptance | Negative control | Evidence | Remaining |"
STATES = {"planned", "ready", "in_progress", "blocked", "partial", "done"}
AUDIT_STATES = ("DONE", "PARTIAL", "NOT VERIFIED")
SLICES = {"D00:P01", "D05:P01", "T13:offload"}


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def rows(text, header, size):
    lines = text.splitlines()
    require(lines.count(header) == 1, "expected one task table")
    start = lines.index(header)
    require(start + 1 < len(lines) and re.fullmatch(r"[ |:-]+", lines[start + 1]),
            "missing table separator")
    for line in lines[start + 2:]:
        if not line.strip():
            break
        fields = [cell.strip() for cell in line.strip("|").split("|")]
        require(line.startswith("|") and line.endswith("|") and len(fields) == size and all(fields),
                f"expected {size} populated cells near {line[:30]}")
        yield fields


def audit_edges(value):
    """Expand the existing numbered ADR implementation table without inferring order."""
    if value == "—":
        return []
    result = []
    for item in value.removesuffix(" (baseline)").split(","):
        span = re.fullmatch(r"(\d{3})(?:–(\d{3}))?", item.strip())
        require(span, f"invalid audit dependency {item}")
        first, last = int(span[1]), int(span[2] or span[1])
        require(first <= last, f"reversed range {item}")
        result.extend(f"U{i:03}" for i in range(first, last + 1))
    return result


def audit(text):
    header = next((line for line in text.splitlines() if line.startswith("| No. | Agent task")), "")
    require(header, "missing ADR task header")
    counts = Counter()
    for n, row in enumerate(rows(text, header, 7), 1):
        key, task, acceptance, status, evidence, deps, scope = row
        require(key == f"{n:03}", f"missing or duplicate task U{n:03}")
        require(status in AUDIT_STATES, f"U{key}: unknown status")
        require("-" not in (task, acceptance, scope), f"U{key}: missing criteria or scope")
        if status == "DONE":
            require(evidence not in ("-", "—") and "does not sufficiently confirm" not in evidence,
                    f"U{key}: missing evidence")
        counts[status] += 1
        yield "U" + key, audit_edges(deps)
    totals = ", ".join(f"{counts[state]} {state}" for state in AUDIT_STATES)
    require(f"Task totals by recorded status — {totals}." in text, f"expected {totals}")
    require(sum(counts.values()) >= 147, "incomplete ADR plan")


def sections(name, text):
    ids = re.findall(r"^#{2,3} ([A-Z][A-Za-z0-9-]*\d[A-Za-z0-9-]*)\. ", text, re.M)
    if name == "plan-verification.md":
        header = "| Work | Required argument | Exit evidence and failure control |"
        for label, argument, control in rows(text, header, 3):
            key, _, title = label.partition(". ")
            require(title and argument != "-" and control != "-", f"{key}: incomplete verification argument")
            ids.append(key)
        require(ids == [f"V{i}" for i in range(1, 8)], "expected verification arguments V1–V7")
    if name == "plan-threads.md":
        ids = [key for key in ids if key != "T16"]  # container for T16a–c
    if name == "plan-libc.md":
        ids.extend(f"L{int(step):02}" for step in re.findall(r"^## (\d+)\. ", text, re.M))
    if name == "plan-bootstrap.md":
        ids.extend("B" + step for step in re.findall(r"^## ([015])\. ", text, re.M))
    return ids


def register(name, text, accepted):
    ids = []
    for key, state, deps, adrs, profile, yes, no, evidence, remaining in rows(text, HEADER, 9):
        require(state in STATES, f"{key}: unknown status {state}")
        require("-" not in (profile, yes, no), f"{key}: missing profile or control")
        for number in adrs.split(", "):
            require(number in accepted, f"{key}: missing or unaccepted ADR-{number}")
        if state in ("partial", "done"):
            require(evidence not in ("-", "—"), f"{key}: missing evidence")
        require((remaining == "-") == (state == "done"), f"{key}: check remaining work")
        ids.append(key)
        yield key, [] if deps == "-" else deps.split(", ")
    require(ids and Counter(ids) == Counter(sections(name, text)),
            f"{name}: sections and register disagree")


def graph(tasks):
    edges = {}
    for key, deps in tasks:
        require(key not in edges, f"duplicate task {key}")
        require(len(deps) == len(set(deps)), f"{key}: duplicate dependency")
        edges[key] = [dep.partition(":")[0] if dep in SLICES else dep for dep in deps]
    for key, deps in edges.items():
        missing = set(deps) - edges.keys()
        require(not missing, f"{key}: unknown prerequisites {sorted(missing)}")
    try:
        tuple(TopologicalSorter(edges).static_order())
    except CycleError as error:
        raise ValueError("dependency cycle " + " -> ".join(error.args[1])) from error
    return edges


def check(root):
    index = (root / "PLAN.md").read_text(encoding="utf-8")
    require(re.search(r"^#### .* LL-020 — ", index, re.M), "missing LL-020 decision gate")
    tasks = [("LL-020", [])]
    accepted = {p.name[:3] for p in (root / "draft/adr").glob("[0-9][0-9][0-9]-*.md")
                if re.search(r"^- \*\*Status:?\*\* (?:— )?Accepted\b",
                             p.read_text(encoding="utf-8").split("\n## ", 1)[0], re.M)}
    plans = sorted(root.glob("plan-*.md"))
    catalog = index.split("### Implementation plans\n", 1)[-1].split("\n## ", 1)[0]
    require(plans and {p.name for p in plans} == set(re.findall(r"\]\((plan-[\w-]+\.md)\)", catalog)),
            "check implementation plan links in PLAN.md")
    for path in plans:
        text = path.read_text(encoding="utf-8")
        for link in re.findall(r"\]\(((?:draft/adr/|plan-)[^#)]+)", text):
            require((root / link).is_file(), f"{path.name}: missing {link}")
        if path.name == "plan-adr.md":
            require({"073", "074", "075", "079"} <= accepted, "check unified and migration ADR status")
            tasks.extend(audit(text))
        else:
            if path.name == "plan-verification.md":
                # V1–V7 are argument rows. Their standard register lives in the index.
                text += "\n" + catalog.partition("#### Verifier soundness register\n")[2]
            tasks.extend(register(path.name, text, accepted))
    return graph(tasks)


if __name__ == "__main__":
    try:
        edges = check(ROOT)
        print(f"Checked {len(edges) - 1} tasks and LL-020 across {len(list(ROOT.glob('plan-*.md')))} plans.")
    except (OSError, ValueError) as error:
        sys.exit(f"Plan consistency check failed: {error}")
