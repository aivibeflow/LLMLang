"""Integration boundaries of the checker, using only the archived stream."""
import unittest

from check import check, diagnose


class ReplayTest(unittest.TestCase):
    def setUp(self):
        self.lines = diagnose.load()

    def test_interleaved_diagnostic(self):
        # A second real diagnostic between the two cancel records exercises
        # both selectors without depending on either fixed source line.
        diagnostic = next(raw for raw in self.lines if b"Insufficient memory" in raw)
        index = self.lines.index(next(raw for raw in self.lines if raw.startswith(b"PAIR 0 2 cancel ")))
        self.lines.insert(index + 1, diagnostic)
        result = check(self.lines)
        self.assertEqual(result["diagnostics"][2]["lines"], [index + 1, index + 3])

    def test_corrupt_producer(self):
        roster = list(diagnose.edits(self.lines))
        name, edits = roster[4]
        target, = edits
        diagnostic = target - 1
        self.assertIn(b"Insufficient memory", self.lines[diagnostic])
        for defect in (roster[:4] + roster[5:], roster[:4] + roster[3:],
                       roster[:4] + [(name, {diagnostic: b""})] + roster[5:],
                       roster[:4] + [(name, dict(edits) | {diagnostic: b""})] + roster[5:]):
            with self.assertRaisesRegex(RuntimeError, "incorrect mutation"):
                check(self.lines, producer=lambda _: defect)

    def test_truncated_original(self):
        with self.assertRaises(ValueError):
            check([raw for raw in self.lines if not raw.startswith(b"PAIR 1 0 return ")])


if __name__ == "__main__":
    unittest.main()
