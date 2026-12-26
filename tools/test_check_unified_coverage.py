import unittest

from check_unified_coverage import account, bootstrap_gaps


class CoverageTests(unittest.TestCase):
    def setUp(self):
        self.body = ("p", {"implHash": "a", "canonicalBody": "{ return 1; }"})
        self.row = {"package": "p", "impl_hash": "a", "status": "EQUIVALENT", "reason": ""}
        self.match = dict(self.row, body_hash="ad" * 32)

    def test_exact_body_coverage(self):
        _, gaps = account([self.body], [self.match])
        self.assertFalse(gaps)
        for status in ("NOT_REPRESENTABLE", "UNSUPPORTED_BY_OLD_FRONTEND"):
            _, gaps = account([self.body], [dict(self.row, status=status, reason="unsupported")])
            self.assertEqual(gaps, {"p": 1})

    def test_only_declarations_can_skip_hash_comparison(self):
        declaration = dict(self.row, status="DECLARATION", reason="ABI")
        with self.assertRaisesRegex(ValueError, "declaration/body"):
            account([self.body], [declaration])
        foreign = ("p", {"implHash": "a", "canonicalBody": {"foreign": {}}})
        self.assertFalse(account([foreign], [declaration])[1])
        with self.assertRaisesRegex(ValueError, "declaration/body"):
            account([foreign], [self.match])

    def test_missing_duplicate_unexplained_or_unknown_status_fails(self):
        for rows in ([], [self.match, self.match], [dict(self.row, status="NOT_REPRESENTABLE")],
                     [dict(self.row, status="NATIVE_ROW", reason="ran")]):
            with self.assertRaises(ValueError):
                account([self.body], rows)

    def test_only_a_matched_body_hash_can_support_equivalence(self):
        candidate = {"body_hash": "bc" * 32}
        for row in [self.row, dict(self.row, body_hash="bad"),
                    dict(self.row, callable_probe=candidate),
                    dict(self.match, status="NOT_REPRESENTABLE", reason="missing")]:
            with self.assertRaisesRegex(ValueError, "matched BodyHash"):
                account([self.body], [row])

    def test_bootstrap_diagnostic_counts_and_one_sided_hashes_do_not_close_gaps(self):
        package = "packages/bootstrap_demo"
        rows = [dict(self.row, package=package, impl_hash=key, status="NOT_REPRESENTABLE", reason="missing")
                for key in "abc"]
        for i, row in enumerate(rows[:2], 1):
            row["callable_probe"] = {"diagnostic": f"callable body line {i}, column 5: unknown operand"}
        rows[2].update(status="UNSUPPORTED_BY_OLD_FRONTEND", callable_probe={"body_hash": "ad" * 32})
        functions = [(package, dict(self.body[1], implHash=key)) for key in "abc"]
        self.assertEqual(account(functions, rows)[1], {package: 3})
        report = bootstrap_gaps(rows)
        self.assertEqual(report["first_diagnostics"], {"unknown operand": 2})
        self.assertEqual(report["candidate_only"], [
            {"package": package, "impl_hash": "c", "body_hash": "ad" * 32},
        ])

    def test_incomplete_or_misplaced_bootstrap_evidence_is_rejected(self):
        gap = dict(self.row, package="packages/bootstrap_demo", status="NOT_REPRESENTABLE", reason="missing")
        for bad in [gap, dict(self.row, callable_probe={"diagnostic": "unexpected"}),
                    dict(gap, callable_probe={"body_hash": "bad"}),
                    dict(gap, callable_probe={"diagnostic": ""}),
                    dict(gap, callable_probe={"diagnostic": "callable body line 1, column 2:  "}),
                    dict(gap, callable_probe={"diagnostic": "missing", "body_hash": "ad" * 32})]:
            with self.assertRaisesRegex(ValueError, "bootstrap probe"):
                bootstrap_gaps([bad])


