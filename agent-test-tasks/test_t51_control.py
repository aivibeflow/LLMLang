"""Public controls for T51's finite Python schedule comparison."""
import json
from pathlib import Path
import runpy
import unittest

API = runpy.run_path(str(Path(__file__).with_name("t51_control.py")))


class T51Control(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.rows = API["results"]()

    def test_archived_observations(self):
        here = Path(__file__).parent
        recorded = (here / "examples/t51-control.json").read_text(encoding="utf-8")
        self.assertEqual(recorded, json.dumps(self.rows, indent=2) + "\n")
        table = "\n".join(API["table"](self.rows))
        self.assertIn(table, (here / "FORMAL.md").read_text(encoding="utf-8"))

    def test_schedule_coverage(self):
        # Two serial schedules and four overlapping ones with a forced suffix.
        inputs = 36 * 8 * 8
        self.assertEqual(self.rows["reference"], dict(
            inputs=inputs, schedules=6 * inputs, retries=4 * inputs,
            local_failures=0, serial_mismatches=0, first_mismatch=None))
        mutant = self.rows["stale_publish"]
        self.assertEqual(mutant["schedules"], 6 * inputs)
        self.assertEqual(mutant["retries"], 0)
        self.assertEqual(mutant["local_failures"], 0)
        self.assertEqual(mutant["serial_mismatches"], 2560)

    def test_stale_refusal(self):
        witness = self.rows["stale_publish"]["first_mismatch"]
        self.assertEqual(witness["initial"], (0, 1))
        self.assertEqual(witness["moves"], dict(X=1, Y=-1))
        self.assertEqual(witness["trace"], (
            ("X", "Read", (0, 1), 0), ("Y", "Read", (0, 1), 0),
            ("Y", "Posted", (1, 0), 1), ("X", "Insufficient", (1, 0), 2)))
        self.assertEqual(witness["expected"][-1], ("X", "Posted", (0, 1), 2))

    def test_overlapping_refusals_still_retry(self):
        # Both tests fail for X. Insufficient takes precedence over Full.
        runs = list(API["schedules"]((0, 5), dict(X=2, Y=1)))
        self.assertEqual(len(runs), 6)
        self.assertEqual(sorted(len(t) for _, _, t in runs), [4, 4, 6, 6, 6, 6])
        for end, receipts, trace in runs:
            self.assertEqual(end, (0, 5))
            self.assertEqual([r[1] for r in receipts], ["Insufficient"] * 2)
            self.assertEqual([r[3] for r in receipts], [1, 2])
            if len(trace) == 6:
                self.assertEqual(trace[3][1:], ("Retry", (0, 5), 1))
                self.assertEqual(trace[4][1:], ("Read", (0, 5), 1))

    def test_lost_update_in_public_example(self):
        moves = dict(X=3, Y=2)
        for stale in (False, True):
            end, log, _ = next(run for run in API["schedules"]((4, 1), moves, stale)
                               if "".join(step[0] for step in run[2]).startswith("XYXY"))
            self.assertEqual(log[0], ("X", "Posted", (1, 4), 1))
            self.assertEqual(end, (2, 3) if stale else (1, 4))
            self.assertEqual(log[1][1], "Posted" if stale else "Insufficient")


if __name__ == "__main__":
    unittest.main()
