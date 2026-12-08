"""Check that offline binding selection is specific to the published bundle."""

import unittest

from bootstrap.native_offline_seed import (
    BINDINGS, ENTRY_REVISION, ENTRY_SNAPSHOT, ENTRY_TREE, REVISION, SNAPSHOT, TREE, kernel_profile,
)
from bootstrap_conformance import BootstrapError


class OfflineKernelProfiles(unittest.TestCase):
    def test_entry_binding_is_distinct_from_the_archived_command_main(self):
        old = kernel_profile({"kernel_revision": REVISION, "kernel_tree": TREE, "kernel_snapshot": SNAPSHOT})
        new = kernel_profile({
            "kernel_revision": ENTRY_REVISION, "kernel_tree": ENTRY_TREE, "kernel_snapshot": ENTRY_SNAPSHOT,
        })
        self.assertEqual(old, BINDINGS)
        self.assertNotEqual(new["bootstrap_scalar.main"], old["bootstrap_scalar.main"])
        self.assertEqual(new["bootstrap_scalar.run_frame"], old["bootstrap_scalar.run_frame"])

    def test_refuses_to_mix_entry_commit_and_parent_snapshot(self):
        with self.assertRaisesRegex(BootstrapError, "unsupported offline compiler kernel bundle"):
            kernel_profile({
                "kernel_revision": ENTRY_REVISION, "kernel_tree": ENTRY_TREE, "kernel_snapshot": SNAPSHOT,
            })
