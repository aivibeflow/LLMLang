from copy import deepcopy
import hashlib
import json
import unittest

import check_unified_acceptance as audit


class AcceptanceTests(unittest.TestCase):
    def test_linux_rust_shards_are_both_required(self):
        def legs(matrix, fail_fast="false"):
            return audit.actions.matrix_legs("llmlang-linux-syscalls / rust",
                                             {"matrix": matrix, "fail-fast": fail_fast})

        matrix = {"suite": ["general", "callbacks"]}
        self.assertEqual(legs(matrix), ["general", "callbacks"])
        for bad in ({"suite": ["general"]}, {"suite": ["callbacks"]}, {"suite": ["general", "other"]},
                    {"group": matrix["suite"]}, dict(matrix, exclude=[{"suite": "callbacks"}])):
            with self.assertRaisesRegex(ValueError, "Linux Rust shards"):
                legs(bad)
        with self.assertRaisesRegex(ValueError, "Linux Rust shards"):
            legs(matrix, "true")

    def test_exact_candidate(self):
        head = audit.git("rev-parse", "HEAD").decode().strip()
        audit.pin(head)
        for other in ("HEAD", head[:12], head.upper()):
            with self.assertRaises(ValueError):
                audit.pin(other)
        with self.assertRaisesRegex(ValueError, "differs from HEAD"):
            audit.current("0" * 40)

    def test_checklist_includes_open_dependencies_and_boundaries(self):
        plan = (audit.ROOT / "plan-adr.md").read_text()
        profile = (audit.ROOT / audit.PROFILE).read_text()
        items = audit.checklist(plan, profile)
        self.assertEqual(len(items), 18)
        self.assertIn("O-6", items["AG-8"]["boundaries"])
        self.assertIn("U150", items["U147"]["dependencies"])
        self.assertIn("U139", items["U147"]["outstanding"])
        with self.assertRaisesRegex(ValueError, "adoption gates"):
            audit.checklist(plan, profile.replace("| AG-2 |", "| AG-1 |"))
        with self.assertRaisesRegex(ValueError, "boundaries"):
            audit.checklist(plan, profile.replace("| O-6 |", "| O-4 |"))

    def test_guard_or_artifact_drift(self):
        code = (audit.ROOT / audit.SERVER / "lib.rs").read_text()
        for line in audit.source_checks(code).values():
            lines = code.splitlines()
            del lines[line - 1]
            with self.assertRaisesRegex(ValueError, "missing profile check"):
                audit.source_checks("\n".join(lines))
        with self.assertRaisesRegex(ValueError, "call delegation"):
            audit.source_checks(code.replace("self.call_inner(tool, args)", "Ok(Value::Null)"))
        for call in ("self.build_selected(args, key, program, false)",
                     "self.issuer_build(&key, program)?",
                     "self.build_selected(build, catalog_key(program)?, program, true)?"):
            with self.assertRaisesRegex(ValueError, "build delegation"):
                audit.source_checks(code.replace(call, "Ok(Value::Null)"))
        with self.assertRaisesRegex(ValueError, "missing profile check in build_selected"):
            audit.source_checks(code.replace("require_profile(program.unified,", "require_profile(false,"))
        with self.assertRaisesRegex(ValueError, "recovery admission order"):
            audit.source_checks(code.replace("current.check_retained_functions(program)?", ""))
        with self.assertRaisesRegex(ValueError, "artifact status"):
            audit.source_checks(code.replace('"verification_status": "unchecked"', '"verification_status": "checked"'))

    def test_full_ci_only_for_exact_merge(self):
        pins = dict(candidate="1" * 40, main="2" * 40, pr_head="3" * 40)
        parents = [pins["main"], pins["pr_head"]]
        needs = {name: "success" for name in audit.REQUIRED_SUITES | {"scope"}}
        data = dict(pins, repository="aivibeflow/LLMLang", workflow=str(audit.WORKFLOW), pr=1069,
                    event="pull_request", mode="full", conclusion="success", run_id=1, run_attempt=1, needs=needs)
        raw = json.dumps(data).encode()

        def check(payload=raw, ancestry=parents, contains=True):
            return audit.ci_capture(payload, hashlib.sha256(payload).hexdigest(), pins, ancestry, contains)

        self.assertIn("requires", check()["provenance"])
        for mutation in (dict(mode="docs"), dict(candidate=pins["pr_head"]), dict(run_attempt=True),
                         dict(needs={}), dict(needs=dict(needs, scope="skipped")), dict(needs=dict(needs, extra="success"))):
            with self.assertRaises(ValueError):
                check(json.dumps(dict(data, **mutation)).encode())
        with self.assertRaises(ValueError):
            check(ancestry=parents[::-1])
        with self.assertRaises(ValueError):
            check(contains=False)
        with self.assertRaises(ValueError):
            check(b'{"pr":1069,' + raw[1:])
        with self.assertRaises(ValueError):
            audit.ci_capture(raw, "0" * 64, pins, parents, True)

    def test_actions_scope_parent_team_and_job_substitution(self):
        pins = dict(candidate="1" * 40, main="2" * 40, pr_head="3" * 40)
        repo = {"id": 77, "full_name": audit.actions.REPO}
        pr = dict(number=1069, base=dict(repo={"id": 77}, ref="main", sha=pins["main"]),
                  head=dict(repo={"id": 77}, ref=audit.actions.HEAD, sha=pins["pr_head"]))
        run = dict(id=123, run_attempt=2, name="Required CI", path=str(audit.WORKFLOW),
                   head_branch=audit.actions.HEAD, head_sha=pins["pr_head"], repository=repo,
                   head_repository=dict(repo), event="pull_request", pull_requests=[pr],
                   status="completed", conclusion="success")
        expected = {"scope": "success", "ci-required": "success",
                    "llmlang-server / build": "skipped", "llmlang-server / verification (abi)": "success"}
        expected.update({suite + " / test": "success" for suite in audit.REQUIRED_SUITES - {"llmlang-server"}})
        jobs = [dict(id=i, name=k, conclusion=v, run_id=123, run_attempt=2,
                     head_sha=pins["pr_head"], status="completed") for i, (k, v) in enumerate(expected.items(), 1)]
        logs = {"1": ("[command]/usr/bin/git log -1 --format=%H\n" + pins["candidate"] +
                      "\n  BASE: " + pins["main"] + "\n  HEAD_SHA: " + pins["pr_head"]),
                "2": "  CI_MODE: full\nRequired CI passed in full mode."}
        raw = dict(schema=audit.actions.SCHEMA, run=run, jobs=dict(total_count=len(jobs), jobs=jobs), logs=logs)
        self.assertEqual(audit.actions.normalize(raw, pins, expected)["candidate"], pins["candidate"])
        for path, value in [
                (("run", "head_repository", "id"), 88),
                (("run", "pull_requests", 0, "base", "sha"), pins["pr_head"]),
                (("run", "pull_requests", 0, "number"), 1070),
                (("run", "head_branch"), "fork"), (("run", "event"), "push"),
                (("jobs", "total_count"), 5), (("jobs", "jobs", 3, "id"), 1),
                (("jobs", "jobs", 2, "conclusion"), "success"),
                (("jobs", "jobs", 3, "conclusion"), "skipped"),
                (("jobs", "jobs", 0, "run_attempt"), 1), (("jobs", "jobs", 1, "run_id"), 999),
                (("logs", "1"), logs["1"].replace(pins["candidate"], pins["pr_head"])),
                (("logs", "2"), logs["2"].replace("full", "docs"))]:
            changed = deepcopy(raw)
            target = changed
            for part in path[:-1]:
                target = target[part]
            target[path[-1]] = value
            with self.subTest(path=path), self.assertRaises(ValueError):
                audit.actions.normalize(changed, pins, expected)

    def test_roster_import_cycle_and_unbound_evidence(self):
        source = {"provider": {}, "consumer": {}, "other": {}}

        def attach(src, active):
            for name in src:
                src[name]["current"] = active.get(name)

        data = dict(schema="llmlang-current-linux-publication-roster/v1", target=dict(arch="x86_64", os="linux"),
                    packages=deepcopy(source))
        attach(data["packages"], {"provider": dict(version_hash="1"*64, imports={}, rows={}),
                                  "consumer": dict(version_hash="2"*64, imports={"provider:native_package": "1"*64},
                                                   rows={})})
        result = audit.roster_summary(data, deepcopy(source), attach)
        self.assertEqual(result["missing"], ["other"])
        self.assertIn("unbound", result["provenance"])
        provider = data["packages"]["provider"]["current"]
        provider["imports"]["consumer:native_package"] = "3"*64
        with self.assertRaisesRegex(ValueError, "wrong roster import"):
            audit.roster_summary(data, deepcopy(source), attach)
        provider["imports"]["consumer:native_package"] = "2"*64
        with self.assertRaisesRegex(ValueError, "cycle"):
            audit.roster_summary(data, deepcopy(source), attach)


if __name__ == "__main__":
    unittest.main()
