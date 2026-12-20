"""Offline regression tests for RT-01. No model, Toolchain, or Git history required."""
from copy import deepcopy
import json
from pathlib import Path
import runpy
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
RT = ROOT / "research/language-design/RT-01"
DSPY = RT / "DSPY-PINNED-LOCAL-01"
INHERITED = RT / "DSPY-INHERITED-LIVE-01"
LMQL = RT / "LMQL-PINNED-ROSTER-01"


def script(path):
    with patch.object(sys, "path", [str(path.parent), *sys.path]), patch.dict(sys.modules):
        return runpy.run_path(str(path))


def read(path):
    return json.loads(path.read_bytes())


class InstructionSelection(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.audit = script(DSPY / "audit.py")
        cls.inherited = script(INHERITED / "check.py")

    def test_inherited(self):
        load = self.inherited["read"]
        dev, frozen, held = map(load, ("development-replies", "freeze", "heldout-replies"))
        verify = self.inherited["audit"]
        self.assertEqual(verify(dev, frozen, held), load("evidence"))
        for change in ("reuse_agent", "omit_event", "wrong_selection"):
            with self.subTest(change=change), self.assertRaises(AssertionError):
                candidate, evaluation = deepcopy(frozen), deepcopy(held)
                if change == "reuse_agent":
                    evaluation["families"]["branch"]["original"][0]["agent"] = dev["proposer"]["agent"]
                elif change == "omit_event":
                    evaluation["order"].pop()
                else:
                    candidate["selected_arm"] = "alternative"
                verify(dev, candidate, evaluation)

    def test_archived_counts_and_costs(self):
        self.assertEqual(self.audit["archived"](), read(DSPY / "summary.json"))

    def test_recompute_scores_before_using_freeze(self):
        freeze = read(DSPY / "freeze-37.json")
        # A consistent but invented winner and score must fail against the raw development calls.
        freeze["scores"]["alternative"]["accepted"] = 3
        freeze["selected"] = "alternative"
        with self.assertRaises(AssertionError):
            self.audit["verify_freeze"](ROOT, freeze)

    def test_check_each_receipt_field(self):
        for change in ("choice", "freeze", "prompt", "diagnostic", "reply_bytes_hex", "visible_text",
                       "visible_bytes_hex", "decision", "forward_calls", "drop_repair", "drop_initial"):
            with self.subTest(change=change):
                development = read(DSPY / "development-37.json")
                held = read(DSPY / "heldout-37.json")
                attempts = held["cases"]["branch"]["h4"]["selected"]
                if change == "choice":
                    development["selected"] = "alternative"
                elif change == "freeze":
                    held["freeze_sha256"] = "0" * 64
                elif change.startswith("drop"):
                    attempts.pop(0 if change == "drop_initial" else 1)
                else:
                    attempts[1][change] = {"decision": "accepted", "forward_calls": 0}.get(change, "changed")
                with self.assertRaises(AssertionError):
                    self.audit["exact_data"](ROOT, development, held)

    def test_unmatched_timing(self):
        timings = {seed: [read(DSPY / f"{name}-timing-{seed}.json") for name in ("development", "heldout")]
                   for seed in ("37", "91")}
        timings["91"][1]["calls"]["orphan"] = {"wall_ns": 10, "child_cpu_ns": 1}
        with self.assertRaises(AssertionError):
            self.audit["summarize"](ROOT, read(DSPY / "development-37.json"), read(DSPY / "heldout-37.json"), timings)


class OperationRoster(unittest.TestCase):
    def setUp(self):
        self.summary = script(LMQL / "summarize.py")
        self.audit = self.summary["audit"]
        self.policy = read(LMQL / "protocol.json")
        self.model = read(LMQL / "evidence.json")
        self.server = read(LMQL / "toolchain.json")

    def check_model(self):
        return self.audit["check_model"](self.policy, self.model, historical=True)

    def test_archived_results_and_pairing(self):
        summary = self.summary["main"](LMQL, historical=True)
        self.assertEqual(summary.pop("request_identity"), "unrecorded")
        pairs = summary.pop("paired")
        self.assertEqual(pairs["exact_minus_broad"]["publication_differences"],
                         {"body-only": 0, "binding-only": 1, "mixed": 0})
        self.assertEqual(pairs["cut_minus_exact"]["context_resamples"], [0.0] * 27)
        self.assertEqual(json.loads(json.dumps(summary)), read(LMQL / "summary.json"))

    def test_duplicate_or_missing_attempts(self):
        rows = self.model["observations"]
        rows[-1] = rows[0]
        with self.assertRaises(AssertionError):
            self.check_model()
        rows.pop()
        with self.assertRaises(AssertionError):
            self.check_model()

    def test_recompute_query_and_membership(self):
        for mutation in ({"excluded": []}, {"operation": "delete_row", "revision": "r0",
                                            "reply": '["delete_row","r0"]'},
                         {"reply": '["pin_provider","r1"]'}, {"independent_context_valid": False},
                         {"independent_revision_current": False}, {"query": "wrong"}, {"backend": []}):
            with self.subTest(mutation=mutation):
                model = deepcopy(self.model)
                self.audit["matrix"](model["observations"])["mixed-cut"].update(mutation)
                with self.assertRaises(AssertionError):
                    self.audit["check_model"](self.policy, model, historical=True)

    def test_controls_and_linkage(self):
        attempts = self.check_model()
        check = self.audit["check_server"]
        # Archived catalog labels are insufficient evidence for the new request-level check.
        with self.assertRaises((KeyError, AssertionError)):
            check(self.policy, attempts, self.server)
        for key in ("mixed-replace-body-r1", "mixed-pin-provider-r0"):
            controls = self.server["fixed_positive_and_stale"]
            controls[key]["apply"] = "unexpected"
            with self.assertRaises(AssertionError):
                check(self.policy, attempts, self.server, historical=True)
            self.server = read(LMQL / "toolchain.json")
        self.server["actual_local_model"]["mixed-cut"]["revision_advanced"] = False
        with self.assertRaises(AssertionError):
            check(self.policy, attempts, self.server, historical=True)

    def test_no_submission_on_failure(self):
        row = self.audit["matrix"](self.model["observations"])["mixed-cut"]
        for field in ("operation", "revision", "independent_context_valid", "independent_revision_current"):
            row.pop(field)
        row.update(reply=None, failure="exceeds the provided max_len", backend=[])
        attempts = self.check_model()
        self.assertEqual(self.audit["skipped"](row), "generation-failed")
        with self.assertRaises(AssertionError):
            self.audit["check_server"](self.policy, attempts, self.server, historical=True)

    def test_synthetic_decoded_pieces(self):
        # Supply synthetic text solely to exercise validation of the new receipt format.
        for row in self.model["observations"]:
            request = json.loads(row["query"].splitlines()[1].split(" where OP in ")[0])[:-4]
            if len(row["backend"]) == 2:
                row["backend"][0].update(prefix_text=request, chosen_text=row["operation"][0])
            row["backend"][-1].update(prefix_text=request + row["operation"] + " Revision: r",
                                      chosen_text=row["revision"][1])
        check = self.audit["check_model"]
        attempts = check(self.policy, self.model)
        row = attempts["mixed-exact"]
        original_id = self.audit["identity"](row)
        row.update(reply='["pin_provider","r1"]', operation="pin_provider")
        self.assertNotEqual(original_id, self.audit["identity"](row))
        with self.assertRaises(AssertionError):
            check(self.policy, self.model)

    def test_synthetic_exchange_binds_operation_revision_and_response(self):
        # A fixture-only client exercises the production recorder, without publishing anything.
        tool = script(LMQL / "toolchain.py")
        fixture = self.policy["fixtures"]["mixed"]
        label = "rtlmql-live-mixed-cut"
        api = SimpleNamespace(local=lambda name: {"local": name}, scope=lambda reply: reply,
                              apply_request=lambda ws, rev, key, ops: {
                                  "workspace_id": ws, "expected_revision": rev,
                                  "idempotency_key": key, "operations": ops})
        for revision in ("r0", "r1"):
            answers = iter([{"workspace_id": "ws", "revision": 1},
                            {"revision": 2, "identities": dict(contract="c", original="old", retained="kept", export="e")},
                            *([{"code": "StaleRevision"}, {"revision": 2}] if revision == "r0" else
                              [{"workspace_id": "ws", "revision": 3}, {"snapshot_id": "snapshot"}])])
            client = SimpleNamespace(call=lambda *args, **kwargs: next(answers))
            with patch.dict(sys.modules, mcp_e2e=api):
                receipt = tool["control"](client, label, fixture, "replace_body", revision)
            check = self.audit["check_exchange"]
            exchange = receipt["exchange"]
            check(exchange, label, fixture, "replace_body", revision)
            for operation, rev in (("pin_provider", revision), ("replace_body", "r0" if revision == "r1" else "r1")):
                with self.assertRaises(AssertionError):
                    check(exchange, label, fixture, operation, rev)
            exchange["observed_revision" if revision == "r0" else "result_revision"] = 1 if revision == "r0" else 2
            with self.assertRaises(AssertionError):
                check(exchange, label, fixture, "replace_body", revision)


if __name__ == "__main__":
    unittest.main()
