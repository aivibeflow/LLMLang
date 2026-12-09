"""Check binding selectors in the current example and library catalogs."""

import json
from pathlib import Path
import re
import unittest


DRAFT = Path(__file__).resolve().parents[3]
BINDING_VERSION = re.compile(r"\A[0-9]+(?:\.[0-9]+)*\Z")


def read_json(path):
    return json.loads(path.read_text(encoding="utf-8"))


class BindingCatalogTest(unittest.TestCase):
    def test_selected_binding_versions_and_dependency_pins(self):
        catalog = {}
        dependencies = {}
        for directory in ("examples", "packages"):
            metadata = sorted((DRAFT / directory).glob("*/package.json"))
            self.assertTrue(metadata, f"No packages in draft/{directory}")
            for path in metadata:
                with self.subTest(package=path.parent.name):
                    package = read_json(path)
                    name = package["name"]
                    self.assertNotIn(name, catalog, "Duplicate package name")
                    selected = package["selection"]["version"]
                    rows = read_json(path.with_name("versions.json"))
                    labels = [row["version"] for row in rows]
                    for label in labels:
                        self.assertRegex(label, BINDING_VERSION)
                    self.assertEqual(len(labels), len(set(labels)), "Duplicate binding version")
                    self.assertIn(selected, labels, "Selected binding version is absent from versions.json")
                    catalog[name] = selected
                    dependencies[name] = read_json(path.with_name("manifest.json"))["dependencies"]

        for name, pins in dependencies.items():
            for dependency, version in pins.items():
                with self.subTest(package=name, dependency=dependency):
                    self.assertIn(dependency, catalog, "Dependency is absent from the current catalog")
                    self.assertEqual(version, catalog[dependency], "Dependency must pin the current binding version")
