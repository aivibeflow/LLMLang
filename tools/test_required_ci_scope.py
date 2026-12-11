"""Exercise required CI scope against Git merge trees, not a path-list mock."""

from __future__ import annotations

import subprocess
import tempfile
import unittest
from pathlib import Path

from required_ci_scope import classify

ADR = "draft/adr/053-threads-coroutines-and-local-storage.md"
AUTHORING_GUIDES = (
    "AGENTS.md", "CONTRIBUTING.md", "draft/docs/bootstrap.md", "draft/docs/server.md"
)


class RequiredCIScopeTests(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.repo = Path(directory.name)
        self.git("init", "--quiet", "-b", "main")
        self.git("config", "user.name", "CI tester")
        self.git("config", "user.email", "ci@example.invalid")
        for path in (*AUTHORING_GUIDES, ADR, "draft/RFC.md", "draft/ARCHITECTURE-DECISIONS.md",
                     "plan-bootstrap.md", "plan-threads.md", "plan-unlisted.md",
                     "package/functions.json",
                     "research/fixture.md", "draft/research/existing.md", ".github/workflows/ci-required.yml",
                     "tools/required_ci_scope.py", "tools/check_markdown_text.py"):
            self.write(path, "base\n")
        self.commit("base")
        self.base = self.git("rev-parse", "HEAD")
        self.git("checkout", "--quiet", "-b", "feature")

    def git(self, *args):
        return subprocess.check_output(
            ["git", *args], cwd=self.repo, stderr=subprocess.PIPE, text=True
        ).strip()

    def write(self, name, text):
        path = self.repo / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")

    def commit(self, message):
        self.git("add", "--all")
        self.git("commit", "--quiet", "--allow-empty", "-m", message)

    def merge(self):
        self.commit("feature")
        head = self.git("rev-parse", "HEAD")
        self.git("checkout", "--quiet", "main")
        self.git("merge", "--quiet", "--no-ff", "-m", "simulated PR merge", "feature")
        return head

    def assert_full(self):
        self.assertEqual(classify(self.repo, "pull_request", self.base, self.merge()), "full")

    def test_existing_markdown_edits_in_exact_merge(self):
        for path in (ADR, "draft/RFC.md", "draft/ARCHITECTURE-DECISIONS.md",
                     "plan-threads.md"):
            self.write(path, "new text\n")
        head = self.merge()
        self.assertEqual(classify(self.repo, "pull_request", self.base, head), "docs")

    def test_authoring_docs_and_new_adr_use_docs_ci(self):
        for path in (*AUTHORING_GUIDES, "draft/RFC.md",
                     "draft/ARCHITECTURE-DECISIONS.md",
                     "draft/adr/078-function-descriptions-and-caller-derivations.md"):
            self.write(path, "updated documentation\n")
        self.assertEqual(classify(self.repo, "pull_request", self.base, self.merge()), "docs")

    def test_markdown_mask_matches_any_directory(self):
        for path in ("README.md", "draft/docs/new guide.md", "research/fixture.md",
                     "research/new section/Бриф.md", ".github/PULL_REQUEST_TEMPLATE.md",
                     "package/.notes.md", "examples/workflow/summary.md"):
            self.write(path, "updated Markdown\n")
        self.assertEqual(classify(self.repo, "pull_request", self.base, self.merge()), "docs")

    def test_markdown_like_extension_does_not_match(self):
        self.write("draft/docs/topic.md.json", "{}\n")
        self.assert_full()

    def test_uppercase_extension_does_not_match_literal_mask(self):
        self.write("README.MD", "not a lowercase .md suffix\n")
        self.assert_full()

    def test_authoring_guide_symlink_requires_full_ci(self):
        path = self.repo / "draft/docs/bootstrap.md"
        path.unlink()
        path.symlink_to("server.md")
        self.assert_full()

    def test_authoring_guide_mode_change_requires_full_ci(self):
        (self.repo / "AGENTS.md").chmod(0o755)
        self.assert_full()

    def test_authoring_docs_with_code_require_full_ci(self):
        self.write("draft/docs/server.md", "updated MCP guide\n")
        self.write("draft/src/server/documentation.rs", "fn main() {}\n")
        self.assert_full()

    def test_existing_bootstrap_plan_edit_uses_docs_ci(self):
        self.write("plan-bootstrap.md", "updated bootstrap plan\n")
        self.assertEqual(classify(self.repo, "pull_request", self.base, self.merge()), "docs")

    def test_bootstrap_plan_mixed_with_rust_requires_full_ci(self):
        self.write("plan-bootstrap.md", "updated bootstrap plan\n")
        self.write("draft/src/server/bootstrap.rs", "fn main() {}\n")
        self.assert_full()

    def test_root_markdown_addition_and_edit_use_docs_ci(self):
        self.write("plan-unlisted.md", "updated plan\n")
        self.write("plan-libc.md", "new plan\n")
        self.assertEqual(classify(self.repo, "pull_request", self.base, self.merge()), "docs")

    def test_bootstrap_plan_mixed_with_workflow_requires_full_ci(self):
        self.write("plan-bootstrap.md", "updated bootstrap plan\n")
        self.write(".github/workflows/ci-required.yml", "changed\n")
        self.assert_full()

    def test_real_shallow_merge_checkout(self):
        self.write(ADR, "new text\n")
        head = self.merge()
        shallow = self.repo / ".git" / "test-shallow"
        subprocess.run(["git", "clone", "--quiet", "--depth=2", self.repo.as_uri(),
                        str(shallow)], check=True)
        self.assertEqual(classify(shallow, "pull_request", self.base, head), "docs")

    def test_mixed_package_changes(self):
        self.write(ADR, "changed")
        self.write("package/functions.json", "changed")
        self.assert_full()

    def test_research_markdown_addition_and_edit(self):
        self.write("draft/research/openssl-cve.md", "new report\n")
        self.write("draft/research/notes/section.md", "new nested report\n")
        self.write("draft/research/existing.md", "revised report\n")
        self.assertEqual(classify(self.repo, "pull_request", self.base, self.merge()), "docs")

    def test_research_markdown_mixed_with_code(self):
        self.write("draft/research/notes.md", "text")
        self.write("draft/research/fixture.py", "print(42)")
        self.assert_full()

    def test_research_markdown_symlink_is_not_a_regular_file(self):
        (self.repo / "draft/research/new.md").symlink_to("existing.md")
        self.assert_full()

    def test_executable_markdown_addition_requires_full_ci(self):
        self.write("outside/new.md", "text")
        (self.repo / "outside/new.md").chmod(0o755)
        self.assert_full()

    def test_research_markdown_rename_requires_full_ci(self):
        (self.repo / "draft/research/existing.md").rename(self.repo / "draft/research/renamed.md")
        self.assert_full()

    def test_workflow_edit_requires_full_ci(self):
        self.write(".github/workflows/ci-required.yml", "changed")
        self.assert_full()

    def test_classifier_edit_requires_full_ci(self):
        self.write("tools/required_ci_scope.py", "changed")
        self.assert_full()

    def test_markdown_checker_edit_requires_full_ci(self):
        self.write("tools/check_markdown_text.py", "changed")
        self.assert_full()

    def test_numbered_adr_addition_with_index_rfc_and_plan_edits(self):
        self.write("draft/adr/071-heavy-fiber-scheduling.md", "new proposal\n")
        for path in ("draft/ARCHITECTURE-DECISIONS.md", "draft/RFC.md", "plan-threads.md"):
            self.write(path, "updated references and plan\n")
        self.assertEqual(classify(self.repo, "pull_request", self.base, self.merge()), "docs")

    def test_non_numbered_adr_addition_uses_docs_ci(self):
        self.write("draft/adr/notes.md", "new")
        self.assertEqual(classify(self.repo, "pull_request", self.base, self.merge()), "docs")

    def test_numbered_adr_addition_with_code_requires_full_ci(self):
        self.write("draft/adr/999-mixed.md", "new")
        self.write("draft/adr/example.py", "print(42)")
        self.assert_full()

    def test_executable_numbered_adr_addition_requires_full_ci(self):
        self.write("draft/adr/999-executable.md", "new")
        (self.repo / "draft/adr/999-executable.md").chmod(0o755)
        self.assert_full()

    def test_deletion_requires_full_ci(self):
        (self.repo / ADR).unlink()
        self.assert_full()

    def test_rename_requires_full_ci(self):
        (self.repo / ADR).rename(self.repo / "draft/adr/053-replacement.md")
        self.assert_full()

    def test_symlink_requires_full_ci(self):
        (self.repo / ADR).unlink()
        (self.repo / ADR).symlink_to("../RFC.md")
        self.assert_full()

    def test_file_mode_change_requires_full_ci(self):
        self.write(ADR, "changed")
        (self.repo / ADR).chmod(0o755)
        self.assert_full()

    def test_empty_change_runs_full_ci(self):
        self.assert_full()

    def test_unrelated_merge_or_event_runs_full_ci(self):
        self.write(ADR, "changed")
        head = self.merge()
        for event, base, candidate in (
            ("push", self.base, head),
            ("workflow_dispatch", self.base, head),
            ("pull_request", head, self.base),
            ("pull_request", self.base, "f" * 40),
            ("pull_request", "", head),
        ):
            with self.subTest(event=event, base=base, head=candidate):
                self.assertEqual(classify(self.repo, event, base, candidate), "full")
        self.git("checkout", "--quiet", "--detach", head)
        self.assertEqual(classify(self.repo, "pull_request", self.base, head), "full")


if __name__ == "__main__":
    unittest.main()
