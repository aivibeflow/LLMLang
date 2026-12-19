"""Reconcile all public LLMLang assignment rows with exact development evidence."""

import argparse
from collections import Counter
from functools import cache
from hashlib import sha256
import json
from pathlib import Path
import platform
import posixpath
import re
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
RT = "research/language-design/RT-01/"
PIN = "ee936ebcaadc0e4cdb568e651bfc8b4a5eac1dd5"
KEY = "agent-test-tasks/secret.md"
TASKS = tuple(f"T{number:02}" for number in range(1, 70))
PRIMARY = {33: "NATIVE-TRANSITIONS", 41: "CHECKED-ARRAY-SUM", 42: "OPERATIONAL-COPY",
           43: "UNSIGNED-SEARCH", 44: "UNSIGNED-SORT", 50: "LINKED-COPY", 51: "JOINT-LEDGER"}



def git(*arguments):
    """Read Git objects from the repository containing this checker."""
    return subprocess.check_output(["git", *arguments], cwd=ROOT)


@cache
def raw(path, pin=PIN):
    """Fetch the exact pinned bytes of one input."""
    return git("show", f"{pin}:{path}")


def identity(path):
    """Bind the report, receipt or task input to its SHA-256."""
    return sha256(raw(path)).hexdigest()


def organizer_rows(pin=PIN):
    """Verify a complete ordered public case grid and retain each line identity."""
    result = {task: {} for task in TASKS}
    for row in raw(KEY, pin).splitlines():
        match = re.match(rb"^\| (T\d\d)\.(\d\d) \| ", row)
        if match:
            task, case = (value.decode() for value in match.groups())
            assert case not in result[task]
            result[task][case] = sha256(row).hexdigest()
    assert all(list(cases) == [f"{index:02}" for index in range(1, 11)] for cases in result.values())
    return result


def report_paths():
    """Select one primary public report per assignment, preserving deliberate sharing."""
    reports = {task: RT + "RT-01-PRICING-PILOT-PREFLIGHT.md" for task in TASKS[:3]}
    reports["T04"] = RT + "RT-01-T04-NATIVE-QUALIFICATION.md"
    reports.update({task: RT + "RT-01-T05-T06-PROVIDER-REPLAY.md" for task in TASKS[4:6]})
    tree = git("ls-tree", "-r", "--name-only", PIN, RT).decode().splitlines()
    for number in range(7, 56):
        task = f"T{number:02}"
        head = f"{RT}RT-01-{task}-"
        if number in PRIMARY:
            report = f"{head}{PRIMARY[number]}.md"
        else:
            report, = (path for path in tree if path.startswith(head) and path.endswith(".md"))
        reports[task] = report
    reports.update({task: RT + "RT-01-CONTRACT-ONLY-PUBLIC-ORACLES.md" for task in TASKS[55:]})
    assert reports.keys() == set(TASKS)
    return reports


def report_receipts(report):
    """Resolve each named evidence JSON from the exact report."""
    links = re.findall(r"\]\(([^()]+evidence\.json)\)", raw(report).decode())
    assert links
    return {path: identity(path) for path in sorted({posixpath.normpath(posixpath.join(RT, link)) for link in links})}


def direct_controls(task, rows):
    """Verify that dedicated replay receipts pin the same ten public key rows."""
    directory = f"{RT}{task}-ORGANIZER-CONTROLS-01/"
    receipt_path = directory + "evidence.json"
    receipt = json.loads(raw(receipt_path))
    named = receipt.get("public_key_rows_sha256", receipt.get("key_row_sha256"))
    assert named == {f"{task}.{case}": digest for case, digest in rows.items()}
    if "builds" in receipt:
        assert set(receipt["builds"]) == {"O0", "O3"}
        assert receipt["builds"]["O0"] == receipt["builds"]["O3"]
        outcomes = receipt["builds"]["O0"]
    else:
        outcomes = receipt["controls"]
    assert outcomes.keys() == named.keys()
    return {"path": receipt_path, "sha256": identity(receipt_path), "public_rows_with_outcomes": len(outcomes)}


