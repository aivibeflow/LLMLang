"""Verify the regenerated v22 row dispatcher and separate archived checker probe."""

from pathlib import Path
import subprocess
import sys
from unittest.mock import patch

from bootstrap.native_net_projection import request_fingerprint
from bootstrap.native_offline_seed import (
    DISPATCH_REVISION, DISPATCH_SNAPSHOT, DISPATCH_TREE, PROJECTOR_REVISION, PROJECTOR_SNAPSHOT, PROJECTOR_TREE,
)
from bootstrap.native_package_to_rust import sha256
from bootstrap.native_portable_projectors import ProjectorAcceptance
from bootstrap.native_recursive_entry import main
from bootstrap.native_source_bundle import KERNEL, verify_bundle
from bootstrap.native_source_seam import bundle_fields
from bootstrap_conformance import digest, require


class DispatcherAcceptance(ProjectorAcceptance):
    revision, tree, snapshot = DISPATCH_REVISION, DISPATCH_TREE, DISPATCH_SNAPSHOT
    scope = "isolated-authenticated-row-dispatcher"
    failure_scope = "failed-authenticated-row-dispatcher"
    reference_name = "dispatcher"
    prior_revision, prior_tree, prior_snapshot = PROJECTOR_REVISION, PROJECTOR_TREE, PROJECTOR_SNAPSHOT
    prior_scope = "isolated-authenticated-portable-projectors"
    transferred_modules = ("row_projector",)
    regenerated = ProjectorAcceptance.regenerated | {"row_projector": "row_projector"}
    removed_seed_modules = (*ProjectorAcceptance.removed_seed_modules, "row_projector")
    previous_launcher_count = 1
    carried_launcher_count = 0
    wrong_inputs = (*ProjectorAcceptance.wrong_inputs, "archived-checker-altered-body", "active-checker-unadmitted")
    stage0_roles = {"project_command_entry": "checker", "lower_command_entry": "lowerer"}

    @staticmethod
    def profile_arguments(parser):
        ProjectorAcceptance.profile_arguments(parser)
        parser.add_argument("--archived-checker-bundle-receipt", type=Path, required=True)

    def prepare_host_inputs(self, args, receipts, tools):
        result = super().prepare_host_inputs(args, receipts, tools)
        self.checkout = args.checkout.resolve(strict=True)
        path = args.archived_checker_bundle_receipt.resolve(strict=True)
        archived_reader, bundle, receipt = verify_bundle(path)
        require((receipt["kernel_revision"], receipt["kernel_tree"], receipt["kernel_snapshot"])
                == (PROJECTOR_REVISION, PROJECTOR_TREE, PROJECTOR_SNAPSHOT)
                and digest(archived_reader) == digest(self.reader),
                "archived checker bundle pins differ")
        checker = self.archived_checker_record()
        require(checker["source_pins"]["implementation_pin"] == self.suite.ARCHIVED_CHECKER
                and checker["rust_sha256"] == self.suite.ARCHIVED_CHECKER_RUST_SHA256,
                "prior checker receipt does not identify the archived function")
        transport = self.transport(self.reader)
        transport.commands = self.authentication_calls
        self.archived_pins = checker["source_pins"]
        self.archived_fields, _ = bundle_fields(transport, self.reader, bundle, PROJECTOR_SNAPSHOT, KERNEL,
                                                self.archived_pins, self.field_limit)
        receipts[str(path)] = digest(path)
        result["archived_checker_authentication"] = {
            "source_pins": self.archived_pins, "snapshot": PROJECTOR_SNAPSHOT,
            "producer": self.authentication_calls[-1],
        }
        return result

    def archived_checker_record(self):
        record = self.previous_net["levels"]["O0"]["passes"][1]["remaining_stage0_modules"]["project_command_entry"]
        require(record["origin"] == "stage0", "unexpected archived checker origin")
        return record

    def patch_suite(self, stack, entry, launcher):
        super().patch_suite(stack, entry, launcher)
        checker_requests = self.suite.checker_requests
        stack.enter_context(patch.object(
            self.suite, "checker_requests", lambda *args: self.checker_requests(checker_requests, *args),
        ))

    def checker_requests(self, original, *args):
        check_output = subprocess.check_output
        command = ["git", "archive", PROJECTOR_REVISION, "draft/packages/bootstrap_scalar"]

        def archive_from_checkout(argv, **kwargs):
            if argv == command:
                kwargs["cwd"] = self.checkout
            return check_output(argv, **kwargs)

        with patch.object(subprocess, "check_output", archive_from_checkout):
            requests = original(*args)
        by_name = {name: (argv, fields, status) for name, argv, fields, status in requests}
        archived = by_name["archived-checker"]
        active = by_name.get("active-checker-unadmitted")
        require(archived[1] == self.archived_fields and archived[2] == 0
                and archived[0][1] == self.archived_pins["implementation_pin"],
                "archived checker case differs from authenticated fields")
        if active is not None:
            active_pins = self.authenticated["project_command_entry"][-1]["pins"]
            require(sha256(active[1]) == active_pins["fields_sha256"] and active[2] == 1
                    and active[0][1] == active_pins["implementation_pin"] != archived[0][1],
                    "active checker refusal differs from its authenticated row")
        return requests

    def measure(self, original, work, prepared, entry_cases, requests, receipt, *inputs):
        self.warmup_modules = {f"O{level}": data["entry_producer"].copy() for level, data in prepared.items()}
        super().measure(original, work, prepared, entry_cases, requests, receipt, *inputs)

    def parent_outputs(self):
        require(self.suite.ROW_PARENT_COMMIT == self.prior_revision, "published dispatcher baseline differs")
        return {"row_projector": self.suite.ROW_RUST_SHA256}

    def archived_probe_lowerer(self, label, generation):
        return self.warmup_modules[label]["lower_command_entry"]

    def check_pass(self, step, label, replacements, builds):
        parity = super().check_pass(step, label, replacements, builds)
        generation = step["generation"]
        producer_name = f"producer-{label}-{generation}"
        producer_calls = [call for call in self.measured_calls if call["name"].startswith(f"{producer_name}:")]
        archived, emission = self.result_for(producer_calls, producer_name, "archived-checker")
        require(emission["stdin_sha256"] == self.archived_pins["fields_sha256"]
                and emission["stdout_sha256"] == self.suite.ARCHIVED_CHECKER_RUST_SHA256,
                "archived checker emission differs")
        current = step["producer"]["compiler_owned_inputs"]
        lower = self.archived_probe_lowerer(label, generation)
        field = (self.warmup_modules[label]["field_end"] if generation == 1
                 else self.outputs[f"producer-{label}-1"]["field_end"])
        require(sha256(lower) == current["lower_command_entry"]["rust_sha256"]
                and sha256(field) == current["field_end"]["rust_sha256"],
                "archived probe dependencies differ from the recorded inputs")
        source = b"\n".join([archived, lower, field, self.suite.TRANSPORT])
        name = f"archived-checker-{label}-{generation}"
        build, calls = self.measured_candidate(name, source, builds)
        probe = step["archived_checker_probe"]
        expected = {"canonical-entry": (0, sha256(replacements["command_main"])),
                    "entry-bad-snapshot": (1, sha256(b"")), "row_projector": (1, sha256(b""))}
        results = {call["name"].split(":", 1)[1]: (call["exit"], call["stdout_sha256"]) for call in calls}
        require(len(calls) == 3 and results == expected
                and probe["executed_elf_sha256"] == build["artifact"]["sha256"]
                and probe["assembled_rust_sha256"] == build["rust_sha256"],
                "archived checker probe lineage or admission boundary differs")
        probe.update({"build": build, "executed_requests": calls, "counts_toward_active_closure": False})
        probe["archived_checker"].update({"source_pins": self.archived_pins, "executed_request": emission})
        return parity, build["rust_sha256"], [request_fingerprint(call) for call in calls]


if __name__ == "__main__":
    sys.exit(main(DispatcherAcceptance, __doc__))
