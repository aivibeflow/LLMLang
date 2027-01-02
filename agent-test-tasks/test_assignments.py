"""Keep organizer controls separate from the participant brief."""
import re
import runpy
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
brief = runpy.run_path(str(HERE / "assignment.py"))["brief"]


class AssignmentTest(unittest.TestCase):
    def test_ten_answers_per_task(self):
        key = (HERE / "secret.md").read_text(encoding="utf-8")
        prompts = sorted((HERE / "examples").glob("T[0-9]*.md"))
        self.assertEqual(len(prompts), 69)
        sections = re.split(r"^## (?=T\d{2}\. )", key, flags=re.MULTILINE)[1:]
        self.assertEqual(len(sections), 69)
        for source, section in zip(prompts, sections):
            title = source.read_text(encoding="utf-8").splitlines()[0][2:]
            with self.subTest(task=title):
                self.assertEqual(section.splitlines()[0], title)
                rows = [line.split("|")[1:-1] for line in section.splitlines()
                        if line.startswith("| T")]
                self.assertEqual([row[0].strip() for row in rows],
                                 [f"{title[:3]}.{i:02}" for i in range(1, 11)])
                self.assertTrue(all(len(row) == 3 and all(cell.strip() for cell in row)
                                    for row in rows))

    def test_briefs_without_organizer_material(self):
        for number in range(1, 70):
            task = f"T{number:02}"
            with self.subTest(task=task):
                text = brief(task, 1 if number == 30 else None)
                self.assertTrue(text.startswith("# " + task + ". "))
                self.assertIn("**Change.**", text)
                self.assertEqual(text.count("**Formal deliverable.**"), int(31 <= number <= 55))
                self.assertEqual(text.count("## Submission and replay"), int(31 <= number <= 55))
                if 31 <= number <= 55:
                    if number <= 40 or number >= 51:
                        self.assertIn("TLA+", text)
                        self.assertIn("TLC", text)
                    if number >= 41:
                        self.assertIn("Lean", text)
                    self.assertIn("SPG", text)
                for private in ("Additional minimum capability", "Independent check",
                                "Contract obligations", "secret.md", "T04-MUTATIONS",
                                "Expected observation", "](", "Study protocol"):
                    self.assertNotIn(private, text)
                self.assertNotRegex(text, r"T\d\d\.\d\d\b")

    def test_only_issued_releases(self):
        for release in range(1, 6):
            text = brief("T30", release)
            self.assertNotIn("**Examples.**", text)
            self.assertEqual(re.findall(r"^\| (\d) \|", text, re.M),
                             [str(i) for i in range(1, release + 1)])
            if release < 5:
                self.assertNotIn("due_by", text)
        for args in (("T30",), ("T30", 0), ("T30", 6), ("T14", 1), ("T31", 1), ("T70",), ("T00",), ("T5",), ("secret.md",)):
            with self.subTest(args=args), self.assertRaises(ValueError):
                brief(*args)
