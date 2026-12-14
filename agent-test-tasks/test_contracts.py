"""Contract study checks on the public task files and synthetic assessments."""
import json
import re
import runpy
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
EXAMPLES = HERE / "examples"
API = runpy.run_path(str(HERE / "trace.py"))


def assessment():
    rows = API["read_assessments"](EXAMPLES / "synthetic-assessments.json")
    return rows["synthetic-01"]


def trial():
    return API["read_run"](EXAMPLES / "synthetic.jsonl", 1)


def metrics(row, run=None):
    summary, = API["summarize"]([run or trial()], {row["run_id"]: row})
    return summary["contracts"]


class CatalogueTest(unittest.TestCase):
    def test_map_and_variant_coverage(self):
        names = {f"T{i:02}" for i in range(1, 70)}
        self.assertEqual(API["TASKS"], names | {"001"})
        catalogue = (EXAMPLES / "README.md").read_text(encoding="utf-8")
        cases = (HERE / "VARIANTS.md").read_text(encoding="utf-8")
        for text in (catalogue, cases):
            self.assertEqual(re.findall(r"^\| (T\d+) \|", text, re.M), sorted(names))
        files = sorted(EXAMPLES.glob("T[0-9]*.md"))
        self.assertEqual([p.name[:3] for p in files], sorted(names))
        for path in files:
            text = path.read_text(encoding="utf-8")
            task = path.name[:3]
            with self.subTest(task=task):
                self.assertTrue(text.startswith(f"# {task}. "))
                title = text.splitlines()[0].split(". ", 1)[1]
                self.assertIn(f"| {task} | [{title}]({path.name}) |", catalogue)
                for section in ("Starting point", "Additional minimum capability",
                                "Change", "Examples", "Contract obligations", "Independent check"):
                    self.assertEqual(text.count(f"**{section}.**"), 1, section)
                for link in re.findall(r"\]\(([^)#]+)", text):
                    if not link.startswith(("https://", "http://")):
                        self.assertTrue((path.parent / link).is_file(), link)

    def test_task_ids(self):
        event = json.loads((EXAMPLES / "synthetic.jsonl").read_text(encoding="utf-8").splitlines()[0])
        for task_id in API["TASKS"]:
            API["validate_start"]({**event, "task_id": task_id})
        for bad in ("T00", "T015", "T70", "t01", "30", "T1"):
            with self.subTest(task=bad), self.assertRaises(ValueError):
                API["validate_start"]({**event, "task_id": bad})


class AssessmentTest(unittest.TestCase):
    def test_optional_extension_and_synthetic_example(self):
        self.assertNotIn("contracts", next(API["summarize"]([trial()])))
        scores = metrics(assessment())
        for key in ("initial_defect_rate", "repair_success_rate", "detection_rate",
                    "mutation_score", "requirement_alignment"):
            self.assertEqual(scores[key], 1)
        self.assertEqual(scores["escape_rate"], 0)
        self.assertEqual(scores["repair_cost_usd_micros"], 300)
        self.assertEqual(scores["cost_per_fix_usd_micros"], 300)
        self.assertEqual(scores["regression_rate"], 0)

    def test_inconclusive_results_never_become_detections_or_escapes(self):
        row = assessment()
        row["defects"].update(b="escaped", c="unknown", d="unsupported", e="not_run")
        row["rules"].update(b="weak", c="both", d="unknown")
        row["mutants"].update(b="equivalent", c="unknown", d="invalid", e="survived")
        scores = metrics(row)
        self.assertEqual(scores["detection_rate"], 1 / 4)
        self.assertEqual(scores["escape_rate"], 1 / 4)
        self.assertEqual(scores["requirement_alignment"], 2 / 5)
        self.assertEqual(scores["mutation_score"], 2 / 4)

    def test_missing_and_empty_denominators(self):
        row = assessment()
        row.update(initial="missing", first_sha256=None, defects={}, rules={},
                   repairs={}, regression=None, mutants={}, candidate_sha256=None,
                   report_sha256=None)
        events = [json.loads(s) for s in (EXAMPLES / "synthetic.jsonl").read_text().splitlines()]
        end = events[-1]
        end.update(seq=1, status="unsupported", candidate_sha256=None, report_sha256=None,
                   checks=dict.fromkeys(end["checks"], "unknown"))
        run = API["validate"]([events[0], end])
        scores = metrics(row, run)
        self.assertEqual(scores["initial"], {"missing": 1})
        for value in (v for v in scores.values() if not isinstance(v, dict)):
            self.assertIsNone(value)

    def test_aggregate_repair_and_regression(self):
        a, b = trial(), trial()
        b.update(replicate=2, run_id="second", status="rejected", repair_costs=[None])
        first, second = assessment(), assessment()
        second.update(run_id="second", repairs={"max_quantity": "open"}, regression="yes")
        summary, = API["summarize"]([a, b], {a["run_id"]: first, b["run_id"]: second})
        scores = summary["contracts"]
        self.assertEqual(scores["repair_success_rate"], 0.5)
        self.assertEqual(scores["regression_rate"], 0.5)
        self.assertIsNone(scores["repair_cost_usd_micros"])

    def test_mismatched_evidence_and_outcomes(self):
        with self.assertRaisesRegex(ValueError, "roster"):
            list(API["summarize"]([trial()], {}))
        for patch in ({"report_sha256": "0"*64}, {"candidate_sha256": None},
                      {"first_sha256": None}, {"regression": "yes"}, {"initial": "clean"},
                      {"mutants": {"a": "ok"}}, {"defects": {"max_quantity": "unknown"}},
                      {"rules": {"bad label": "strong"}}, {"repairs": {"max_quantity": "open"}},
                      {"repairs": {}}, {"defects": {}}):
            with self.subTest(patch=patch), self.assertRaises(ValueError):
                metrics({**assessment(), **patch})

    def test_blind_assessment_has_no_repair_spending(self):
        row = {**assessment(), "repairs": {}, "regression": None}
        with self.assertRaisesRegex(ValueError, "fix phase"):
            metrics(row)
        blind = {**trial(), "repair_costs": []}
        scores = metrics(row, blind)
        self.assertIsNone(scores["repair_cost_usd_micros"])
        self.assertIsNone(scores["repair_success_rate"])
        self.assertIsNone(scores["regression_rate"])
        self.assertEqual(scores["detection_rate"], 1)

    def test_duplicate_assessments_and_keys(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "rows.json"
            for data in (json.dumps([assessment()] * 2), '[{"run_id":"a","run_id":"b"}]'):
                path.write_text(data, encoding="utf-8")
                with self.assertRaisesRegex(ValueError, "duplicate"):
                    API["read_assessments"](path)
