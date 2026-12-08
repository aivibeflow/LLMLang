"""Verify that ten v21 launcher projectors moved off the carried seed path."""

import sys

from bootstrap.native_offline_seed import PROJECTOR_REVISION, PROJECTOR_SNAPSHOT, PROJECTOR_TREE
from bootstrap.native_offline_seed import SCAN_REVISION, SCAN_SNAPSHOT, SCAN_TREE
from bootstrap.native_package_to_rust import sha256
from bootstrap.native_portable_scanners import SCANNERS, ScannerAcceptance
from bootstrap.native_recursive_entry import main
from bootstrap_conformance import require


PROJECTORS = (
    "validator_emitter", "frame_emitter", "parse_guard", "project_offset", "project_read",
    "link_helper", "name_source", "launch_projector", "project_call", "parse_caller",
)
VALIDATOR_ROLES = {"token", "quoted", "read_i32", *PROJECTORS[:7]}
WRONG_INPUTS = (
    "call-projector-wrong-target", "validator-projector-wrong-snapshot", "frame-projector-truncated",
    "integer-reader-wrong-call-target", "integer-reader-wrong-signature", "helper-parser-truncated",
    "field-end-wrong-contract", "emitter-projector-altered-source",
    "entry-bad-snapshot", "entry-wrong-arch", "entry-truncated",
)
STAGE0_ROLES = {
    "row_projector": "dispatcher",
    "project_command_entry": "checker",
    "lower_command_entry": "lowerer",
}


class ProjectorAcceptance(ScannerAcceptance):
    revision, tree, snapshot = PROJECTOR_REVISION, PROJECTOR_TREE, PROJECTOR_SNAPSHOT
    scope = "isolated-authenticated-portable-projectors"
    failure_scope = "failed-authenticated-portable-projectors"
    reference_name = "projectors"
    prior_revision, prior_tree, prior_snapshot = SCAN_REVISION, SCAN_TREE, SCAN_SNAPSHOT
    prior_scope = "isolated-authenticated-portable-scanners"
    transferred_modules = PROJECTORS
    authenticated_roles = tuple(dict.fromkeys((
        *ScannerAcceptance.authenticated_roles, *PROJECTORS, *STAGE0_ROLES,
    )))
    field_limit = 131072
    regenerated = ScannerAcceptance.regenerated | {name: name for name in PROJECTORS}
    removed_seed_modules = (*ScannerAcceptance.removed_seed_modules, *PROJECTORS)
    previous_launcher_count = 11
    carried_launcher_count = 1
    wrong_inputs = WRONG_INPUTS
    stage0_roles = STAGE0_ROLES
    validator_modes = {name: int(name not in VALIDATOR_ROLES) for name in (*SCANNERS, *PROJECTORS)}
    validator_receipt_key = "validator_projector_compatibility"

    def parent_outputs(self):
        require(tuple(self.suite.PARENT_PROJECTOR_RUST_SHA256) == PROJECTORS
                and self.suite.PARENT_PROJECTOR_COMMIT == self.prior_revision,
                "published projector baseline differs")
        return self.suite.PARENT_PROJECTOR_RUST_SHA256

    def check_pass(self, step, label, replacements, builds):
        parity = super().check_pass(step, label, replacements, builds)
        producer, launcher = step["producer"], step["launcher"]
        require({name for name, request in producer["cases"].items() if request["status"] == 1}
                == set(self.wrong_inputs)
                and all(producer["cases"][name]["stdout_sha256"] == sha256(b"") for name in self.wrong_inputs),
                f"{label}: expected byte-empty rejection for each published wrong input")
        carry = {
            name: {"role": role, **(launcher["compiler_owned_inputs"] if name == "row_projector"
                                    else producer["compiler_owned_inputs"])[name]}
            for name, role in self.stage0_roles.items()
        }
        require(all(module["origin"] == "stage0"
                    and module["source_pins"] == self.authenticated[name][-1]["pins"]
                    and module["producer_elf_sha256"] in self.retired_seeds.values()
                    for name, module in carry.items()), f"{label}: remaining Stage 0 lineage differs")
        step["remaining_stage0_modules"] = carry
        return parity


if __name__ == "__main__":
    sys.exit(main(ProjectorAcceptance, __doc__))