class CatalogTests(unittest.TestCase):
    def test_historical_framing_refusals_are_separate_from_current_bodies(self):
        from collections import Counter
        import json
        from check_unified_coverage import ROOT, SNAPSHOT, framing_replacements

        rows = json.loads(SNAPSHOT.read_bytes())["rows"]
        self.assertEqual(Counter(r["status"] for r in rows),
                         {"EQUIVALENT": 679, "NOT_REPRESENTABLE": 5, "DECLARATION": 10})
        self.assertEqual(framing_replacements(ROOT / "draft", rows),
                         {"retired": 55, "current": 55, "corrected_refusals": 5})

    def test_live_selections_include_unbound_and_alternate_inputs(self):
        from check_unified_coverage import ROOT, catalog_inventory

        result = catalog_inventory(ROOT / "draft")
        self.assertEqual((result["roots"], result["bound"], result["private"], result["unified"]),
                         (57, 580, 19, 628))
        self.assertEqual((result["labeled"], result["unified_selections"], result["retired"]),
                         (602, 40, 92))
        self.assertEqual((result["bodies"], result["distinct_bodies"]), (618, 351))
        self.assertEqual((result["declarations"], result["distinct_declarations"]), (10, 10))
        self.assertEqual(result["darwin"], dict(declarations=10, portable=21, refused=11))
        self.assertEqual(result["libm"], dict(stored=121, hardware=13))
        self.assertEqual(result["core"], dict(stored=66, selected=61))
        self.assertEqual(result["compiler_replaced"], 33)
        self.assertEqual(result["stdio_replaced"], 4)
        self.assertEqual({name: [pin[:8] for pin in pins] for name, pins in result["detached"].items()},
                         {"packages/syscalls": ["20e8194f", "b3922bab", "ce9b2060"]})

    def test_reject_darwin_authority_or_linux_import_drift(self):
        from pathlib import Path
        from unittest.mock import patch
        import json
        from check_unified_coverage import ROOT, catalog_inventory

        base = ROOT / "draft"
        original = Path.read_bytes
        path = base / "build/server/tests/fixtures/darwin_publication.json"
        bad = json.loads(original(path))["stdlib"]["layouts"]
        bad["stdlib.TransferError"]["geometry"]["field_offsets"][1] = 4
        for name, key, value, error in (
                ("local_lemmas", "sources", {}, "local proof scope differs"),
                ("local_lemmas", "linux", "VERIFIED", "local proof scope differs"),
                ("local_lemmas", "mutations", {}, "local proof scope differs"),
                ("stdlib", "layouts", bad, "layout identity differs"),
                ("darwin_io", "verification", "VERIFIED", "changed authority"),
                ("stdlib", "profile", {"abi": "linux-x86_64-sysv", "version": 1}, "layout scope differs"),
                ("stdlib", "layouts", {}, "layout scope differs"),
                ("stdlib", "imports", {"darwin_io:native_package": "00" * 32}, "portable stdlib closure")):
            report = json.loads(original(path))
            report[name][key] = value
            with patch.object(Path, "read_bytes", lambda p: json.dumps(report).encode() if p == path else original(p)):
                with self.assertRaisesRegex(ValueError, error):
                    catalog_inventory(base)

    def test_darwin_file_refusal_cannot_be_promoted_or_rebound(self):
        from pathlib import Path
        from unittest.mock import patch
        import json
        from check_unified_coverage import ROOT, catalog_inventory

        base = ROOT / "draft"
        original = Path.read_bytes
        path = base / "build/server/tests/fixtures/darwin_publication.json"
        for role, key, value in (("dispose", "providers", {}), ("read_exact", "status", "VERIFIED"),
                                 ("open", "requirements", []), ("write", "source_digest", "")):
            report = json.loads(original(path))
            report["refusals"]["candidates"][role][key] = value
            with patch.object(Path, "read_bytes", lambda p: json.dumps(report).encode() if p == path else original(p)):
                with self.assertRaisesRegex(ValueError, f"Darwin File {role} proof request differs"):
                    catalog_inventory(base)

    def test_reject_libm_deadline_and_replaced_pin(self):
        from pathlib import Path
        from unittest.mock import patch
        import json
        from check_unified_coverage import ROOT, catalog_inventory

        base = ROOT / "draft"
        original = Path.read_bytes
        path = base / "reports/implementation-080-composed.json"
        for key in ("status", "pins"):
            report = json.loads(original(path))
            numbers = report["numerical"]
            if key == "pins":
                numbers[key][next(iter(numbers[key]))] = "00" * 32
            else:
                numbers[key] = "UNKNOWN"
            with patch.object(Path, "read_bytes", lambda p: json.dumps(report).encode() if p == path else original(p)):
                with self.assertRaisesRegex(ValueError, "libm evidence differs"):
                    catalog_inventory(base)

    def test_reject_stale_stdio_import_and_same_count_debug_drift(self):
        from pathlib import Path
        from unittest.mock import patch
        from check_unified_coverage import ROOT, catalog_inventory

        base = ROOT / "draft"
        original = Path.read_bytes
        for table, before, after, message in (
            ("manifest", b'"dependencies":{', b'"dependencies":{"bootstrap_scalar_stdio":"1",', "stale V15"),
            ("functions", b'"arch":""', b'"arch":"x86_64"', "row digests differ"),
        ):
            path = base / "packages/stdlib" / (table + ".json")
            changed = original(path).replace(before, after, 1)
            self.assertNotEqual(changed, original(path))
            with patch.object(Path, "read_bytes", lambda p: changed if p == path else original(p)):
                with self.assertRaisesRegex(ValueError, message):
                    catalog_inventory(base)

    def test_reject_changed_compiler_evidence_with_same_length(self):
        from pathlib import Path
        from unittest.mock import patch
        from check_unified_coverage import ROOT, catalog_inventory

        base = ROOT / "draft"
        original = Path.read_bytes
        path = base / "packages/bootstrap_rust_compiller/verification_runs.dump"
        raw = original(path)
        changed = raw[:-1] + bytes([raw[-1] ^ 1])
        with patch.object(Path, "read_bytes", lambda p: changed if p == path else original(p)):
            with self.assertRaisesRegex(ValueError, "changed compiler verification_runs dump"):
                catalog_inventory(base)

    def test_reject_retired_framing_binding_in_current_selection(self):
        from pathlib import Path
        from unittest.mock import patch
        from check_unified_coverage import ROOT, catalog_inventory

        base = ROOT / "draft"
        binding = Path("bootstrap_spg_framing/bindings.dump")
        archived = (base / "build/server/tests/fixtures" / binding).read_bytes()
        live = base / "packages" / binding
        original = Path.read_bytes
        with patch.object(Path, "read_bytes", lambda p: archived if p == live else original(p)):
            with self.assertRaisesRegex(ValueError, "bootstrap_spg_framing: retired implementation pin in bindings"):
                catalog_inventory(base)

    def test_retired_framing_pin_in_live_selection(self):
        import json
        from pathlib import Path
        from unittest.mock import patch
        from check_unified_coverage import ROOT, catalog_inventory

        base = ROOT / "draft"
        path = base / "build/server/tests/fixtures/bootstrap_spg_framing/functions.json"
        original = Path.read_bytes
        roster = json.loads(original(path))
        # Put a live implementation on the framing retirement list only.
        # Both the 37 earlier exclusions and the 92-row total still match.
        receipt = json.loads(original(base / "build/server/tests/fixtures/stdio_proofs.json"))
        roster[0]["implHash"] = receipt["stdin"]["implementation"]
        changed = json.dumps(roster).encode()
        with patch.object(Path, "read_bytes", lambda p: changed if p == path else original(p)):
            with self.assertRaisesRegex(ValueError, "retired implementation pin"):
                catalog_inventory(base)

    def test_descriptor_compiler_requires_the_exact_projector(self):
        from pathlib import Path
        from unittest.mock import patch
        from check_unified_coverage import ROOT, catalog_inventory

        base = ROOT / "draft"
        path = base / "packages/profiles/linux-descriptor-bootstrap/bootstrap_rust_compiller/functions.dump"
        original = Path.read_bytes
        raw = original(path)
        changed = raw[:-1] + bytes([raw[-1] ^ 1])
        with patch.object(Path, "read_bytes", lambda p: changed if p == path else original(p)):
            with self.assertRaisesRegex(ValueError, "changed descriptor compiler functions dump"):
                catalog_inventory(base)

    def test_reject_missing_private_libc_record_with_unchanged_version(self):
        import json
        from pathlib import Path
        from unittest.mock import patch
        from check_unified_coverage import ROOT, catalog_inventory

        base = ROOT / "draft"
        fixture = base / "build/server/tests/fixtures/core_publication.json"
        original = Path.read_bytes
        receipt = json.loads(original(fixture))
        rows = receipt["libc"]["functions"]
        del rows[next(pin for pin, row in rows.items() if not row["selected"])]
        changed = json.dumps(receipt).encode()
        with patch.object(Path, "read_bytes", lambda p: changed if p == fixture else original(p)):
            with self.assertRaisesRegex(ValueError, "libc: core provider count drift"):
                catalog_inventory(base)
