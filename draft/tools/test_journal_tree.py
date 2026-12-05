import io
import json
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path

from journal_tree import aggregate, forest, load, main


def write_journal(records):
    directory = tempfile.mkdtemp()
    path = Path(directory) / "journal.jsonl"
    with open(path, "w") as stream:
        for record in records:
            stream.write(json.dumps(record) + "\n")
    return str(path)


class LoadTests(unittest.TestCase):
    def test_skips_bookkeeping_and_builds_intervals(self):
        path = write_journal([
            {"category": "start", "step": "mcp-e2e", "schema": 1},
            {"category": "scenario", "step": "check_x", "start_ns": 100,
             "elapsed_ns": 50, "status": "passed"},
            {"category": "mcp", "step": "build_package", "start_ns": 110,
             "elapsed_ns": 30, "status": "passed"},
            {"category": "summary", "step": "mcp-e2e", "elapsed_ns": 1},
        ])
        rows = load(path)
        self.assertEqual([row["name"] for row in rows],
                         ["scenario/check_x", "mcp/build_package"])
        self.assertEqual(rows[1]["start"], 110)
        self.assertEqual(rows[1]["end"], 140)


class ForestTests(unittest.TestCase):
    def test_nests_contained_intervals(self):
        roots = forest(load(write_journal([
            {"category": "scenario", "step": "outer", "start_ns": 0,
             "elapsed_ns": 100, "status": "passed"},
            {"category": "mcp", "step": "verify", "start_ns": 10,
             "elapsed_ns": 80, "status": "passed"},
            {"category": "solver", "step": "Z3", "start_ns": 20,
             "elapsed_ns": 60, "status": "passed"},
            {"category": "command", "step": "ls", "start_ns": 200,
             "elapsed_ns": 5, "status": "passed"},
        ])))
        self.assertEqual(len(roots), 2)
        self.assertEqual(roots[0]["name"], "scenario/outer")
        self.assertEqual(roots[0]["children"][0]["name"], "mcp/verify")
        self.assertEqual(roots[0]["children"][0]["children"][0]["name"],
                         "solver/Z3")
        self.assertEqual(roots[1]["name"], "command/ls")


class AggregateTests(unittest.TestCase):
    def test_merges_siblings_and_sums_children(self):
        roots = forest(load(write_journal([
            {"category": "scenario", "step": "outer", "start_ns": 0,
             "elapsed_ns": 100, "status": "passed"},
            {"category": "mcp", "step": "build", "start_ns": 10,
             "elapsed_ns": 10, "status": "passed"},
            {"category": "mcp", "step": "build", "start_ns": 40,
             "elapsed_ns": 20, "status": "passed"},
            {"category": "compiler", "step": "rustc", "start_ns": 45,
             "elapsed_ns": 10, "status": "passed"},
        ])))
        tree = aggregate(roots)
        self.assertEqual(tree[0]["name"], "scenario/outer")
        self.assertEqual(tree[0]["children"][0]["name"], "mcp/build")
        self.assertEqual(tree[0]["children"][0]["count"], 2)
        self.assertEqual(tree[0]["children"][0]["total"], 30)
        self.assertEqual(tree[0]["children"][0]["children"][0]["name"],
                         "compiler/rustc")
        self.assertEqual(tree[0]["children"][0]["children"][0]["total"], 10)


class MainTests(unittest.TestCase):
    def run_main(self, argv):
        out = io.StringIO()
        with redirect_stdout(out):
            status = main(argv)
        return status, out.getvalue()

    def test_prints_tree_with_shares_and_counts(self):
        path = write_journal([
            {"category": "scenario", "step": "outer", "start_ns": 0,
             "elapsed_ns": 1_000_000_000, "status": "passed"},
            {"category": "mcp", "step": "build", "start_ns": 100_000_000,
             "elapsed_ns": 400_000_000, "status": "passed"},
            {"category": "compiler", "step": "rustc", "start_ns": 150_000_000,
             "elapsed_ns": 200_000_000, "status": "passed"},
        ])
        status, text = self.run_main([path, "--min-seconds", "0.1"])
        self.assertEqual(status, 0)
        self.assertIn("total measured: 1.0s", text)
        self.assertIn("scenario/outer", text)
        self.assertIn("mcp/build", text)
        self.assertIn("40.0%", text)
        self.assertIn("compiler/rustc", text)
        self.assertIn("50.0%", text)

    def test_threshold_hides_small_nodes(self):
        path = write_journal([
            {"category": "scenario", "step": "outer", "start_ns": 0,
             "elapsed_ns": 1_000_000_000, "status": "passed"},
            {"category": "mcp", "step": "tiny", "start_ns": 100_000_000,
             "elapsed_ns": 10_000_000, "status": "passed"},
        ])
        status, text = self.run_main([path])
        self.assertEqual(status, 0)
        self.assertIn("scenario/outer", text)
        self.assertNotIn("mcp/tiny", text)

    def test_truncates_long_levels(self):
        records = [{"category": "scenario", "step": "outer", "start_ns": 0,
                    "elapsed_ns": 1_000_000_000, "status": "passed"}]
        for index in range(5):
            records.append({"category": "mcp", "step": f"call_{index}",
                            "start_ns": 100_000_000 * (index + 1),
                            "elapsed_ns": 50_000_000, "status": "passed"})
        status, text = self.run_main(
            [write_journal(records), "--min-seconds", "0", "--max-children", "2"])
        self.assertEqual(status, 0)
        self.assertIn("+3 more steps", text)


if __name__ == "__main__":
    unittest.main()
