from copy import deepcopy
import hashlib
import json
import unittest

import check_unified_acceptance as audit


class AcceptanceTests(unittest.TestCase):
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
