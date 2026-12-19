"""Check all public contract-only workspace gates and exhaust the pricing judge domain."""

from collections import Counter
from hashlib import sha256
from itertools import product
import json
import os
from pathlib import Path
import platform
import runpy
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
TASKS = ROOT / "agent-test-tasks"
ASSIGN = TASKS / "assignment.py"
PRICING = TASKS / "examples/projects/pricing.py"
MOCK_TEXT = b"Public harness fixture. This document makes no semantic claim.\n"


def invoke(task, action, path, succeeds=True):
    """Run the published command with no participant access to the evaluator."""
    process = subprocess.run([sys.executable, "-B", str(ASSIGN), task, action, str(path)],
                             capture_output=True, check=False, text=True, timeout=20)
    assert (process.returncode == 0) == succeeds, (task, action, process.stderr)
    if succeeds:
        return json.loads(process.stdout)
    assert process.returncode == 2 and "error:" in process.stderr, process.stderr
    return process.stderr.split("error:", 1)[1].strip()


def workspaces(root):
    """Exercise one positive and nine negative submissions across all role workspaces."""
    cases = ("accepted_shape", "missing", "wrong_role", "extra", "changed_brief",
             "symlink", "hardlink", "invalid_utf8", "whitespace", "nul")
    result = {}
    for task in (f"T{index}" for index in range(56, 70)):
        observations = {}
        for name in cases:
            workspace = root / f"{task}-{name}"
            receipt = invoke(task, "--prepare", workspace)
            output = receipt["output"]
            answer = workspace / output
            brief = (workspace / "brief.md").read_text()
            assert ("### Supplied contract" in brief) == (output == "audit.md")
            assert "secret.md" not in brief and "Independent check." not in brief
            if name == "wrong_role":
                (workspace / ("audit.md" if output == "contract.md" else "contract.md")).write_bytes(MOCK_TEXT)
            elif name in {"symlink", "hardlink"}:
                other = root / f"{task}-{name}.txt"
                other.write_bytes(MOCK_TEXT)
                if name == "symlink":
                    answer.symlink_to(other)
                else:
                    os.link(other, answer)
            elif name != "missing":
                answer.write_bytes({"invalid_utf8": b"\xff", "whitespace": b" \n", "nul": b"bad\0"}.get(name, MOCK_TEXT))
            if name == "extra":
                (workspace / "extra.md").write_bytes(MOCK_TEXT)
            if name == "changed_brief":
                path = workspace / "brief.md"
                path.chmod(0o644)
                path.write_bytes(path.read_bytes() + b"\n")
            actual = invoke(task, "--check", workspace, succeeds=name == "accepted_shape")
            if name == "accepted_shape":
                assert actual.pop("candidate_sha256") != receipt["baseline_sha256"]
                assert actual == receipt
                observations[name] = {"baseline_sha256": receipt["baseline_sha256"], "output": output}
            else:
                observations[name] = actual
        result[task] = observations
    return result


def allowed_rebate(gross, member):
    """Interpret requirements as a choice among independently computed eligible offers."""
    eligible = [("None", 0)]
    if gross >= 1000:
        eligible.append(("Store", 100))
    if member and gross >= 12:
        eligible.append(("Member", min(gross // 12, 250)))
    maximum = max(amount for _, amount in eligible)
    return {(amount, label) for label, amount in eligible if amount == maximum}


def supplied_contract(gross, member):
    """Implement the separate cap and threshold notation from the supplied T57 clauses."""
    store = 0 if gross <= 999 else 100
    member_offer = min(gross, 3000) // 12 if member else 0
    discount = max(store, member_offer)
    if discount == 0:
        return {(0, "None")}
    return {(discount, label) for label, offer in (("Store", store), ("Member", member_offer)) if discount == offer}


def early_cap_mutant(gross, member):
    """Reproduce the public T04 shape of a helper-only cap error."""
    store = 100 if gross >= 1000 else 0
    discount = 0 if not member else 250 if gross >= 2999 else gross // 12
    if store == discount == 0:
        return 0, "None"
    return (discount, "Member") if discount > store else (store, "Store")


def judge_pricing():
    """Separate allowed outcomes, body conformance and observable quote reachability."""
    implementation = runpy.run_path(str(PRICING))
    gross_in_quotes = {unit * count for unit, count in product(range(2001), range(1, 21))}
    counts = Counter()
    examples = {}
    for gross, member in product(range(40001), (False, True)):
        correct = allowed_rebate(gross, member)
        supplied = supplied_contract(gross, member)
        actual = implementation["rebate"](gross, member)
        mutated = early_cap_mutant(gross, member)
        assert actual in correct and supplied == correct, (gross, member, actual, correct, supplied)
        counts["helper_inputs"] += 1
        counts["equivalent_helper_contract"] += 1
        if gross not in gross_in_quotes:
            counts["improper_domain_exclusions"] += 1
            examples.setdefault("missing_helper_domain", {"gross": gross, "member": member, "allowed": sorted(correct)})
        if len(correct) > 1:
            counts["tie_overrestriction_inputs"] += 1
            assert actual[1] == "Store" and (actual[0], "Member") in correct
            examples.setdefault("tie_overrestriction", {"gross": gross, "member": member, "allowed": sorted(correct),
                                                       "frozen_body": actual})
        if actual[0] > 0 and len(correct) == 1:
            other = "Store" if actual[1] == "Member" else "Member"
            wrong = (actual[0], other)
            assert wrong not in correct
            counts["losing_label_inputs"] += 1
            examples.setdefault("losing_label", {"gross": gross, "member": member, "wrong": wrong, "allowed": sorted(correct)})
        if mutated not in correct:
            counts["helper_mutation_refutations"] += 1
            assert gross not in gross_in_quotes, (gross, member)
            examples.setdefault("early_cap", {"gross": gross, "member": member, "mutant": mutated, "allowed": sorted(correct)})
    for unit, count, member in product(range(2001), range(1, 21), (False, True)):
        gross = unit * count
        allowed = {(gross - amount, label) for amount, label in allowed_rebate(gross, member)}
        actual = implementation["quote"](unit, count, member)
        discount, label = early_cap_mutant(gross, member)
        assert actual in allowed and (gross - discount, label) in allowed, (unit, count, member, actual, allowed)
        counts["quote_inputs"] += 1
    return {"counts": counts, "witnesses": examples}


def main():
    """Keep file-gate counts and independent policy verdicts in separate ledgers."""
    with TemporaryDirectory(prefix="llmlang-contract-preflight-") as scratch:
        workspace_results = workspaces(Path(scratch))
    tests = subprocess.run([sys.executable, "-B", "-m", "unittest", "agent-test-tasks/test_frozen_projects.py"],
                           capture_output=True, check=True, text=True, timeout=90)
    test_count = next(line.split()[1] for line in tests.stderr.splitlines() if line.startswith("Ran "))
    paths = (Path(__file__), ASSIGN, PRICING, TASKS / "test_frozen_projects.py",
             *sorted((TASKS / "examples/projects").glob("*.*")))
    print(json.dumps({"python": platform.python_version(), "frozen_project_test_count": int(test_count),
                      "workspace_gates": workspace_results, "pricing": judge_pricing(),
                      "sources": {str(path.relative_to(ROOT)): sha256(path.read_bytes()).hexdigest() for path in paths}},
                     indent=2))


if __name__ == "__main__":
    main()
