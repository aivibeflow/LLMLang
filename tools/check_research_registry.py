"""Validate the live plan and research registry, and render the linked report index."""

from __future__ import annotations

import argparse
import json
from collections import Counter
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
REGISTRY = "research/research-management/registry"
START = "<!-- BEGIN STUDY REPORTS -->"
END = "<!-- END STUDY REPORTS -->"
ID = r"[a-z0-9]+(?:-[a-z0-9]+)*"
STUDY = re.compile(r"\[Study `(" + ID + r")`\]\(([^)]+)\)")
CHECKBOX = re.compile(r"^([ \t]*)(?:[-+*]|\d+[.)])[ \t]+\[([ xX\t])\](?:[ \t]+(.*)|$)")
DECLARATION = re.compile(
    r"^(?:[-+*] )?(?:\*\*)?((?:registry |parent )?stud(?:y(?: id)?|ies)|"
    r"(?:registry )?criteri(?:on|a)|registry(?: anchor)?)(?::?\*\*:?|:|(?= `))\s*(.*)$", re.I)
QUALIFIED = re.compile(rf"(?<![\w/-])({ID})/({ID}(?:[/,]{ID})*)(?![\w/-])")
ARCHIVE = ("https://github.com/aivibeflow/LLMLang/blob/"
           "138ba12f754967c9fbc6c0adbf29fc8d591836a3/draft/llmlang_mvp/RELEASE.md")


def require(condition, message):
    """Surface a failed invariant even under optimized Python."""
    if not condition:
        raise ValueError(message)


def unique_fields(pairs):
    """Reject repeated JSON keys before a parser can silently overwrite evidence."""
    fields = {}
    for key, value in pairs:
        require(key not in fields, f"duplicate JSON key {key!r}")
        fields[key] = value
    return fields


def prose(value):
    """Require a concrete, single-line statement suitable for the Markdown index."""
    return (isinstance(value, str) and len(value.strip()) >= 12
            and len(value.splitlines()) == 1 and value.strip() == value
            and not re.match(r"^(TODO|TBD|FIXME|placeholder)\b", value, re.I))


def checklist(plan):
    """Associate each checkbox with its single stable record, including nested lists."""
    result = {}
    lines = plan.splitlines()
    for index, line in enumerate(lines):
        match = CHECKBOX.match(line)
        if not match:
            continue
        body = [match[3] or ""]
        continuation = match[1].expandtabs(4) + "  "
        for following in lines[index + 1:]:
            if not following.expandtabs(4).startswith(continuation) or CHECKBOX.match(following):
                break
            body.append(following.strip())
        text = " ".join(body).strip()
        refs = list(STUDY.finditer(text))
        require(len(refs) == 1 and refs[0].end() == len(text),
                f"PLAN.md:{index + 1}: expected one study link at the end of the item")
        key, path = refs[0].groups()
        require(key not in result, f"PLAN.md:{index + 1}: duplicate study {key}")
        result[key] = (path, match[2].lower() == "x", text)
    require(result and len(STUDY.findall(plan)) == len(result), "missing checklist or orphan study link")
    return result


def is_report(path):
    """Recognize research reports independently of their RT label or folder depth."""
    if (not path.startswith("research/") or not path.endswith(".md")
            or path.startswith(("research/templates/", "research/references/", REGISTRY + "/"))):
        return False
    file = Path(path)
    if file.name == "README.md":
        # Three historical corpus reports already use this filename.
        return path in {
            "research/formal-verification/CONTRACT-FORMALIZATION-CORPUS/README.md",
            "research/formal-verification/PROOF-OBLIGATION-BENCHMARK/README.md",
            "research/formal-verification/PROOF-OBLIGATION-BENCHMARK/POB-028-MANAGED-FRAME/README.md",
        }
    if re.fullmatch(r"(?!RT-).+-\d{2}", file.parent.name):
        # Exempt inputs and protocols, never all documents in an experiment.
        if file.name in {"input.md", "scope.md", "protocol.md"} or file.name.endswith("-protocol.md"):
            return False
        if file.parent.name == "UNISON-IDENTITY-01" and file.name in {"identity.md", "symmetric.md"}:
            return False
    return True


