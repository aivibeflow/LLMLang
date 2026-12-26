"""Mutations of the actual checkout used by the architecture gate."""
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

import check_architecture as gate


class ArchitectureTests(unittest.TestCase):
    def setUp(self):
        self.draft = gate.ROOT / "draft"
        self.rfc = (self.draft / "RFC.md").read_text(encoding="utf-8")

    def test_repository(self):
        gate.check(gate.ROOT)

    def test_list_refresh_preserves_non_adr_sources_and_scope(self):
        records = gate.decisions(self.draft / "adr")
        row = next(item for item in records if "[ADR-062 " in item)
        self.assertIn(" for the synchronous profile and parameter-type discovery.", self.rfc)
        self.assertIn(" — Proposed.", self.rfc)
        for stale in (self.rfc.replace(row + "\n", ""), self.rfc.replace(row, row + "\n" + row),
                      self.rfc.replace(row, row.replace("Accepted", "Proposed"))):
            self.assertNotEqual(stale, self.rfc)
            self.assertEqual(gate.render_list(stale, records, True), self.rfc)

    def test_duplicate_number(self):
        with TemporaryDirectory() as name:
            folder = Path(name)
            for slug in ("first", "second"):
                (folder / f"001-{slug}.md").write_text(
                    f"# ADR-001 — {slug}\n\n- **Status** — Proposed\n", encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "duplicate"):
                gate.decisions(folder)

    def test_only_the_six_supporting_designs_are_excluded(self):
        adr = self.draft / "adr"
        notes = {path.name for path in adr.glob("implementation-*.md")}
        self.assertEqual(len(notes), 6)
        self.assertEqual(notes, gate.IMPLEMENTATION_NOTES)
        self.assertFalse(any("adr/implementation-" in row for row in gate.decisions(adr)))
        with TemporaryDirectory() as name:
            folder = Path(name)
            (folder / "001-test.md").write_text(
                "# ADR-001 — Test\n\n- **Status** — Proposed\n", encoding="utf-8")
            note = "implementation-073-075-ast.md"
            stray = folder / "implementation-073-075-extra.md"
            stray.write_bytes((adr / note).read_bytes())
            with self.assertRaisesRegex(ValueError, "title/file ID"):
                gate.decisions(folder)
            stray.unlink()
            (folder / note).write_text(
                "# ADR-002 — Hidden decision\n\n- **Status** — Accepted\n", encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "implementation note"):
                gate.decisions(folder)

    def test_linux_review_packet_cannot_hide_a_decision(self):
        with TemporaryDirectory() as name:
            folder = Path(name)
            (folder / "059-test.md").write_text("# ADR-059 — Test\n\n- **Status** — Accepted\n")
            packet = folder / "proposal-059-linux-application-roles.md"
            packet.write_bytes((self.draft / "reports" / packet.name).read_bytes())
            with self.assertRaisesRegex(ValueError, "title/file ID"):
                gate.decisions(folder)
            packet.write_text(packet.read_text() + "\n- **Status** — Accepted\n")
            with self.assertRaisesRegex(ValueError, "title/file ID"):
                gate.decisions(folder)
            packet.rename(folder / "proposal-059-other.md")
            with self.assertRaisesRegex(ValueError, "title/file ID"):
                gate.decisions(folder)

    def test_changed_adr_requires_rfc(self):
        gate.changed_together(["PLAN.md"])
        gate.changed_together(["draft/adr/001-a.md", "draft/RFC.md"])
        with self.assertRaisesRegex(ValueError, "RFC update"):
            gate.changed_together(["draft/adr/001-a.md"])

    def test_link_outside_sources(self):
        with self.assertRaisesRegex(ValueError, "outside"):
            gate.render_list("[stray](adr/001-a.md)\n" + self.rfc, [], True)

    def test_implementation_links_stay_in_rfc_sources(self):
        note = "[AST](adr/implementation-073-075-ast.md#scope)\n"
        self.assertTrue(gate.render_list(self.rfc + note, [], True).endswith(note))
        with self.assertRaisesRegex(ValueError, "outside"):
            gate.render_list(note + self.rfc, [], True)
        with self.assertRaisesRegex(ValueError, "outside"):
            gate.render_list(self.rfc + note, [], False)
        for link in ("[extra](adr/implementation-073-075-extra.md)", "[ADR](./adr/073-test.md)"):
            with self.assertRaisesRegex(ValueError, "outside"):
                gate.render_list(self.rfc + link, [], True)

    def test_drift_in_profile_or_edition(self):
        rust = (self.draft / "src/library/record.rs").read_text(encoding="utf-8")
        versions = (self.draft / "src/library/language_version.rs").read_text(encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "WireProfile"):
            gate.profile_matrix(self.rfc, rust.replace("tables.v17", "tables.v18"), versions)
        with self.assertRaisesRegex(ValueError, "edition"):
            gate.profile_matrix(self.rfc, rust, versions.replace("2.5.9.1.1", "3.0.0.0.0"))

    def test_invalid_wire_names(self):
        rust = (self.draft / "src/library/record.rs").read_text(encoding="utf-8")
        versions = (self.draft / "src/library/language_version.rs").read_text(encoding="utf-8")
        for changed in (rust.replace('Self::Unified => ""', 'Self::Unified => "llmlang.spg.tables.v18"'),
                        rust.replace("Self::V15 =>", "Self::V16 =>"),
                        rust.replace("if profile == language_version", "if profile != language_version"),
                        rust.replace("tables.v16", "tables.renamed")):
            self.assertNotEqual(changed, rust)
            with self.assertRaisesRegex(ValueError, "WireProfile"):
                gate.profile_matrix(self.rfc, changed, versions)

    def test_changed_digest_inputs_and_field_order(self):
        rust = (self.draft / "src/server/primitive_contracts.rs").read_text(encoding="utf-8")
        for changed in (rust.replace("native_start.rs", "different.rs"),
                        rust.replace("primitives: BTreeSet", "renamed: BTreeSet"),
                        rust.replace("primitive-runtime/v3", "primitive-runtime/v4")):
            with self.assertRaises(ValueError):
                gate.runtime_contract(self.rfc, changed)
