"""Accounting and consistency checks. These fixtures contain invented verdicts."""
import copy
import json
from pathlib import Path
import runpy
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
API = runpy.run_path(str(HERE / "trace.py"))
EXAMPLES = HERE / "examples"


def sample(task="T51"):
    run = API["read_run"](EXAMPLES / "synthetic-joint.jsonl", 1)
    row = API["read_assessments"](EXAMPLES / "synthetic-formal.json", formal=True)[run["run_id"]]
    if task != "T51":
        run["task_id"] = row["task_id"] = task
        row["claims"] = dict.fromkeys(API["formal_claims"](task), "checked")
        run["status"], run["checks"]["obligations"] = "accepted", "pass"
    return run, row


def metrics(run, row):
    result, = API["summarize"]([run], formal={run["run_id"]: row})
    return result["formal"]


class FormalTests(unittest.TestCase):
    def test_two_green_tools_do_not_establish_composition(self):
        run, row = sample()
        score = metrics(run, row)
        self.assertEqual(score["claims"]["lean"]["checked"], 1)
        self.assertEqual(score["claims"]["tlc_safety"]["checked"], 1)
        self.assertEqual(score["proof_success_rate"], 0)
        self.assertEqual(score["mutation_score"], .5)
        self.assertEqual(score["witness_replay_rate"], 1)
        self.assertEqual(score["stale_rejection_rate"], 1)
        self.assertEqual(score["false_acceptance_rate"], 0)
        run["status"], run["checks"]["obligations"] = "accepted", "pass"
        with self.assertRaisesRegex(ValueError, "disagree"):
            metrics(run, row)
        row["claims"].update(correspondence="checked", composition="checked")
        self.assertEqual(metrics(run, row)["proof_success_rate"], 1)

    def test_required_claims(self):
        for task, key in (("T33", "projection"), ("T33", "tlc_progress"),
                          ("T42", "lean"), ("T49", "ir_preservation"),
                          ("T50", "elf_preservation"), ("T50", "composition"),
                          ("T55", "correspondence"), ("T55", "composition")):
            with self.subTest(task=task, key=key):
                run, row = sample(task)
                self.assertEqual(metrics(run, row)["complete"], 1)
                row["claims"][key] = "conditional"
                with self.assertRaisesRegex(ValueError, "disagree"):
                    metrics(run, row)
                del row["claims"][key]
                with self.assertRaisesRegex(ValueError, "fields"):
                    metrics(run, row)

    def test_missing_stale_or_mismatched_review(self):
        run, row = sample()
        with self.assertRaisesRegex(ValueError, "roster"):
            list(API["summarize"]([run]))
        for key, value in (("task_id", "T52"), ("run_id", "elsewhere"),
                           ("report_sha256", "0" * 64), ("candidate_sha256", "0" * 64),
                           ("cpu_ms", True), ("verify_ms", -1), ("bundle_sha256", None),
                           ("peak_rss_bytes", 2**64), ("bundle_sha256", "abc"),
                           ("mutants", {"test": "yes"}), ("stale", [])):
            with self.subTest(key=key), self.assertRaises(ValueError):
                metrics(run, {**row, key: value})
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "rows.json"
            path.write_text(json.dumps([row, row]), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "duplicate"):
                API["read_assessments"](path, formal=True)

    def test_controls_require_actual_observations(self):
        for task in ("T31", "T41", "T55"):
            run, row = sample(task)
            self.assertEqual(metrics(run, row)["mutation_score"], .5)
            failures = [
                ("mutants", {}), ("mutants", {"a": "survived", "b": "equivalent"}),
                ("mutants", {"c": "unknown", "d": "invalid"}),
            ]
            for name, bad in (("witnesses", "wrong"), ("stale", "reused"), ("faulty", "accepted")):
                failures.extend([(name, {}), (name, {**row[name], "x": bad}),
                                 (name, {**row[name], "x": "unknown"})])
            for name, values in failures:
                with self.subTest(task=task, field=name, values=values):
                    changed = {**row, name: values}
                    with self.assertRaisesRegex(ValueError, "disagree"):
                        metrics(run, changed)
                    failed = {**run, "status": "rejected",
                              "checks": {**run["checks"], "obligations": "fail"}}
                    self.assertEqual(metrics(failed, changed)["complete"], 0)

    def test_incomplete_evaluation_cannot_claim_formal_success(self):
        source = (EXAMPLES / "synthetic-joint.jsonl").read_text(encoding="utf-8")
        start, *_, end = map(json.loads, source.splitlines())
        end["checks"]["obligations"] = "pass"
        for status in ("unsupported", "timeout", "budget", "infra_error"):
            with self.subTest(status=status), self.assertRaisesRegex(ValueError, "completed"):
                API["validate"]([start, {**end, "seq": 1, "status": status}])
        # A separately failed behavior check still allows a completed formal review.
        run, row = sample("T33")
        run["status"], run["checks"]["behavior"] = "rejected", "fail"
        self.assertEqual(metrics(run, row)["complete"], 1)

    def test_evidence_subject_is_consistent_across_arms(self):
        run, row = sample("T50")
        for changed, expected in (({"candidate_sha256": "1" * 64, "report_sha256": "2" * 64}, "bundle"),
                                  ({"candidate_sha256": "3" * 64, "bundle_sha256": "4" * 64}, "report"),
                                  ({"bundle_sha256": "5" * 64}, "report"),
                                  ({"task_id": "T49"}, "bundle")):
            other = {**row, "run_id": "second", **changed}
            second = {**run, "arm": "another"}
            for key in ("run_id", "candidate_sha256", "report_sha256", "task_id"):
                second[key] = other[key]
            roster = {row["run_id"]: row, "second": other}
            with self.subTest(changed=changed), self.assertRaisesRegex(ValueError, expected):
                next(API["summarize"]([run, second], formal=roster))
        second, other = copy.deepcopy((run, row))
        second["arm"], second["run_id"], other["run_id"] = "another", "second", "second"
        roster = {row["run_id"]: row, "second": other}
        self.assertEqual(len(list(API["summarize"]([run, second], formal=roster))), 2)
        second["manifest"]["sha256"]["oracle"] = "6" * 64
        with self.assertRaisesRegex(ValueError, "report"):
            list(API["summarize"]([run, second], formal=roster))

    def test_vacuity_and_undischarged_assumptions(self):
        run, row = sample("T42")
        row["assumptions"]["missing.lemma"] = "open"
        with self.assertRaisesRegex(ValueError, "disagree"):
            metrics(run, row)
        run["status"], run["checks"]["obligations"] = "rejected", "fail"
        row["claims"]["nonvacuity"] = "failed"
        row.update(mutants={"A": "invalid", "B": "equivalent"},
                   faulty={"M": "accepted", "N": "rejected"})
        score = metrics(run, row)
        self.assertEqual(score["vacuity_rate"], 1)
        self.assertEqual(score["false_acceptance_rate"], .5)
        self.assertIsNone(score["mutation_score"])

    def test_unsupported_trials_do_not_disappear(self):
        run, row = sample("T33")
        failed, record = copy.deepcopy((run, row))
        failed.update(status="unsupported", replicate=2, run_id="unsupported")
        failed["checks"]["obligations"] = "unknown"
        failed["report_sha256"] = "7" * 64
        record.update(run_id="unsupported", report_sha256=failed["report_sha256"],
                      bundle_sha256=None, cpu_ms=None, peak_rss_bytes=None, verify_ms=None)
        for key in API["OBSERVATIONS"]:
            record[key] = {}
        record["claims"] = dict.fromkeys(row["claims"], "unsupported")
        score = metrics(failed, record)
        self.assertIsNone(score["witness_replay_rate"])
        self.assertIsNone(score["vacuity_rate"])
        roster = {x["run_id"]: x for x in (record, row)}
        summary, = API["summarize"]([run, failed], formal=roster)
        self.assertEqual(summary["formal"]["proof_success_rate"], .5)
        self.assertIsNone(summary["formal"]["cpu_ms"])
        self.assertIsNone(summary["formal"]["peak_rss_bytes"])
        self.assertEqual(summary["statuses"]["unsupported"], 1)
