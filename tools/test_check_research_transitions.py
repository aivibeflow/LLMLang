"""Exercise real before/after Git trees, including a PR whose base predates the registry."""

import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

GUIDE = "research/research-management/registry/tests.json"
RT = "research/language-design/RT-01/"
REPORT = RT + "RT-01-RESULT.md"
CHECKER = "tools/check_research_transitions.py"
DSPY = "dspy-instruction-optimization"


class TransitionTests(unittest.TestCase):
    def write(self, name, text):
        file = self.root / name
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(text, encoding="utf-8")

    def git(self, *args):
        return subprocess.check_output(["git", *args], cwd=self.root, env=self.env, text=True).strip()

    def commit(self):
        self.git("add", ".")
        self.git("commit", "-qm", "Fixture")
        return self.git("rev-parse", "HEAD")

    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.env = {key: value for key, value in os.environ.items() if not key.startswith("GIT_")}
        self.env.update(GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL=os.devnull,
                        GIT_AUTHOR_NAME="Test", GIT_COMMITTER_NAME="Test",
                        GIT_AUTHOR_EMAIL="t@example.org", GIT_COMMITTER_EMAIL="t@example.org")
        self.git("init", "-q")
        self.write("PLAN.md", "Before the registry\n")
        self.base = self.commit()
        (self.root / "tools").mkdir()
        for src in [CHECKER, "tools/check_research_registry.py"]:
            shutil.copyfile(Path(__file__).with_name(Path(src).name), self.root / src)
        self.study = {
            "id": DSPY, "goal": "Assess generalization to held-out tasks.",
            "status": "partial", "reports": {"r1": REPORT},
            "criteria": [
                {"id": "c1", "test": "Exercise scripted controls.", "status": "met", "evidence": ["r1"]},
                {"id": "c2", "test": "Compare matched unseen tasks.", "status": "open", "evidence": ["r1"]},
            ],
        }
        self.write(REPORT, "# Results\n\nInitial pilot.\n")
        self.register()
        self.write(RT + "protocol.json", '{"control":"repeat"}')
        self.prior = self.commit()
        self.write(RT + "selection.json", '{"selected":"first"}')
        self.freeze = self.commit()
        self.item = {
            "study": DSPY, "criterion": "c2",
            "protocol": {"commit": self.prior, "path": RT + "protocol.json"},
            "selection": {"commit": self.freeze, "path": RT + "selection.json"},
            "observations": [RT + "raw.json"], "independent_check": RT + "audit.py",
            "outcome": "Neither arm succeeded.", "limitations": "Only five tasks were tested.",
            "paired_analysis": "Five matched pairs were tied.", "controls": "All reference edits fit.",
            "cost": "One hundred model tokens across both arms.",
        }
        self.write(RT + "raw.json", '{"accepted":[false,false]}')
        self.write(RT + "audit.py", "assert not any([False, False])\n")

    def register(self):
        state = "x" if self.study["status"] == "completed" else " "
        self.write(GUIDE, json.dumps({"version": 1, "studies": [self.study]}))
        self.write("PLAN.md", f"- [{state}] Compare profiles. [Study `{DSPY}`]({GUIDE})\n")

    def close(self, report=True):
        self.study["status"] = "completed"
        for criterion in self.study["criteria"]:
            criterion["status"] = "met"
        self.register()
        if report:
            self.write(REPORT, "# Results\n\n```research-verdict\n" + json.dumps(self.item) + "\n```\n")
        self.commit()

    def check(self, expected=None, previous="", base=None):
        run = subprocess.run([sys.executable, "-B", CHECKER, "--base", base or self.base,
                              "--previous", previous], cwd=self.root, text=True, capture_output=True, env=self.env)
        if expected:
            self.assertNotEqual(run.returncode, 0)
            self.assertIn(expected, run.stderr)
        else:
            self.assertEqual(run.returncode, 0, run.stderr)

    def test_partial_updates_can_accumulate_without_verdict(self):
        self.write(REPORT, "# Results\n\nPilot and observations from the second task.\n")
        self.commit()
        self.check(previous=self.freeze)

    def test_negative_result_can_complete_the_test(self):
        self.close()
        self.check()
        self.check(previous=self.freeze, base=self.prior)

    def test_removing_open_criterion_on_initial_pr(self):
        self.study["criteria"].pop()
        self.close(False)
        self.check("lost criteria")

    def test_renaming_test_without_changing_its_id(self):
        self.study["criteria"][1]["test"] = "Compare a scripted pilot."
        self.register()
        self.commit()
        self.check("retain original test")

    def test_relabeling_pilot_as_completed(self):
        self.close(False)
        self.check("need one research-verdict")

    def merge_advanced_base(self):
        self.close()
        advanced = self.git("rev-parse", "HEAD")
        self.git("checkout", "-qb", "draft", self.prior)
        self.write("draft.txt", "Unrelated implementation")
        draft = self.commit()
        self.git("checkout", "-q", "--detach", advanced)
        self.git("merge", "--no-ff", "-qm", "Preview", draft)
        return advanced

    def test_unchanged_base_verdict_can_postdate_previous_draft(self):
        advanced = self.merge_advanced_base()
        self.check(base=advanced, previous=self.prior)

    def test_lagging_event_base_needs_exact_github_merge_and_retains_inputs(self):
        self.merge_advanced_base()
        self.env.update(GITHUB_EVENT_NAME="pull_request", GITHUB_REF="refs/pull/123/merge",
                        GITHUB_SHA=self.prior)
        self.check("publish the protocol and selection", base=self.prior, previous=self.prior)
        self.env.update(GITHUB_SHA=self.git("rev-parse", "HEAD"))
        self.check(base=self.prior, previous=self.prior)
        self.write(RT + "raw.json", '{"accepted":[true,true]}')
        self.check("reopen before changing", base=self.prior, previous=self.prior)

    def test_changed_inherited_observations_still_require_reopening(self):
        advanced = self.merge_advanced_base()
        self.write(RT + "raw.json", '{"accepted":[true,true]}')
        self.check("reopen before changing", base=advanced, previous=self.prior)

    def test_draft_verdict_still_requires_previously_published_selection(self):
        self.git("checkout", "-qb", "base", self.prior)
        self.write("base.txt", "Unrelated change")
        advanced = self.commit()
        self.git("checkout", "-qb", "draft", self.freeze)
        self.write(RT + "raw.json", '{"accepted":[false,false]}')
        self.write(RT + "audit.py", "assert not any([False, False])\n")
        self.close()
        self.git("checkout", "-q", "--detach", advanced)
        self.git("merge", "--no-ff", "-qm", "Preview", "draft")
        self.check("publish the protocol and selection", base=advanced, previous=self.prior)

    def test_unavailable_protocol(self):
        self.item["protocol"]["commit"] = "a" * 40
        self.close()
        self.check("merge-base")

    def test_modified_protocol(self):
        self.write(RT + "protocol.json", '{"control":"different"}')
        self.close()
        self.check("changed after publication")

    def test_missing_development_freeze(self):
        del self.item["selection"]
        self.close()
        self.check("need commit and path")

    def test_answers_in_selection_commit(self):
        self.item["observations"] = [RT + "early.json"]
        self.write(RT + "early.json", '{"success":false}')
        self.item["selection"]["commit"] = self.commit()
        self.close()
        self.check("must precede")

    def test_self_check_and_missing_pairs(self):
        self.item["independent_check"] = self.item["observations"][0]
        self.close()
        self.check("distinct evidence files")
        del self.item["paired_analysis"]
        self.close()
        self.check("missing paired_analysis")

    def test_cannot_use_template_or_parent_directory(self):
        for path in ["research/templates/REPORT-TEMPLATE.md", "research/../PLAN.md"]:
            self.item["independent_check"] = path
            self.close()
            self.check("invalid research artifact")

    def test_previous_head_catches_new_criteria_during_bootstrap(self):
        self.study["criteria"].append({"id": "c3", "test": "Repeat on a fresh profile.",
                                      "status": "open", "evidence": []})
        self.register()
        previous = self.commit()
        self.study["criteria"].pop()
        self.register()
        self.commit()
        self.check("lost criteria", previous=previous)

    def test_combined_publication_of_selection_and_results(self):
        self.close()
        self.check("publish the protocol and selection", previous=self.prior)

    def test_same_bytes_under_different_names(self):
        self.write(RT + "audit.py", (self.root / (RT + "raw.json")).read_text())
        self.close()
        self.check("distinct evidence files")

    def test_cannot_drop_partial_evidence(self):
        self.study["criteria"][1]["evidence"] = []
        self.register()
        self.commit()
        self.check("lost supporting reports")

    def test_cannot_replace_the_original_goal(self):
        self.study["goal"] = "Report the pilot only."
        self.register()
        self.commit()
        self.check("retain the original goal")

    def test_later_pr_cannot_remove_the_verdict(self):
        self.close()
        baseline = self.git("rev-parse", "HEAD")
        self.write(REPORT, "# Results\n\nStill completed.\n")
        self.commit()
        self.check("reopen before changing", base=baseline)

    def test_later_pr_must_reopen_before_replacing_the_measurements(self):
        self.close()
        baseline = self.git("rev-parse", "HEAD")
        self.write(RT + "raw.json", '{"accepted":[true,true]}')
        self.commit()
        self.check("reopen before changing", base=baseline)
        self.study["status"] = "partial"
        self.study["criteria"][1]["status"] = "open"
        self.register()
        self.commit()
        self.check(base=baseline)

    def history_replay(self, alter=None):
        """Rebase a real registered publication on a policy-only main advance."""
        self.close()
        old_tip = self.git("rev-parse", "HEAD")
        old = self.git("rev-list", "--reverse", f"{self.base}..{old_tip}").splitlines()
        ref = "refs/remotes/origin/research/evidence-pr-42-original"
        self.git("update-ref", ref, old_tip)
        self.git("checkout", "--detach", self.base)
        self.write("AGENTS.md", "New general-mechanism policy.\n")
        new_base = self.commit()
        for rev in old:
            self.git("cherry-pick", rev)
        if alter:
            self.write(RT + "raw.json", '{"accepted":[true,true]}')
            self.git("add", ".")
            self.git("commit", "--amend", "--no-edit")
        new_tip = self.git("rev-parse", "HEAD")
        manifest = {"version": 1, "replays": [{"source_base": self.base,
            "source_tip": old_tip, "replay_base": new_base, "replay_tip": new_tip,
            "archive_ref": ref}]}
        self.write("research/research-management/history-replays.json", json.dumps(manifest))
        self.commit()
        return new_base, ref, manifest

    def test_history_replay_preserves_original_protocol_and_observations(self):
        new_base, _, _ = self.history_replay()
        self.check(base=new_base)

    def test_history_replay_rejects_changed_nonpolicy_tree(self):
        new_base, _, _ = self.history_replay(alter=True)
        self.check("changed non-policy tree content", base=new_base)

    def test_history_replay_rejects_missing_retention_ref(self):
        new_base, ref, _ = self.history_replay()
        self.git("update-ref", "-d", ref)
        self.check("rev-parse", base=new_base)

    def test_history_replay_rejects_missing_commit(self):
        new_base, _, manifest = self.history_replay()
        manifest["replays"][0]["replay_tip"] = self.git("rev-parse", "HEAD~2")
        self.write("research/research-management/history-replays.json", json.dumps(manifest))
        self.commit()
        self.check("every original commit in order", base=new_base)

    def test_history_replay_rejects_changed_observations_after_replay(self):
        new_base, _, _ = self.history_replay()
        self.write(RT + "raw.json", '{"accepted":[true,true]}')
        self.commit()
        self.check("historical observation content changed", base=new_base)

    def test_archived_plan_replay(self):
        self.write("research/research-management/planning-and-synthesis/PLAN-CONTINUATION-02/a.json", "{}")
        self.check("remove plan archives")
