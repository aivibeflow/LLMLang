"""Offline controls for the optional X64 jobs and historical T41 replay."""

from copy import deepcopy
from hashlib import sha256
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest

ROOT = Path(__file__).resolve().parents[1]
T41 = ROOT / "research/language-design/RT-01/T41-HOSTED-REPLAY-01"
VERIFY = runpy.run_path(str(T41 / "verify_hosted.py"))
RT = ROOT / "research/runtime-and-systems/RT-38"
EXEC = RT / "X64-EXECSPEC-COLD-INPUT-01"
SMOKE = RT / "X64-ISABELLE-HOSTED-SMOKE-01"
ASPEC = RT / "X64-ASPEC-HOSTED-01"


class HostedResearchTests(unittest.TestCase):
    def setUp(self):
        work = TemporaryDirectory()
        self.addCleanup(work.cleanup)
        self.root = Path(work.name)
        self.env = {key: value for key, value in os.environ.items() if not key.startswith("GIT_")}
        self.env.update(GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_NOSYSTEM="1",
                        GIT_AUTHOR_NAME="Fixture", GIT_COMMITTER_NAME="Fixture",
                        GIT_AUTHOR_EMAIL="test@example.invalid", GIT_COMMITTER_EMAIL="test@example.invalid")

    def test_t41_registered_api_chain(self):
        expected = json.loads((T41 / "hosted-verification.json").read_bytes())
        self.assertEqual(VERIFY["verify_archive"](), expected)
        source = json.loads((T41 / "hosted.json").read_bytes())
        api = (T41 / "associations.json").read_bytes()
        for change in ("revision", "proof", "job", "artifact", "workflow", "skipped"):
            with self.subTest(change=change), self.assertRaises(ValueError):
                data = deepcopy(source)
                job = data["jobs"][0]
                if change == "revision":
                    data["run"]["headSha"] = data["merge_checkout"]["parents"][1] = "0" * 40
                elif change == "proof":
                    del job["steps"][4]
                elif change == "job":
                    job["databaseId"] += 1
                elif change == "artifact":
                    data["artifact"]["id"] += 1
                elif change == "workflow":
                    data["run"]["workflowName"] = "Other"
                else:
                    job["steps"][4]["conclusion"] = "skipped"
                VERIFY["check_associations"](data, api)
        with self.assertRaises(ValueError):
            VERIFY["check_associations"](source, api + b" ")

    def test_t41_input_verification_needs_no_git_history(self):
        # Isolate the interpreter's local imports from the test runner.
        script = VERIFY["INPUT"] / "check.py"
        code = ("import check,sys; from pathlib import Path; "
                "check.read_pinned(Path(sys.argv[1]), sys.argv[2])")
        relative = "research/language-design/RT-01/T41-CHECKED-ARRAY-SUM-01/sum.body.json"
        path = self.root / relative
        path.parent.mkdir(parents=True)
        for suffix in (b"", b" "):
            path.write_bytes((ROOT / relative).read_bytes() + suffix)
            result = subprocess.run([sys.executable, "-B", "-c", code, self.root, relative],
                                    cwd=script.parent, capture_output=True, text=True)
            if suffix:
                self.assertNotEqual(result.returncode, 0)
                self.assertIn("T41 input digest mismatch", result.stderr)
            else:
                self.assertEqual(result.returncode, 0, result.stderr)

    def test_one_exact_heap_and_successful_hash_required(self):
        for target in ("ExecSpec", "ASpec"):
            with self.subTest(target=target):
                root = self.root / target
                path = root / "platform" / target
                path.parent.mkdir(parents=True)
                cmd = ["bash", EXEC / "heap-receipt.sh", root, target]

                def reject(env=None):
                    result = subprocess.run(cmd, capture_output=True, env=env)
                    self.assertNotEqual(result.returncode, 0)
                    self.assertFalse(result.stdout)

                reject()
                path.touch()
                reject()
                path.write_bytes(b"payload")
                self.assertEqual(subprocess.check_output(cmd, text=True),
                                 f"{sha256(b'payload').hexdigest()}  {path}\n")
                other = root / "other" / target
                other.parent.mkdir()
                other.write_bytes(b"duplicate")
                reject()
                other.unlink()
                checker = root / "sha256sum"
                for body in ("exit 7", "echo malformed"):
                    checker.write_text(f"#!/bin/sh\n{body}\n")
                    checker.chmod(0o700)
                    reject(self.env | {"PATH": f"{root}:{self.env['PATH']}"})

    def git(self, *args):
        return subprocess.check_output(["git", *args], cwd=self.root, env=self.env, text=True).strip()

    def test_merge_skips_inherited_markers_and_refuses_new_requests(self):
        self.git("init", "-q")
        guards = [
            (EXEC, [sys.executable, "-B", EXEC / "require-request.py"], []),
            (ASPEC, [sys.executable, "-B", EXEC / "require-request.py"], ["ASpec"]),
            (SMOKE, ["bash", SMOKE / "require-pr-request.sh"], []),
        ]

        def state(label, *parents):
            tree = self.git("write-tree")
            args = [part for parent in parents for part in ("-p", parent)]
            head = self.git("commit-tree", tree, *args, "-m", label)
            self.git("update-ref", "HEAD", head)
            return head

        def set_markers(number):
            for directory, _, _ in guards:
                marker = directory.relative_to(ROOT) / "pr-1090.request"
                path = self.root / marker
                path.parent.mkdir(parents=True, exist_ok=True)
                name = directory.name.replace("EXECSPEC-COLD-INPUT", "EXECSPEC-HOSTED")
                path.write_text(f"{name} REQUEST {number}\n")
                self.git("update-index", "--add", str(marker))

        def check(head, expected):
            for directory, command, suffix in guards:
                with self.subTest(guard=directory.name, head=head):
                    result = subprocess.run([*command, head, *suffix], cwd=self.root, env=self.env,
                                            capture_output=True, text=True)
                    if expected is None:
                        self.assertNotEqual(result.returncode, 0)
                        self.assertFalse(result.stdout)
                    else:
                        self.assertEqual(result.returncode, 0, result.stderr)
                        self.assertEqual(result.stdout, expected + "\n")

        root = state("base")
        other = state("other", root)
        set_markers("001")
        added = state("explicit", root)
        check(added, "true")
        check(state("ordinary update", added), "false")
        check(state("inherited", other, added), "false")
        set_markers("002")
        check(state("new in merge", other, added), None)


if __name__ == "__main__":
    unittest.main()
