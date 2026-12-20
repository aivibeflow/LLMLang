"""Test the registry CLI in isolated workspaces with real Git comparison trees."""

from __future__ import annotations

import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

CHECKER = Path("tools/check_research_registry.py")
REGISTRY = "research/research-management/registry"
FILE = f"{REGISTRY}/profiles.json"
REPORT = "research/language-design/RT-01/RT-01-BASELINE.md"
FOLLOWUP = "research/language-design/RT-01/RT-01-FOLLOWUP.md"
START = "<!-- BEGIN STUDY REPORTS -->"
END = "<!-- END STUDY REPORTS -->"
PLAN = (
    f"- [x] Check the baseline. [Report]({REPORT}#observations) [Study `baseline`]({FILE})\n"
    "  - [ ] Check a second profile.\n"
    f"    [Study `extension`]({FILE})\n"
    f"- [ ] Compare the targets. [Study `targets`]({FILE})\n"
)


class ResearchRegistryTests(unittest.TestCase):
    def setUp(self):
        directory = TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)
        # A test invoked from a Git hook must never use the caller's index or worktree.
        self.env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
        self.env.update(GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL=os.devnull)
        (self.root / "tools").mkdir()
        shutil.copyfile(Path(__file__).with_name(CHECKER.name), self.root / CHECKER)
        self.write("PLAN.md", PLAN)
        self.write("research/README.md", "[Studies](../RESEARCH.md#study-reports-by-id)\n")
        self.write(f"{REGISTRY}/README.md", "# Registry guide\n\nStudy records.\n")
        self.write("RESEARCH.md", f"# Register\n\n{START}\n{END}\n\n## Historical results\n")
        self.write(REPORT, "# Baseline results\n\n## Observations\n\nThe reference passed.\n")
        self.baseline = {
            "id": "baseline", "goal": "Check the baseline profile.", "status": "completed",
            "reports": {"reference": REPORT},
            "criteria": [
                {"id": "run", "test": "Replay the reference fixture.",
                 "status": "met", "evidence": ["reference"]},
                {"id": "audit", "test": "Check the recorded observations.",
                 "status": "met", "evidence": ["reference"]},
            ],
        }
        self.extension = {
            "id": "extension", "goal": "Check a second profile.", "status": "partial",
            "reports": {"reference": REPORT},
            "criteria": [
                {"id": "reuse", "test": "Replay the shared baseline.",
                 "status": "met", "evidence": ["reference"]},
                {"id": "extend", "test": "Test the additional cases.",
                 "status": "open", "evidence": []},
            ],
        }
        self.targets = {
            "id": "targets", "goal": "Compare the available targets.", "status": "open",
            "reports": {},
            "criteria": [{"id": "compare", "test": "Compare the target outputs.",
                          "status": "open", "evidence": []}],
        }
        self.studies = [self.baseline, self.extension, self.targets]
        self.save()

    def write(self, name, text):
        path = self.root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")

    def save(self):
        self.write(FILE, json.dumps({"version": 1, "studies": self.studies}))

    def cli(self, *args, error=None):
        result = subprocess.run(
            [sys.executable, "-B", str(CHECKER), *args], cwd=self.root, env=self.env,
            capture_output=True, text=True,
        )
        if error is None:
            self.assertEqual(result.returncode, 0, result.stderr)
        else:
            self.assertNotEqual(result.returncode, 0, result.stdout)
            self.assertIn(error, result.stderr)
            self.assertNotIn("Traceback", result.stderr)
        return result.stdout

    def git(self, *args):
        return subprocess.check_output(["git", *args], cwd=self.root, env=self.env, text=True).strip()

    def base_commit(self):
        self.cli("--write-index")
        self.git("init", "--quiet")
        self.git("add", "--all")
        self.git("-c", "user.name=Registry test", "-c", "user.email=registry@example.invalid",
                 "commit", "--quiet", "-m", "Record the original studies")
        return self.git("rev-parse", "HEAD")

    def test_nested_and_wrapped_items_have_a_stable_generated_index(self):
        register = self.root / "RESEARCH.md"
        before = register.read_bytes()
        self.cli(error="stale RESEARCH.md")
        self.assertEqual(register.read_bytes(), before)
        self.cli("--write-index")
        rendered = register.read_text(encoding="utf-8")
        self.assertTrue(rendered.startswith(f"# Register\n\n{START}"))
        self.assertTrue(rendered.endswith(f"{END}\n\n## Historical results\n"))
        self.assertIn("**baseline** (completed)", rendered)
        self.assertIn("**extension** (partial)", rendered)
        self.assertEqual(rendered.count(f"[Baseline results]({REPORT})"), 2)
        self.assertNotIn("**targets**", rendered)
        self.assertIn("3 studies, 5 criteria", self.cli())
        self.cli("--write-index")
        self.assertEqual(register.read_text(encoding="utf-8"), rendered)

    def test_changed_report_title_invalidates_the_index(self):
        self.cli("--write-index")
        self.write(REPORT, "# Revised baseline\n\nNew observations.\n")
        self.cli(error="stale RESEARCH.md")
        self.cli("--write-index")
        self.cli()

    def test_missing_or_duplicate_markers_cannot_overwrite_history(self):
        for text in ("# History\n", f"{END}\n{START}", f"{START}\n{START}\n{END}"):
            with self.subTest(text=text):
                self.write("RESEARCH.md", text)
                self.cli("--write-index", error="section markers")
                self.assertEqual((self.root / "RESEARCH.md").read_text(encoding="utf-8"), text)

    def test_research_readme_must_link_to_report_index(self):
        self.write("research/README.md", "# Research\n")
        self.cli("--write-index", error="missing research index link")

    def test_each_checkbox_needs_one_unique_study_link(self):
        link = f"[Study `targets`]({FILE})"
        cases = (
            (PLAN.replace(link, ""), "expected one study link"),
            (PLAN.replace(link, f"{link} extra"), "expected one study link"),
            (PLAN.replace(link, f"{link} {link}"), "expected one study link"),
            (PLAN.replace("`targets`", "`extension`"), "duplicate study"),
            (PLAN + f"\n{link}\n", "orphan study link"),
        )
        for plan, error in cases:
            with self.subTest(plan=plan):
                self.write("PLAN.md", plan)
                self.cli("--write-index", error=error)

    def test_other_markdown_task_markers_cannot_hide_unregistered_work(self):
        for marker in ("* [x]", "+ [ ]", "1. [X]", "  3) [x]", "-  [ ]", "-\t[x]", "\t- [ ]", "- [x]\t"):
            with self.subTest(marker=marker):
                self.write("PLAN.md", PLAN + f"{marker} Unregistered study.\n")
                self.cli("--write-index", error="expected one study link")

    def test_ordered_and_unordered_checkboxes_validate_wrapping_and_status(self):
        plan = (PLAN.replace("- [x]", "1. [X]").replace("  - [ ]", "   + [ ]")
                .replace("    [Study", "     [Study").replace("- [ ] Compare", "* [ ] Compare"))
        self.write("PLAN.md", plan)
        self.cli("--write-index")
        self.write("PLAN.md", plan.replace("+ [ ]", "+ [x]"))
        self.cli(error="checkbox and status disagree")

    def test_plan_and_registry_must_agree_in_both_directions(self):
        self.write("PLAN.md", "".join(PLAN.splitlines(keepends=True)[:-1]))
        self.cli("--write-index", error="missing PLAN.md study")
        self.write("PLAN.md", PLAN)
        self.studies.pop()
        self.save()
        self.cli("--write-index", error="missing studies")

    def test_registry_link_must_point_to_the_owning_file(self):
        self.write("PLAN.md", PLAN.replace(FILE, f"{REGISTRY}/other.json", 1))
        self.cli("--write-index", error="incorrect registry link")

    def test_duplicate_record_and_duplicate_json_key_are_rejected(self):
        self.studies.append(self.targets)
        self.save()
        self.cli("--write-index", error="duplicate study ID")
        self.write(FILE, '{"version": 1, "version": 1, "studies": []}')
        self.cli("--write-index", error="duplicate JSON key")

    def test_checkbox_cannot_override_criteria_or_status(self):
        self.write("PLAN.md", PLAN.replace("- [ ] Check", "- [x] Check"))
        self.cli("--write-index", error="checkbox and status disagree")
        self.extension["status"] = "completed"
        self.save()
        self.cli("--write-index", error="criteria require status partial")

    def test_completed_criterion_needs_declared_nonduplicate_evidence(self):
        for refs, error in (([], "needs evidence"), (["invented"], "invalid evidence"),
                            (["reference", "reference"], "invalid evidence")):
            with self.subTest(refs=refs):
                self.baseline["criteria"][0]["evidence"] = refs
                self.save()
                self.cli("--write-index", error=error)

    def test_missing_or_repeated_criteria_do_not_count_as_completion(self):
        run, audit = self.baseline["criteria"]
        for rows, error in (([], "missing completion criteria"),
                            ([run, {**audit, "id": run["id"]}], "duplicate criterion ID"),
                            ([run, {**audit, "test": run["test"]}], "repeated test")):
            with self.subTest(rows=rows):
                self.baseline["criteria"] = rows
                self.save()
                self.cli("--write-index", error=error)

    def test_placeholder_goal_or_test_is_rejected(self):
        self.baseline["goal"] = "TODO define the goal"
        self.save()
        self.cli("--write-index", error="missing goal")
        self.baseline["goal"] = "Check the baseline profile."
        self.baseline["criteria"][0]["test"] = "TBD decide the pass condition"
        self.save()
        self.cli("--write-index", error="missing or repeated test")

    def test_inline_plan_report_must_be_registered_on_the_same_study(self):
        for path in (FOLLOWUP, "research/RT-38/COLD-01/RETRY-01/REPORT.md", "research/RT-38/COLD-01/RESULTS.md"):
            with self.subTest(path=path):
                self.write(path, "# Follow-up\n\nSecond run.\n")
                self.write("PLAN.md", PLAN.replace("Check a second profile.", f"[Results]({path}#notes)"))
                self.cli("--write-index", error="unregistered plan reports")

    def test_report_cannot_declare_another_study_or_uncited_criterion(self):
        for header, error in (
            ("**Study** `targets/compare`. **Experiment** `EXAMPLE-01`.", "declared study 'targets'"),
            ("- **Registry study ID:** `unknown`", "declared study 'unknown'"),
            ("**Study ID:** `unlisted`", "declared study 'unlisted'"),
            ("**Registry study:** [extension](../registry/file.json), criterion `extend`.",
             "declared criterion extension/extend"),
            ("**Registry study ID:** `baseline`\n**Criterion:** `absent`", "declared criterion baseline/absent"),
            ("**Registry criterion:** [`baseline/missing`](../registry/file.json)", "declared criterion baseline/missing"),
            ("**Study** `baseline/run` and `extension/extend`", "declared criterion extension/extend"),
        ):
            with self.subTest(header=header):
                self.write(REPORT, f"# Report\n\n{header}\n\nFindings.\n")
                self.cli("--write-index", error=error)

    def test_metadata_resolves_shared_reports_and_ignores_historical_experiment_ids(self):
        self.write(REPORT, "# Results\n\n**Study ID:** `LOCAL-EXPERIMENT-01`\n"
                           "- **Registry studies** `baseline/run` and `extension/reuse`.\n"
                           "## Related work\n\n**Study** `targets/compare` remains open.\n")
        self.cli("--write-index")
        self.cli()

    def test_all_declared_criterion_ids_must_reference_the_report(self):
        self.baseline["criteria"][0]["id"] = "c1"
        self.baseline["criteria"][1]["id"] = "c2"
        self.save()
        for declaration in ("`baseline/c1/c2`", "`baseline/c1,c2`", "`baseline`, criteria c1 and c2"):
            with self.subTest(declaration=declaration):
                self.write(REPORT, f"# Results\n\n**Registry study** {declaration}\n")
                self.cli("--write-index")
                self.write(REPORT, f"# Results\n\n**Registry study** {declaration.replace('c2', 'c3')}\n")
                self.cli("--write-index", error="declared criterion baseline/c3")

    def test_a_template_index_or_protocol_cannot_stand_in_for_a_report(self):
        for path in ("research/templates/REPORT-TEMPLATE.md", "research/references/reference.md",
                     "research/README.md", f"{REGISTRY}/README.md", "research/RT-01/CASE-01/scope.md",
                     "research/RT-01/CASE-01/protocol.md"):
            with self.subTest(path=path):
                self.write(path, "# Study\n\nA document with a title and text.\n")
                self.baseline["reports"]["reference"] = path
                self.save()
                self.cli("--write-index", error="invalid or missing report")

    def test_missing_untitled_and_empty_reports_are_rejected(self):
        (self.root / REPORT).unlink()
        self.cli("--write-index", error="invalid or missing report")
        for text in ("No report heading here.\n", "# Title only\n"):
            with self.subTest(text=text):
                self.write(REPORT, text)
                self.cli("--write-index", error="empty or untitled report")

    def test_local_report_cannot_escape_research(self):
        for target in ("research/../PLAN.md", "PLAN.md", "https://example.invalid/report.md"):
            with self.subTest(target=target):
                self.baseline["reports"]["reference"] = target
                self.save()
                self.cli("--write-index", error="invalid or missing report")

    def test_report_symlink_is_rejected_even_if_the_target_is_local(self):
        self.write(FOLLOWUP, "# Follow-up\n\nThe reference passed.\n")
        alias = self.root / REPORT
        alias.unlink()
        alias.symlink_to(Path(FOLLOWUP).name)
        self.cli("--write-index", error="invalid or missing report")

    def test_archived_release_requires_a_pinned_revision_and_archive_record(self):
        archive = f"{REGISTRY}/archived-mvp.json"
        revision = "138ba12f754967c9fbc6c0adbf29fc8d591836a3"
        url = f"https://github.com/aivibeflow/LLMLang/blob/{revision}/draft/llmlang_mvp/RELEASE.md"
        self.studies.pop()
        self.save()
        self.write("PLAN.md", PLAN.replace(f"`targets`]({FILE})", f"`targets`]({archive})"))
        self.targets.update(status="partial", reports={"archive": url})
        self.write(archive, json.dumps({"version": 1, "studies": [self.targets]}))
        self.cli("--write-index")
        # The archived entry sorts first, so its cached title must not exempt live studies.
        self.extension["reports"]["reference"] = url
        self.save()
        self.cli("--write-index", error="use a local report")
        self.extension["reports"]["reference"] = REPORT
        self.save()
        self.write(archive, (self.root / archive).read_text().replace(revision, "main"))
        self.cli("--write-index", error="invalid or missing report")

    def test_base_requires_full_commit_id(self):
        self.cli("--base", "HEAD", error="full base commit ID")

    def test_base_detects_study_removed_from_both_plan_and_registry(self):
        base = self.base_commit()
        self.studies.pop()
        self.save()
        self.write("PLAN.md", "".join(PLAN.splitlines(keepends=True)[:-1]))
        self.cli("--write-index")
        self.cli("--base", base, error="targets: lost study from base")

    def test_base_detects_criterion_removed_from_a_completed_study(self):
        base = self.base_commit()
        self.baseline["criteria"].pop()
        self.save()
        self.cli("--write-index")
        self.cli("--base", base, error="lost criteria")

    def test_base_rejects_unassigned_report_and_accepts_evidenced_completion(self):
        base = self.base_commit()
        self.write(FOLLOWUP, "# Follow-up\n\nThe extension passed.\n")
        self.git("add", FOLLOWUP)
        self.cli("--base", base, error="new report has no study")
        self.extension["reports"]["followup"] = FOLLOWUP
        self.extension["criteria"][1].update(status="met", evidence=["followup"])
        self.extension["status"] = "completed"
        self.save()
        self.write("PLAN.md", PLAN.replace("- [ ] Check", "- [x] Check"))
        self.cli("--base", base, "--write-index")
        self.cli("--base", base)

    def test_named_report_inside_a_fixture_directory_still_needs_a_study(self):
        base = self.base_commit()
        for name in ("RT-01-RESULT.md", "REPORT.md", "RETRY-02/REPORT.md", "summary.md"):
            with self.subTest(name=name):
                path = "research/language-design/RT-01/CASE-01/" + name
                self.write(path, "# Result\n\nBounded result.\n")
                self.git("add", path)
                self.cli("--base", base, error=f"{path}: new report has no study")
                (self.root / path).unlink()

    def test_base_distinguishes_fixture_inputs_from_reports(self):
        base = self.base_commit()
        for path in ("research/templates/EXAMPLE.md", "research/references/edition.md",
                     "research/language-design/RT-01/README.md",
                     "research/language-design/RT-01/CASE-01/scope.md",
                     "research/language-design/RT-01/CASE-01/hosted-protocol.md",
                     "research/toolchain-and-collaboration/RT-15/UNISON-IDENTITY-01/identity.md",
                     "research/language-design/RT-01/CASE-01/input.md"):
            self.write(path, "# Fixture\n\nSource material.\n")
        self.git("add", "research")
        self.cli("--base", base)


if __name__ == "__main__":
    unittest.main()
