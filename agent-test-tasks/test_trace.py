"""Public trace schema and accounting regressions, using synthetic data only."""
import json
import runpy
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
API = runpy.run_path(str(HERE / "trace.py"))
validate = API["validate"]
summarize = API["summarize"]
EXAMPLE = HERE / "examples" / "synthetic.jsonl"


def example(replicate=1):
    rows = [json.loads(line) for line in EXAMPLE.read_text(encoding="utf-8").splitlines()]
    for row in rows:
        row["run_id"] = f"synthetic-{replicate:02}"
    rows[0]["replicate"] = replicate
    return rows


class TraceTest(unittest.TestCase):
    def test_synthetic_and_subsets(self):
        run = API["read_run"](EXAMPLE, 1)
        result, = summarize([run])
        self.assertEqual(result["tokens"], 330)
        self.assertEqual(result["iterations"], 2)
        self.assertEqual(result["tools"]["verify_workspace"], 2)
        self.assertEqual(result["diagnostics"], {"contract.precondition": 1})
        self.assertEqual(result["cost_per_accepted_usd_micros"], 700)

    def test_failures_cost_money_and_do_not_create_successes(self):
        failed = example(2)
        failed[0]["manifest"]["seed"] = 20
        failed[-1]["status"] = "rejected"
        failed[-1]["checks"]["behavior"] = "fail"
        result, = summarize([validate(failed)])
        self.assertEqual(result["accepted"], 0)
        self.assertEqual(result["total_cost_usd_micros"], 700)
        self.assertIsNone(result["cost_per_accepted_usd_micros"])
        result, = summarize([validate(example()), validate(failed)])
        self.assertEqual(result["attempts"], 2)
        self.assertEqual(result["cost_per_accepted_usd_micros"], 1400)

    def test_freeze_before_judge(self):
        for status in ("accepted", "rejected"):
            rows = example()
            rows[-1]["status"] = status
            if status == "rejected":
                rows[-1]["checks"]["obligations"] = "unknown"
            for latency in (2400, 401):
                rows[-2]["latency_ms"] = latency
                with self.subTest(status=status, latency=latency), self.assertRaisesRegex(
                        ValueError, "overlaps earlier work"):
                    validate(rows)
            rows[-2]["latency_ms"] = 400
            self.assertEqual(validate(rows)["status"], status)
        rows = example()
        rows[2]["phase"] = "judge"
        with self.assertRaisesRegex(ValueError, "work after final judge"):
            validate(rows)

    def test_rejection_requires_an_independent_negative_or_unknown_result(self):
        rows = example()
        rows[-1]["status"] = "rejected"
        with self.assertRaisesRegex(ValueError, "verdict disagrees"):
            validate(rows)
        rows[-1]["checks"]["scope"] = "fail"
        for drop in ({"model"}, {"judge"}, {"model", "judge"}):
            events = [e.copy() for e in rows if e["event"] not in drop
                      and e.get("phase") not in drop]
            for i, e in enumerate(events):
                e["seq"] = i
            with self.subTest(drop=drop), self.assertRaisesRegex(
                    ValueError, "prior model work|missing final independent check"):
                validate(events)
        rows[-2]["outcome"] = "error"
        with self.assertRaisesRegex(ValueError, "missing final independent check"):
            validate(rows)
        rows[-2]["outcome"] = "ok"
        rows[-1]["checks"] = dict.fromkeys(rows[-1]["checks"], "unknown")
        rows[-1]["report_sha256"] = None
        with self.assertRaisesRegex(ValueError, "missing evidence pins"):
            validate(rows)

    def test_unknown_cost_or_tokens_are_not_zero(self):
        rows = example()
        rows[1].update(cost_usd_micros=None, tokens=None)
        with self.assertRaises(ValueError):
            validate(rows)
        rows[0]["manifest"]["limits"].update(cost_usd_micros=None, tokens=None)
        result, = summarize([validate(rows)])
        self.assertIsNone(result["tokens"])
        self.assertIsNone(result["cost_per_accepted_usd_micros"])
        self.assertIsNone(result["total_cost_usd_micros"])

    def test_statuses_and_preflight(self):
        trials = []
        for i, status in enumerate(("unsupported", "timeout", "budget", "infra_error"), 1):
            rows = example(i)
            rows[-1].update(status=status, candidate_sha256=None, report_sha256=None,
                            checks=dict.fromkeys(rows[-1]["checks"], "unknown"))
            if status == "unsupported":
                rows = [rows[0], rows[-1]]
                rows[-1]["seq"] = 1
            trials.append(validate(rows))
        result, = summarize(trials)
        self.assertEqual(result["attempts"], 4)
        self.assertEqual(result["total_cost_usd_micros"], 2100)

    def test_malformed_and_unsupported_records(self):
        for index, patch in [(0, {"schema": True}), (0, {"task_id": "T70"}),
                             (1, {"iteration": 2}), (1, {"cost_usd_micros": -1}),
                             (1, {"cost_usd_micros": 0.1}), (1, {"cost_usd_micros": True}),
                             (2, {"seq": 3}), (2, {"elapsed_ms": 5}), (2, {"run_id": "other"}),
                             (2, {"raw": "forbidden"}), (3, {"phase": "unregistered"}),
                             (-2, {"outcome": "unknown"}), (-1, {"candidate_sha256": None}),
                             (-1, {"report_sha256": "bad"}), (-1, {"status": "done"})]:
            with self.subTest(patch=patch), self.assertRaises(ValueError):
                rows = example()
                rows[index].update(patch)
                validate(rows)
        for events in [[], example()[:-1], example() + [example()[-1]]]:
            with self.assertRaises(ValueError):
                validate(events)

    def test_duplicate_json_keys(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "trial.jsonl"
            path.write_text('{"event":"start","event":"end"}\n', encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "duplicate JSON key"):
                API["read_run"](path, 1)

    def test_checks_and_limits(self):
        for check in ("behavior", "regression", "scope", "obligations"):
            rows = example()
            rows[-1]["checks"][check] = "unknown"
            with self.assertRaises(ValueError):
                validate(rows)
        for key in ("iterations", "tokens", "elapsed_ms", "cost_usd_micros"):
            rows = example()
            rows[0]["manifest"]["limits"][key] = 1
            with self.assertRaises(ValueError):
                validate(rows)
        rows = example()
        rows[1]["tokens"]["cached_input"] = 999
        with self.assertRaises(ValueError):
            validate(rows)

    def test_group_integrity(self):
        run = validate(example())
        with self.assertRaisesRegex(ValueError, "duplicate run"):
            list(summarize([run, run]))
        different = example(2)
        different[0]["replicate"] = 1
        with self.assertRaisesRegex(ValueError, "duplicate replicate"):
            list(summarize([run, validate(different)]))
        different = example(2)
        different[0]["manifest"]["model"] = "new-model"
        with self.assertRaisesRegex(ValueError, "mixed conditions"):
            list(summarize([run, validate(different)]))
        different[0]["task_id"] = "001"
        self.assertEqual(len(list(summarize([run, validate(different)]))), 2)
        different[0]["manifest"]["sha256"]["plan"] = "0" * 64
        with self.assertRaisesRegex(ValueError, "mixed study"):
            list(summarize([run, validate(different)]))


if __name__ == "__main__":
    unittest.main()
