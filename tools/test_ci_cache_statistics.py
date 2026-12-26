import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from ci_cache_statistics import BACKEND, FIELDS, markdown, summarise


def sample(*, native_cleanup_proofs=None, operation="verify_workspace", **counters):
    stats = {}
    for name, keys in FIELDS.items():
        fields = stats
        for key in keys[:-1]:
            fields = fields.setdefault(key, {})
        fields[keys[-1]] = counters.get(name, 0)
    if native_cleanup_proofs is not None:
        stats["native_cleanup_proofs"] = native_cleanup_proofs
    return json.dumps({"schema": "llmlang-ci-cache-stats/v1", "operation": operation,
                       "cache_stats": stats}) + "\n"


def traced(workspace="a", context="c", toolchain="d", decision="absent", intent="unspecified"):
    row = json.loads(sample())
    event = dict(route="sequence", obligation="b" * 64, context=context * 64, toolchain=toolchain * 64,
                 decision=decision, outcome="verified")
    row["trace"] = dict(workspace=workspace * 64, events=[event], intent=intent, dropped=0, unavailable=0)
    return row


class CacheStatisticsTest(unittest.TestCase):
    def test_backend_coverage_survives_trace_cap_and_legacy_records(self):
        with TemporaryDirectory() as root:
            path = Path(root) / "one"
            r = json.loads(sample(operation="commit_workspace", z3_started=3, history_hits=3,
                                  certificates_rechecked=2, verdict_hits=3, generation_hits=4))
            r["cache_stats"].update(boogie_batches_started=2, generation_disk=dict(hits=2, misses=1))
            r["backend"] = dict.fromkeys(BACKEND, 0)
            r["backend"].update(scalar_batches_requested=2, refinement_batches_requested=1,
                                batch_process_complete=1, z3_unknown=1, z3_unsat=2, receipt_full=1,
                                receipt_partial=1, receipt_miss=2, receipt_unavailable=4,
                                package_certificates=1, local_certificates=1, local_verdicts=1)
            r["trace"] = traced()["trace"]
            r["trace"]["dropped"] = 44
            path.write_text(json.dumps(r) + "\n" + sample(z3_started=7))
            report = summarise([("suite", path), ("empty", Path(root) / "absent")], {})
            c = report["total"]
            self.assertEqual(c["z3_started"], 10)
            self.assertEqual(c["backend_records"], 1)
            self.assertEqual(c["generation_disk_hits"], 2)
            self.assertEqual(c["verdict_hits"], 3)
            self.assertEqual(report["jobs"]["suite"]["operations"]["commit_workspace"]["receipt_partial"], 1)
            text = markdown(report)
            self.assertIn("Backend detail covers 1/2", text)
            self.assertIn("1/4 (25.0%)", text)
            self.assertIn("Unstarted / started without completion | 1 / 1", text)
            self.assertIn("Z3 work inside Boogie is unobserved", text)
            self.assertNotIn("0 / 7", text)

    def test_invalid_backend_detail_never_erases_public_counts(self):
        with TemporaryDirectory() as root:
            path = Path(root) / "one"
            rows = []
            for field, value in [("z3_sat", 1), ("batch_process_complete", 1), ("local_verdicts", 1),
                                 ("prepared_hits", True), ("receipt_partial", "secret")]:
                row = json.loads(sample(generation_hits=1))
                row["cache_stats"].update(boogie_batches_started=0, generation_disk={"hits": "secret"})
                row["backend"] = dict.fromkeys(BACKEND, 0)
                row["backend"][field] = value
                rows.append(row)
            path.write_text("\n".join(map(json.dumps, rows)))
            report = summarise([("suite", path)], {})
            self.assertEqual(report["total"]["generation_hits"], 5)
            self.assertEqual(report["total"]["backend_invalid"], 5)
            self.assertEqual(report["total"]["generation_disk_invalid"], 5)
            self.assertNotIn("secret", json.dumps(report))

    def test_decimal_replay_distinguishes_bad_witness_from_local_repair(self):
        with TemporaryDirectory() as root:
            path = Path(root) / "decimal"
            rows = [traced(decision=d) for d in ("package", "unadmitted", "local")]
            for row in rows:
                row["trace"]["events"][0]["route"] = "decimal_certificate"
            rows[1]["trace"]["events"][0]["outcome"] = "fallback"
            path.write_text("\n".join(map(json.dumps, rows)))
            report = summarise([("one", path)], {})
            detail = report["proof_identities"]["routes"]["decimal_certificate"]
            self.assertEqual(detail["events"], 3)
            self.assertEqual(detail["same_workspace_later_operation"], 2)
            self.assertEqual(detail["later_reported_reuse"], 1)
            self.assertEqual(report["total"]["history_hits"], 0)

    def test_identity_repeats_do_not_imply_history_admission(self):
        with TemporaryDirectory() as root:
            left, right = Path(root) / "one", Path(root) / "two"
            rows = [traced(), traced(decision="local"), traced(workspace="f"), traced(context="e"),
                    traced(toolchain="e"), traced(intent="negative")]
            rows[-1]["trace"]["dropped"] = 2
            left.write_text("\n".join(map(json.dumps, rows)))
            right.write_text(sample() + json.dumps(traced(intent="cold")))
            result = summarise([("one", left), ("two", right), ("absent", Path(root) / "missing")], {})
            self.assertFalse(result["complete"])
            detail = result["proof_identities"]
            self.assertEqual(detail["coverage"], dict(reported=7, legacy=1, dropped=2, unavailable=0))
            self.assertEqual(detail["routes"]["sequence"], dict(
                keys=3, repeated_keys=1, cross_job_keys=1, same_workspace_later_operation=2, later_reported_reuse=1, events=7))
            self.assertEqual(detail["examples"][0]["jobs"], {"one": 4, "two": 1})
            self.assertEqual({e["intent"] for e in detail["breakdown"]}, {"cold", "negative", "unspecified"})
            self.assertEqual(result["total"]["history_hits"], 0)
            self.assertIn("Cross-job keys", markdown(result))

    def test_malformed_optional_traces_do_not_erase_counters_or_echo_content(self):
        with TemporaryDirectory() as root:
            path = Path(root) / "bad"
            rows = [traced() for _ in range(6)]
            rows[0]["trace"]["events"][0]["decision"] = "secret"
            rows[1]["trace"]["events"][0]["context"] = "secret"
            rows[2]["trace"]["events"] *= 33
            rows[3]["trace"]["events"][0]["route"] = []
            rows[4]["trace"]["unavailable"] = True
            rows[5]["trace"]["intent"] = "secret"
            path.write_text("\n".join(map(json.dumps, rows)))
            result = summarise([("test", path)], {})
            self.assertEqual(result["total"]["records"], 6)
            self.assertEqual(result["proof_identities"]["coverage"], {"invalid": 6})
            self.assertNotIn("secret", json.dumps(result))
            self.assertNotIn("secret", markdown(result))

    def test_summary_cap_counts_omitted_observations(self):
        from unittest.mock import patch
        with TemporaryDirectory() as root, patch("ci_proof_trace.MAX_EVENTS", 1):
            path = Path(root) / "bounded"
            path.write_text((json.dumps(traced()) + "\n") * 3)
            result = summarise([("test", path)], {})
            self.assertEqual(result["proof_identities"]["coverage"]["summary_dropped"], 2)
            self.assertEqual(result["total"]["records"], 3)


    def test_boogie_starts_have_separate_coverage(self):
        with TemporaryDirectory() as root:
            path = Path(root) / "batches"
            entry = json.loads(sample(operation="commit_workspace"))
            entry["cache_stats"]["boogie_batches_started"] = 6
            path.write_text(sample(z3_started=10) + json.dumps(entry))
            result = summarise([("test", path)], {})
            self.assertEqual(result["total"]["z3_started"], 10)
            self.assertEqual(result["jobs"]["test"]["operations"]["commit_workspace"]["boogie_batches_started"], 6)
            self.assertIn("6 across 1/2 recorded operations", markdown(result))
            entry["cache_stats"]["boogie_batches_started"] = False
            path.write_text(json.dumps(entry))
            self.assertFalse(summarise([("test", path)], {})["complete"])

    def test_misses_preserve_operation_and_legacy_coverage(self):
        with TemporaryDirectory() as root:
            path = Path(root) / "mixed"
            entry = json.loads(sample(history_misses=3, operation="commit_workspace"))
            entry["history_misses"] = dict(no_candidate=2, unadmitted_candidate=1, secondary_hits=2)
            path.write_text(sample(history_misses=7) + json.dumps(entry))
            result = summarise([("test", path)], {})
            self.assertEqual(result["total"]["history_misses"], 10)
            self.assertIn("| Total | 1/2 | 2 | 1 | 2 |", markdown(result))
            by_op = result["jobs"]["test"]["operations"]
            self.assertNotIn("history_secondary_hits", by_op["verify_workspace"])
            self.assertEqual(by_op["commit_workspace"]["history_secondary_hits"], 2)
            for bad in (dict(no_candidate=1), dict(secondary_hits=4),
                        dict(secondary_hits=-1), dict(unadmitted_candidate=True)):
                changed = dict(entry, history_misses={**entry["history_misses"], **bad})
                path.write_text(json.dumps(changed))
                self.assertFalse(summarise([("test", path)], {})["complete"])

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

    def test_native_lookup_totals_are_separate_and_include_reporting_coverage(self):
        with TemporaryDirectory() as root:
            cold = Path(root) / "cold"
            warm = Path(root) / "warm"
            legacy = Path(root) / "legacy"
            cold.write_text(sample(native_cleanup_proofs={"hits": 0, "misses": 1},
                                   generation_misses=1, verdict_misses=2), encoding="utf-8")
            warm.write_text(sample(native_cleanup_proofs={"hits": 1, "misses": 0},
                                   operation="commit_workspace", generation_hits=1), encoding="utf-8")
            legacy.write_text(sample(package_rows=4, certificates_replayed=2), encoding="utf-8")
            summary = summarise([("cold", cold), ("warm", warm), ("legacy", legacy)], {})
            self.assertEqual(summary["native_cleanup_proofs"], {
                "hits": 1, "misses": 1, "reported_records": 2,
                "recorded_operations": 3, "hit_rate": 0.5,
            })
            self.assertEqual(summary["jobs"]["cold"]["native_cleanup_proofs"]["hit_rate"], 0)
            self.assertEqual(summary["jobs"]["warm"]["native_cleanup_proofs"]["hit_rate"], 1)
            self.assertNotIn("native_cleanup_proofs", summary["jobs"]["legacy"])
            self.assertEqual(summary["total"]["generation_hits"], 1)
            self.assertEqual(summary["total"]["generation_misses"], 1)
            self.assertEqual(summary["total"]["verdict_misses"], 2)
            self.assertEqual(summary["total"]["package_rows"], 4)
            self.assertEqual(summary["total"]["certificates_replayed"], 2)
            self.assertIn("| Total | 2/3 | 1 | 1 | 1/2 (50.0%) |", markdown(summary))
            self.assertIn("| legacy | 0/1 | | | n/a |", markdown(summary))

    def test_native_hit_rate_is_unmeasured_without_lookups(self):
        with TemporaryDirectory() as root:
            legacy = Path(root) / "legacy"
            legacy.write_text(sample(), encoding="utf-8")
            summary = summarise([("legacy", legacy)], {})
            self.assertNotIn("native_cleanup_proofs", summary)
            self.assertIn("Native cleanup proof lookups were unmeasured", markdown(summary))

            empty = Path(root) / "empty"
            empty.write_text(sample(native_cleanup_proofs={"hits": 0, "misses": 0}), encoding="utf-8")
            summary = summarise([("empty", empty), ("legacy", legacy)], {})
            self.assertNotIn("hit_rate", summary["native_cleanup_proofs"])
            self.assertIn("| Total | 1/2 | 0 | 0 | n/a |", markdown(summary))

    def test_invalid_native_lookup_counter_marks_journal_missing(self):
        with TemporaryDirectory() as root:
            path = Path(root) / "invalid"
            path.write_text(sample(native_cleanup_proofs={"hits": True, "misses": 0}), encoding="utf-8")
            summary = summarise([("invalid", path)], {})
            self.assertEqual(summary["jobs"]["invalid"]["coverage"], "missing")
            self.assertIn("native_cleanup_proofs.hits", summary["jobs"]["invalid"]["reason"])
            self.assertNotIn("native_cleanup_proofs", summary)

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