def report_title(root, target, archived):
    """Check a first-party report or an immutable link to the archived CLI release."""
    require(isinstance(target, str), "report path must be a string")
    if archived and target == ARCHIVE:
        return "Archived scalar MVP release"
    path = root / target
    require(is_report(target)
            and ".." not in Path(target).parts and path.as_posix() == f"{root.as_posix()}/{target}"
            and not re.search(r"[\s()#\\]", target)
            and path.resolve().is_relative_to((root / "research").resolve())
            and path.is_file() and not path.is_symlink(), f"invalid or missing report {target}")
    text = path.read_text(encoding="utf-8")
    title = re.search(r"^# (.+)$", text, re.M)
    require(title and len(text.strip()) > len(title[0]), f"empty or untitled report {target}")
    return title[1].replace("[", "").replace("]", "").strip()


def declared_evidence(text):
    """Read explicit study and criterion fields, leaving narrative citations alone."""
    study = None
    for line in text.splitlines():
        if line.startswith(("## ", "```", "~~~")):
            break
        field = DECLARATION.match(line.strip())
        if not field:
            continue
        label, value = field[1].lower(), field[2].split("**", 1)[0]
        value = re.sub(r"\[([^]]+)\]\([^)]+\)", r"\1", value)
        value = value.replace("`", "").replace("\\", "").lstrip("— ")
        # Reports can declare multiple owners or multiple tests (study/c2/c3).
        pairs = QUALIFIED.findall(value)
        for study, tests in pairs:
            for cid in re.split(r"[/,]", tests):
                yield study, cid
        if len(pairs) > 1:
            continue
        if not pairs:
            # Older "Study ID" fields can identify local experiments, including RT numbers.
            if label in {"study id", "study"} and (value[:1].isupper() or re.match(r"rt-\d+-", value)):
                continue
            if "criteri" in label:
                if study:
                    yield study, re.split(r"[\s,.]", value)[0]
            else:
                study = re.split(r"[\s,.]", value)[0]
                yield study, None
        if study:
            named = re.search(rf"\bcriterion\s+({ID})\b", value, re.I)
            if named:
                yield study, named[1]
            for cid in re.findall(r"(?<![\w-])c\d+(?![\w-])", value):
                yield study, cid


def check_declarations(root, records, titles):
    """Match declared ownership against the complete index, including shared reports."""
    evidence = {(key, c["id"], entry["reports"][ref]) for key, entry in records.items()
                for c in entry["criteria"] for ref in c["evidence"]}
    for target in titles:
        if target == ARCHIVE:
            continue
        text = (root / target).read_text(encoding="utf-8")
        for key, cid in declared_evidence(text):
            require(key in records and target in records[key]["reports"].values(),
                    f"{target}: declared study {key!r} does not list this report")
            if cid is not None:
                require((key, cid, target) in evidence,
                        f"{target}: declared criterion {key}/{cid} does not cite this report")


def validate_entry(entry, archived, root, titles):
    """Validate one study and derive its state from independently tracked criteria."""
    key = entry["id"]
    require(set(entry) == {"id", "goal", "status", "reports", "criteria"}, f"{key}: unexpected fields")
    require(prose(entry["goal"]), f"{key}: missing goal")
    reports = entry["reports"]
    require(isinstance(reports, dict), f"{key}: reports must map IDs to paths")
    for ref, path in reports.items():
        require(re.fullmatch(ID, ref), f"{key}: invalid report ID {ref}")
        if path not in titles:
            titles[path] = report_title(root, path, archived)
        elif not archived:
            require(path.startswith("research/"), f"{key}: use a local report")
    require(len(set(reports.values())) == len(reports), f"{key}: duplicate report")
    criteria = entry["criteria"]
    require(isinstance(criteria, list) and criteria, f"{key}: missing completion criteria")
    ids, tests = set(), set()
    pending = 0
    for item in criteria:
        require(set(item) == {"id", "test", "status", "evidence"}, f"{key}: invalid criterion fields")
        cid, test, state, evidence = (item[k] for k in ("id", "test", "status", "evidence"))
        where = f"{key}/{cid}"
        require(re.fullmatch(ID, cid) and cid not in ids, f"{where}: bad or duplicate criterion ID")
        require(prose(test) and test not in tests, f"{where}: missing or repeated test")
        ids.add(cid)
        tests.add(test)
        require(state in ("met", "open"), f"{where}: invalid criterion status")
        require(isinstance(evidence, list) and len(set(evidence)) == len(evidence)
                and set(evidence) <= reports.keys(), f"{where}: invalid evidence references")
        require(state != "met" or evidence, f"{where}: completed test needs evidence")
        pending += state == "open"
    expected = "completed" if not pending else ("partial" if reports else "open")
    require(entry["status"] == expected, f"{key}: criteria require status {expected}")


