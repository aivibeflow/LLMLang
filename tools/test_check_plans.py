"""Mutation tests for the Markdown plan registers."""
import unittest

import check_plans as gate


class PlanTests(unittest.TestCase):
    def test_integration_boundaries(self):
        edges = gate.check(gate.ROOT)
        for key, dependency in (("T06-ABI", "L04"), ("T11-ABI", "L06"),
                                ("T11", "T10"), ("IO09", "T12"), ("IO09", "T13"),
                                ("T15", "L07"), ("B4b", "LL-020"), ("B4b", "B2R")):
            self.assertIn(dependency, edges[key])

        def closure(key):
            todo, seen = [key], set()
            while todo:
                current = todo.pop()
                seen.add(current)
                todo.extend(set(edges[current]) - seen)
            return seen

        self.assertFalse(any(k.startswith(("T16", "TLA-")) for k in closure("T15")))
        self.assertFalse({"B2R", "LL-020"} & closure("B4a"))
        self.assertNotIn("T12", closure("IO06"))

        # ADR-079: current builds must not depend on a historical release pair.
        release_migration = {f"U{n:03}" for n in range(107, 122)}
        self.assertFalse(closure("U128") & release_migration)
        self.assertIn("U122", closure("U128"))
        self.assertIn("U119", closure("U121"))

    def test_bad_dependencies(self):
        for error, pairs in (("duplicate task", [("A", []), ("A", [])]),
                             ("unknown", [("A", ["B"])]),
                             ("unknown", [("D05", []), ("A", ["D05:P10"])]),
                             ("cycle", [("A", ["B"]), ("B", ["A"])]),
                             ("cycle", [("A", ["D05:P01"]), ("D05", ["A"])])):
            with self.subTest(error=error, pairs=pairs), self.assertRaisesRegex(ValueError, error):
                gate.graph(pairs)

    def test_register_fields(self):
        row = "| C01 | done | - | 021 | v16 | verify | reject | report | - |"
        text = f"## C01. Types\n\n{gate.HEADER}\n" + "| --- " * 9 + "|\n" + row
        read = lambda data: list(gate.register("plan-classes.md", data, {"021"}))
        self.assertEqual(read(text), [("C01", [])])
        for old, new, error in (("report", "-", "evidence"), ("done", "partial", "remaining"),
                                ("done", "ok", "status"), ("021", "022", "unaccepted"),
                                ("reject", "-", "control"), ("verify", "a | b", "cells"),
                                ("## C01", "## C02", "sections")):
            with self.subTest(error=error), self.assertRaisesRegex(ValueError, error):
                read(text.replace(old, new))

    def test_verification_register(self):
        plan = (gate.ROOT / "plan-verification.md").read_text(encoding="utf-8")
        index = (gate.ROOT / "PLAN.md").read_text(encoding="utf-8")
        table = index.split("#### Verifier soundness register\n")[1].split("\n## ")[0]
        def read(data):
            return dict(gate.register("plan-verification.md", data, {"082", "083"}))
        text = plan + "\n" + table
        self.assertEqual(read(text)["V6"], ["V1", "V2", "V3", "V4", "V5"])
        with self.assertRaisesRegex(ValueError, "arguments"):
            read(text.replace("| V1. ", "| V2. ", 1))
        with self.assertRaisesRegex(ValueError, "disagree"):
            read("\n".join(line for line in text.splitlines() if not line.startswith("| V3 |")))
        with self.assertRaisesRegex(ValueError, "control"):
            read(text.replace("Reject an extra premise |", "- |", 1))

    def test_unified_audit(self):
        text = (gate.ROOT / "plan-adr.md").read_text(encoding="utf-8")
        self.assertEqual(gate.audit_edges("019–021,034"), ["U019", "U020", "U021", "U034"])
        with self.assertRaisesRegex(ValueError, "reversed"):
            gate.audit_edges("021–019")
        for old, new, error in (("Task totals by recorded status", "Old totals", "expected"),
                                ("| 002 |", "| 001 |", "duplicate"),
                                ("| 001 |", "| 001 | extra |", "cells")):
            with self.subTest(error=error), self.assertRaisesRegex(ValueError, error):
                list(gate.audit(text.replace(old, new, 1)))


if __name__ == "__main__":
    unittest.main()
