"""Frozen scope and independent author/audit scoring. All verdicts are synthetic."""
from pathlib import Path
import json
import re
import runpy
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
ASSIGN = runpy.run_path(str(HERE / "assignment.py"))
TRACE = runpy.run_path(str(HERE / "trace.py"))
workspace = ASSIGN["workspace"]


def trial(task, receipt):
    events = [json.loads(line) for line in
              (HERE / "examples/synthetic.jsonl").read_text(encoding="utf-8").splitlines()]
    events[0]["task_id"] = task
    events[0]["manifest"]["sha256"]["baseline"] = receipt["baseline_sha256"]
    events[-1]["candidate_sha256"] = receipt["candidate_sha256"]
    run = TRACE["validate"](events)
    ids = re.findall(r"^- ([PLR]\d+)\. ", ASSIGN["brief"](task), re.M)
    row = {**receipt, "run_id": run["run_id"], "report_sha256": run["report_sha256"],
           "protected_sha256": receipt["baseline_sha256"], "body": "correct",
           "rules": dict.fromkeys(ids, "aligned" if receipt["output"] == "contract.md" else "clear"),
           "controls": {"control": "pass"}}
    return run, row


def score(run, row):
    summary, = TRACE["summarize"]([run], contract_only={run["run_id"]: row})
    return summary["contract_only"]


class ContractOnlyTests(unittest.TestCase):
    def setUp(self):
        work = tempfile.TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = Path(work.name)

    def prepare(self, task):
        directory = self.root / task
        initial = workspace(task, directory, prepare=True)
        output = directory / initial["output"]
        output.write_text("Synthetic answer for scope testing.", encoding="utf-8")
        saved = workspace(task, directory, prepare=False)
        self.assertEqual(saved["baseline_sha256"], initial["baseline_sha256"])
        self.assertNotEqual(saved["candidate_sha256"], saved["baseline_sha256"])
        return trial(task, saved)

    def test_isolated_roles_with_identical_rules_and_source(self):
        for number in range(56, 70, 2):
            paired = []
            for n in (number, number + 1):
                task = f"T{n}"
                with self.subTest(task=task):
                    run, row = self.prepare(task)
                    result = score(run, row)
                    audit = n % 2 == 1
                    self.assertEqual(result["role"], "audit" if audit else "author")
                    folder = self.root / task
                    text = (folder / "brief.md").read_text(encoding="utf-8")
                    self.assertEqual("### Supplied contract" in text, audit)
                    self.assertNotIn("contract.md" if audit else "audit.md", text)
                    source = folder / ASSIGN["project"](task)[0]
                    code = source.read_text(encoding="utf-8")
                    self.assertIn(code, ASSIGN["brief"](task))
                    rules = text.split("## Inputs and inherited rules")[1]
                    paired.append((code, re.split("### Supplied contract|## Assignment", rules)[0].strip()))
            self.assertEqual(*paired)

    def test_scope_and_integrity(self):
        task = "T64"
        self.prepare(task)
        root = self.root / task
        check = lambda: workspace(task, root, prepare=False)
        with self.assertRaises(FileExistsError):
            workspace(task, root, prepare=True)
        with self.assertRaises(ValueError):
            workspace("T55", self.root / "other", prepare=True)
        for extra in ("audit.md", "patch.diff", "test.py"):
            (root / extra).touch()
            with self.assertRaises(ValueError):
                check()
            (root / extra).unlink()
        answer = root / "contract.md"
        answer.unlink()
        with self.assertRaises(ValueError):
            check()
        answer.symlink_to(root / "brief.md")
        with self.assertRaises(ValueError):
            check()
        answer.unlink()
        for content in (b"", b"  ", b"a\0b", b"\xff"):
            answer.write_bytes(content)
            with self.assertRaises(ValueError):
                check()
        answer.write_text("Example", encoding="utf-8")
        for name in ("commit.py", "brief.md"):
            path = root / name
            old = path.read_bytes()
            path.chmod(0o644)
            path.write_bytes(old + b"\n")
            with self.assertRaisesRegex(ValueError, "changed"):
                check()
            path.write_bytes(old)

    def test_author_cannot_omit_a_requirement_or_edit_the_body(self):
        run, row = self.prepare("T58")
        with self.assertRaisesRegex(ValueError, "contract-only"):
            list(TRACE["summarize"]([run]))
        for field in ("report_sha256", "candidate_sha256", "baseline_sha256", "protected_sha256"):
            with self.subTest(field=field), self.assertRaises(ValueError):
                score(run, {**row, field: "0" * 64})
        for field, value in (("output", "audit.md"), ("body", "incorrect"),
                             ("rules", {"L1": "aligned"}), ("controls", {})):
            with self.subTest(field=field), self.assertRaises(ValueError):
                score(run, {**row, field: value})
        row["rules"]["L5"] = "absent"
        with self.assertRaisesRegex(ValueError, "obligations"):
            score(run, row)
        run["status"], run["checks"]["obligations"] = "rejected", "fail"
        self.assertEqual(score(run, row)["requirement_alignment"], 4 / 5)

    def test_audit_and_unfinished_trials(self):
        run, row = self.prepare("T61")
        row["rules"] = {"R1": "clear", "R2": "hit", "R3": "false_alarm",
                        "R4.effect": "miss", "R4.frame": "unknown_defect"}
        with self.assertRaises(ValueError):
            score(run, row)
        run["status"], run["checks"]["obligations"] = "rejected", "fail"
        result = score(run, row)
        self.assertEqual(result["precision"], 1 / 2)
        self.assertEqual(result["recall"], 1 / 3)
        self.assertEqual(result["false_alarm_rate"], 1 / 2)
        run["status"], run["checks"]["obligations"] = "timeout", "unknown"
        with self.assertRaises(ValueError):
            score(run, row)
        row.update(controls={}, rules={}, body="unknown")
        self.assertIsNone(score(run, row)["recall"])

    def test_independent_assessment_file(self):
        run, row = self.prepare("T57")
        path = self.root / "judgment.json"
        path.write_text(json.dumps([row]), encoding="utf-8")
        loaded = TRACE["read_assessments"](path, contract_only=True)
        result = score(run, loaded[run["run_id"]])
        self.assertIsNone(result["precision"])
        self.assertEqual(result["false_alarm_rate"], 0)
