import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from ci_cache_statistics import FIELDS, markdown, summarise


def sample(**counters):
    stats = {}
    for name, keys in FIELDS.items():
        fields = stats
        for key in keys[:-1]:
            fields = fields.setdefault(key, {})
        fields[keys[-1]] = counters.get(name, 0)
    return json.dumps({"schema": "llmlang-ci-cache-stats/v1", "operation": "verify_workspace",
                       "cache_stats": stats}) + "\n"


class CacheStatisticsTest(unittest.TestCase):
    def test_sums_counts_and_separates_package_from_local(self):
        with TemporaryDirectory() as root:
            a = Path(root) / "a"
            b = Path(root) / "b"
            a.write_text(sample(package_rows=2, package_checks_avoided=2, history_checks_avoided=2,
                                history_hits=2, history_misses=18, z3_started=18), encoding="utf-8")
            b.write_text(sample(local_rows=3, history_checks_avoided=3, history_hits=3), encoding="utf-8")
            summary = summarise([("server", a), ("native", b)], {"server": {"result": "success"}})
            self.assertTrue(summary["complete"])
            self.assertEqual(summary["total"]["package_checks_avoided"], 2)
            self.assertEqual(summary["total"]["history_checks_avoided"], 5)
            self.assertIn("5/23 (21.7%)", markdown(summary))

    def test_missing_and_failed_job_are_not_successful_zeros(self):
        with TemporaryDirectory() as root:
            a = Path(root) / "a"
            a.write_text(sample(), encoding="utf-8")
            summary = summarise([("server", a), ("native", a.with_name("missing"))], {"server": "failure"})
            self.assertFalse(summary["complete"])
            self.assertEqual(summary["jobs"]["server"]["coverage"], "partial")
            self.assertEqual(summary["jobs"]["native"]["coverage"], "missing")
            self.assertIn("Recorded subtotal (incomplete)", markdown(summary))
            self.assertIn("n/a", markdown(summary))

    def test_matrix_shards_inherit_reusable_workflow_result(self):
        with TemporaryDirectory() as root:
            a = Path(root) / "authoring"
            b = Path(root) / "numeric"
            a.write_text(sample(package_rows=2), encoding="utf-8")
            b.write_text(sample(local_rows=3), encoding="utf-8")
            jobs = [("server/authoring", a), ("server/numeric", b)]
            good = summarise(jobs, {"server": {"result": "success"}})
            self.assertTrue(good["complete"])
            self.assertEqual(good["total"]["records"], 2)
            bad = summarise(jobs, {"server": {"result": "failure"}})
            self.assertFalse(bad["complete"])
            self.assertTrue(all(j["coverage"] == "partial" for j in bad["jobs"].values()))


if __name__ == "__main__":
    unittest.main()
