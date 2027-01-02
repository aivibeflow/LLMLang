"""Organizer witnesses for the checked-in frozen projects.

These controls preserve both valid behavior and deliberate disagreements.
Never load code from a participant's submission or execution workspace.
"""
import hashlib
import json
from pathlib import Path
import runpy
from types import SimpleNamespace
import unittest


def project(name):
    source = Path(__file__).resolve().parent / "examples" / "projects" / (name + ".py")
    return SimpleNamespace(**runpy.run_path(str(source)))


class FrozenProjectTests(unittest.TestCase):
    def test_calculator_source_and_dispatch_pins(self):
        path = Path(__file__).parent / "examples/projects/calculator.json"
        data = path.read_bytes()
        self.assertEqual(hashlib.sha256(data).hexdigest(),
                         "ea11f36438314ad19f5d00dd3e82e19c65682cd277c42a623f1e6be1a00c21d8")
        rows = json.loads(data)
        self.assertEqual(len(rows), 5)
        entry, = [r["canonicalBody"] for r in rows if "call (" in r["canonicalBody"]]
        for op in "+-*/":
            helper, = [r for r in rows if r["canonicalBody"] == "{ return left " + op + " right; }"]
            self.assertIn(f'b"{op}" => call ("{helper["implHash"]}" , '
                          f'"{helper["providedContractHash"]}" , left , right)', entry)

    def test_pricing_ties_and_direct_domain(self):
        p = project("pricing")
        # T57.07 allows either winner at a positive tie. This body prefers Store.
        for gross in range(1200, 1212):
            self.assertEqual(p.rebate(gross, True), (100, "Store"))
        self.assertEqual(p.quote(606, 2, True), (1111, "Member"))
        # T56.07 is reachable directly, outside the set of quote products.
        self.assertFalse(any(2999 % n == 0 and 2999 // n <= 2000 for n in range(1, 21)))
        self.assertEqual(p.rebate(2999, True), (249, "Member"))

    def test_ledger_failed_write_leaks_balances(self):
        p = project("ledger")
        journal = (p.Entry(0, 0, 1, 2), p.Entry(1, 1, 2, 1))
        request = p.Entry(3, 0, 1, 3)
        earlier = p.State((4, 2, 9), journal[:1])
        self.assertEqual(p.transfer(earlier, request, True), ("WriteFailed", earlier))
        # T58.10 and T59.08 contradict L5 despite conserving total funds.
        before = p.State(earlier.balances, journal)
        status, after = p.transfer(before, request, True)
        self.assertEqual((status, after), ("WriteFailed", p.State((1, 5, 9), journal)))
        self.assertEqual(sum(before.balances), sum(after.balances))
        self.assertNotEqual(before, after)

    def test_lowering_loses_overflow_and_trace_prefix(self):
        p = project("lowering")
        # T60.04 is outside the success-only comparison in T61.
        code = (("emit", 0), ("add", -3), ("add", 3), ("emit", 1))
        self.assertEqual(p.run(code, -126), ("Overflow", None, ((0, -126),)))
        self.assertEqual(p.run(p.lower(code), -126), ("Ok", -126, ((0, -126), (1, -126))))
        self.assertEqual(p.run(code, -125), p.run(p.lower(code), -125))

    def test_verifier_filters_stale_evidence_and_unresolved_results(self):
        p = project("verification")
        caller, provider = p.Goal("caller", "q", "a"), p.Goal("provider", "q", "b")
        stale = p.Goal("provider", "q", "c")
        rows = (p.Receipt(caller, "Proved", "n", False, False),
                p.Receipt(stale, "Proved", "n", False, False))
        # T63.02 and T63.07 expose defects in the supplied clauses alone.
        for verdict in ("Failed", "Conditional", "Unknown", "Unsupported"):
            decision = p.admit(caller, provider, rows, "n", "Unknown", verdict)
            self.assertEqual(decision, (("Proved", 0), (verdict, None), False))
        replay = p.Receipt(provider, "Proved", "m", True, True)
        self.assertEqual(p.resolve(provider, rows + (replay,), "n", "Failed"), ("Proved", 2))

    def test_commit_ignores_changed_snapshot(self):
        p = project("commit")
        edits = (p.Edit(2, "b"), p.Edit(4, "c"))
        server = p.Server(("h", "a"), p.Pin("v", "p"), edits)
        stale = p.Receipt(0, "a", edits[0], p.Pin("v", "q"), "Pass")
        # T64.09 requires ("Stale", server). T65 C3 permits this faulty append.
        result = p.commit(server, 0, "a", stale)
        self.assertEqual(result, ("Published", server._replace(history=("h", "a", "b"))))
        self.assertNotEqual(result, ("Stale", server))
        changed = stale._replace(provider=p.Pin("w", "p"))
        self.assertEqual(p.commit(server, 0, "a", changed), ("Stale", server))

    def test_recovery_preserves_original_revision_after_lost_reply(self):
        p = project("recovery")
        first, later = p.Request("x", 0, "A"), p.Request("z", 1, "C")
        self.assertEqual(p.publish((), first, "before"), (None, ()))
        reply, log = p.publish((), first, "after")
        self.assertIsNone(reply)
        self.assertEqual(p.recover(log), (1, "A"))
        reply, log = p.publish(log, later)
        self.assertEqual(reply, p.Reply("Published", 2))
        # T66.04 requires revision 1. T67 C2 also permits the wrong revision 2.
        self.assertEqual(p.publish(log, first), (p.Reply("Published", 1), (first, later)))
        self.assertEqual(p.recover(log), (2, "C"))


if __name__ == "__main__":
    unittest.main()