def control_checkpoint(pin):
    """Bind all public T41–T55 case replays without rewriting the historical roster."""
    resolved = git("rev-parse", "--verify", f"{pin}^{{commit}}").decode().strip()
    rows = organizer_rows(resolved)
    assert rows == organizer_rows()
    result = {}
    for task in TASKS[40:55]:
        report = f"{RT}RT-01-{task}-ORGANIZER-CONTROLS.md"
        path = f"{RT}{task}-ORGANIZER-CONTROLS-01/evidence.json"
        receipt = json.loads(raw(path, resolved))
        expected = {f"{task}.{case}": value for case, value in rows[task].items()}
        report_raw = raw(report, resolved)
        assert f"]({task}-ORGANIZER-CONTROLS-01/evidence.json)".encode() in report_raw
        if "builds" in receipt:
            assert set(receipt["builds"]) == {"O0", "O3"}
            assert receipt["builds"]["O0"] == receipt["builds"]["O3"]
            cases = receipt["builds"]["O0"]
        else:
            section, = [name for name in ("controls", "observations", "cases") if name in receipt]
            cases = receipt[section]
        if task == "T49":
            keys = {name: case["public_key_sha256"] for name, case in cases.items()}
        else:
            section, = [name for name in ("public_key_rows_sha256", "key_row_sha256", "public_rows_sha256")
                        if name in receipt]
            keys = receipt[section]
        assert cases.keys() == keys.keys() and keys == expected
        result[task] = {"report": report, "report_sha256": sha256(report_raw).hexdigest(),
                        "receipt": path, "receipt_sha256": sha256(raw(path, resolved)).hexdigest(),
                        "public_rows": keys}
    checks = sum(len(row["public_rows"]) for row in result.values())
    assert len(result) == 15 and checks == 150
    return {"pin": resolved, "source_roster_pin": PIN, "public_key_sha256": sha256(raw(KEY, resolved)).hexdigest(),
            "distinct_dedicated_replays": len(result), "public_rows_with_direct_receipts": checks, "assignments": result}


def main():
    """Bind every public task, packet, primary source and separately replayed control."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--control-checkpoint", metavar="REVISION")
    args = parser.parse_args()
    if args.control_checkpoint:
        print(json.dumps(control_checkpoint(args.control_checkpoint), sort_keys=True, indent=2))
        return
    preflight = RT + "PUBLIC-ASSIGNMENT-PREFLIGHT-01/evidence.json"
    preflight_data = json.loads(raw(preflight))
    prior = preflight_data["records"]
    assert tuple(prior) == TASKS
    reports = report_paths()
    rows = organizer_rows()
    oracles = json.loads(raw(RT + "CONTRACT-ONLY-PUBLIC-ORACLES-01/evidence.json"))["cohorts"]
    roster, paired = {}, Counter()
    for task in TASKS:
        item, report = prior[task], reports[task]
        brief = item["source"]
        assert identity(brief) == item["source_sha256"], task
        record = {"brief": brief, "brief_sha256": identity(brief), "public_key_rows": rows[task],
                  "public_packets": len(item["rendered_releases"]), "report": report,
                  "report_sha256": identity(report), "receipts": report_receipts(report)}
        if task in {"T41", "T42", "T43", "T44"}:
            record["direct_key_replay"] = direct_controls(task, rows[task])
        if task in TASKS[55:]:
            starter, = item["starting_files"]
            cohort = Path(starter).stem
            assert cohort in oracles
            starter_path = posixpath.normpath(posixpath.join(posixpath.dirname(brief), starter))
            roles = preflight_data["frozen_role_projects"][Path(starter).name]
            assert {role["role"] for role in roles} == {"author", "auditor"}
            assert all(identity(starter_path) == role["project_sha256"] for role in roles)
            record["frozen_starter"] = starter_path
            record["frozen_starter_sha256"] = identity(starter_path)
            record["public_oracle_cohort"] = cohort
            paired[cohort] += 1
        roster[task] = record
    assert (len(roster), sum(row["public_packets"] for row in roster.values())) == (69, 73)
    assert set(paired) == oracles.keys() and set(paired.values()) == {2}
    print(json.dumps({
        "pin": PIN, "python": platform.python_version(), "preflight_sha256": identity(preflight),
        "organizer_key_sha256": identity(KEY), "assignments": roster, "public_key_rows": sum(map(len, rows.values())),
        "distinct_primary_reports": len(set(reports.values())),
        "distinct_linked_receipts": len(set().union(*(row["receipts"] for row in roster.values()))),
        "paired_oracle_tasks": sum(paired.values()),
        "key_rows_replayed_by_dedicated_studies": sum(row.get("direct_key_replay", {}).get("public_rows_with_outcomes", 0)
                                                     for row in roster.values()),
    }, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