def load_registry(root):
    """Check the one-to-one correspondence of plan IDs, files and verdicts."""
    plan = checklist((root / "PLAN.md").read_text(encoding="utf-8"))
    records, titles = {}, {}
    for file in sorted((root / REGISTRY).glob("*.json")):
        data = json.loads(file.read_text(encoding="utf-8"), object_pairs_hook=unique_fields)
        require(set(data) == {"version", "studies"} and type(data["version"]) is int and data["version"] == 1
                and isinstance(data["studies"], list) and data["studies"], f"{file}: invalid registry")
        for entry in data["studies"]:
            key = entry["id"]
            require(key in plan, f"{key}: missing PLAN.md study")
            require(key not in records, f"{key}: duplicate study ID")
            source, checked, text = plan[key]
            require(source == file.relative_to(root).as_posix(), f"{key}: incorrect registry link")
            validate_entry(entry, file.stem == "archived-mvp", root, titles)
            require(checked == (entry["status"] == "completed"), f"{key}: checkbox and status disagree")
            linked = {path for path in re.findall(r"\]\((?:\./)?(research/[^#)]+\.md)(?:#[^)]*)?\)", text)
                      if is_report(path)}
            missing = linked - set(entry["reports"].values())
            require(not missing, f"{key}: unregistered plan reports {sorted(missing)}")
            records[key] = entry
    require(records.keys() == plan.keys(), f"missing studies {sorted(plan.keys() - records.keys())}")
    check_declarations(root, records, titles)
    return records, titles


def git(root, *args):
    """Read a comparison tree without checking it out or altering an agent workspace."""
    return subprocess.check_output(["git", *args], cwd=root, text=True)


def compare_base(root, base, records, titles):
    """Catch simultaneous loss of plan and registry rows, and unassigned new reports."""
    require(re.fullmatch("[0-9a-f]{40}", base), "expected a full base commit ID")
    files = git(root, "ls-tree", "-r", "--name-only", base, REGISTRY).splitlines()
    for file in files:
        if not file.endswith(".json"):
            continue
        for old in json.loads(git(root, "show", f"{base}:{file}"))["studies"]:
            key = old["id"]
            require(key in records, f"{key}: lost study from base")
            current = records[key]
            before = {c["id"] for c in old["criteria"]}
            after = {c["id"] for c in current["criteria"]}
            require(before <= after, f"{key}: lost criteria {sorted(before - after)}")
    added = git(root, "diff", "-z", "--no-renames", "--name-only", "--diff-filter=A",
                base, "--", "research").split("\0")
    for path in added:
        if is_report(path):
            require(path in titles, f"{path}: new report has no study")


def render(records, titles):
    """Build a deterministic navigation list from study evidence, including partial work."""
    out = [START, "## Study reports by ID", "",
           "The [registry guide](research/research-management/registry/README.md) explains the criteria and states. "
           "A study can have reports while required work remains open.", ""]
    for key, record in records.items():
        if not record["reports"]:
            continue
        out.append(f"- **{key}** ({record['status']}) — {record['goal']}")
        for target in record["reports"].values():
            out.append(f"  - [{titles[target]}]({target})")
    return "\n".join([*out, "", END])


def check(root, base=None, write=False):
    """Check coverage and update only the generated section on explicit request."""
    records, titles = load_registry(root)
    if base:
        compare_base(root, base, records, titles)
    index = (root / "research/README.md").read_text(encoding="utf-8")
    require("](../RESEARCH.md#study-reports-by-id)" in index, "missing research index link")
    register = root / "RESEARCH.md"
    text = register.read_text(encoding="utf-8")
    require(text.count(START) == text.count(END) == 1 and text.index(START) < text.index(END),
            "missing or duplicate RESEARCH.md section markers")
    result = text[:text.index(START)] + render(records, titles) + text[text.index(END) + len(END):]
    if write and result != text:
        register.write_text(result, encoding="utf-8")
    elif result != text:
        raise ValueError("stale RESEARCH.md: run python3 tools/check_research_registry.py --write-index")
    counts = Counter(r["status"] for r in records.values())
    print(f"{len(records)} studies, {sum(len(r['criteria']) for r in records.values())} criteria, "
          f"{len(titles)} report targets, {dict(counts)}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base", help="full commit SHA for retained IDs and added report checks")
    parser.add_argument("--write-index", action="store_true", help="refresh study links in RESEARCH.md")
    args = parser.parse_args()
    try:
        check(ROOT, args.base, args.write_index)
    except (ValueError, OSError, TypeError, KeyError, subprocess.CalledProcessError) as exc:
        sys.exit(f"Research registry: {exc}")
