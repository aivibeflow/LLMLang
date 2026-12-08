"""Verify the v23 active checker and rewriter transition from frozen SPG rows."""

from pathlib import Path
import sys
from unittest.mock import patch

from bootstrap.native_net_projection import request_fingerprint
from bootstrap.native_offline_seed import (
    CHECKER_REVISION, CHECKER_SNAPSHOT, CHECKER_TREE, DISPATCH_REVISION, DISPATCH_SNAPSHOT, DISPATCH_TREE,
)
from bootstrap.native_package_to_rust import sha256
from bootstrap.native_recursive_entry import main
from bootstrap.native_row_dispatcher import DispatcherAcceptance
from bootstrap_conformance import digest, require


CHECKER_ROWS = {"project_command_entry": "active-checker",
                "lower_authenticated_checker": "checker-rewriter"}


class CheckerAcceptance(DispatcherAcceptance):
    revision, tree, snapshot = CHECKER_REVISION, CHECKER_TREE, CHECKER_SNAPSHOT
    scope = "isolated-authenticated-active-checker"
    failure_scope = "failed-authenticated-active-checker"
    reference_name = "active-checker"
    prior_revision, prior_tree, prior_snapshot = DISPATCH_REVISION, DISPATCH_TREE, DISPATCH_SNAPSHOT
    prior_scope = "isolated-authenticated-row-dispatcher"
    transferred_modules = ()
    previous_launcher_count = 0
    authenticated_roles = (*DispatcherAcceptance.authenticated_roles, *CHECKER_ROWS.values())
    stage0_roles = {"lower_command_entry": "lowerer"}
    checker_rows = CHECKER_ROWS
    rewriter_symbol = "lower_authenticated_checker"
    producer_omissions = (*DispatcherAcceptance.producer_omissions, *CHECKER_ROWS)
    wrong_inputs = (*(name for name in DispatcherAcceptance.wrong_inputs if name != "active-checker-unadmitted"),
                    "active-checker-altered-row", "active-checker-wrong-dependency")

    def archived_checker_record(self):
        probe = self.previous_net["levels"]["O0"]["passes"][1]["archived_checker_probe"]
        require(probe["counts_toward_active_closure"] is False, "archived checker entered the previous closure")
        return probe["archived_checker"]

    def parent_outputs(self):
        return {}

    def patch_suite(self, stack, entry, launcher):
        super().patch_suite(stack, entry, launcher)
        requests = self.suite.authenticated_requests
        transport = self.suite.authenticated_transport
        stack.enter_context(patch.object(
            self.suite, "authenticated_requests", lambda *args: self.observe_initial(requests, *args),
        ))
        stack.enter_context(patch.object(
            self.suite, "authenticated_transport", lambda *args: self.freeze_transport(transport, *args),
        ))

    def freeze_transport(self, original, work, requests, signatures):
        self.startup_transport, self.producer_transport = original(work, requests, signatures)
        require(set(signatures) == set(self.checker_rows.values()), "unexpected authenticated handoff targets")
        self.frames = {}
        for name, argv, data, status in requests:
            pin = self.authenticated[name][-1]["pins"]
            require(status == 0 and sha256(data) == pin["fields_sha256"]
                    and list(argv[1:4]) == [pin[key] for key in ("implementation_pin", "contract_pin", "signature_pin")],
                    f"{name}: transport did not use the generated reader's authenticated fields")
            filename = f"{name}.frame"
            require((work / filename).read_bytes() == data, f"{name}: frozen frame differs")
            # The host links a byte transport that uses include_bytes!. Its
            # copy of the generated Rust needs identical adjacent fixtures.
            path = self.run.root / filename
            require(not path.exists(), f"{name}: duplicate frozen frame")
            path.write_bytes(data)
            self.frames[path] = sha256(data)
        return self.startup_transport, self.producer_transport

    def measure(self, original, work, prepared, entry_cases, requests, receipt, *inputs):
        self.seed_rewriter = {}
        rewriter = self.checker_rows[self.rewriter_symbol]
        for opt, data in prepared.items():
            label = f"O{opt}"
            self.check_previous(label, data)
            self.seed_rewriter[label] = data["authenticated_rust"][rewriter]
        super().measure(original, work, prepared, entry_cases, requests, receipt, *inputs)
        require(all(digest(path) == pin for path, pin in self.frames.items()), "linked frozen frame changed")
        receipt["frozen_checker_frames"] = {str(path): pin for path, pin in self.frames.items()}

    def check_previous(self, label, data):
        active = self.checker_rows["project_command_entry"]
        previous = self.previous_net["levels"][label]["passes"][1]["remaining_stage0_modules"]
        require(set(previous) == {"project_command_entry", "lower_command_entry"},
                "prior proof did not have the pinned two-module closure")
        require(self.suite.ACTIVE_CHECKER_REFERENCE == self.prior_revision
                and previous["project_command_entry"]["source_pins"] == self.authenticated[active][-1]["pins"]
                and previous["project_command_entry"]["rust_sha256"] == sha256(data["authenticated_rust"][active])
                == self.suite.ACTIVE_CHECKER_V22_RUST_SHA256,
                f"{label}: active checker differs from the authenticated v22 checker")

    def expected_input_sha256(self, row, pins):
        return pins["fields_sha256"]

    def carried_producer(self, warmup):
        return ("lower_command_entry",)

    def previous_producer(self, label, generation):
        return f"checker-warmup-{label}" if generation == 1 else f"producer-{label}-1"

    def producer_modules(self, warmup, field, label, generation):
        produced = self.outputs[self.previous_producer(label, generation)]
        return {"lower_command_entry": warmup["lower_command_entry"], "field_end": field,
                **{symbol: produced[row] for symbol, row in self.checker_rows.items()}}

    def check_pass(self, step, label, replacements, builds):
        parity = super().check_pass(step, label, replacements, builds)
        number = step["generation"]
        producer = step["producer"]
        prior = self.previous_producer(label, number)
        current = f"producer-{label}-{number}"
        for symbol, row in self.checker_rows.items():
            _, previous_call = self.result_for(self.measured_calls, prior, row)
            _, current_call = self.result_for(self.measured_calls, current, row)
            pins = self.authenticated[row][-1]["pins"]
            require(previous_call["stdin_sha256"] == current_call["stdin_sha256"]
                    == self.expected_input_sha256(row, pins),
                    f"{row}: producer invocation used different authenticated bytes")
            linked = producer["compiler_owned_inputs"][symbol]
            require(linked["origin"] == ("portable_warmup" if number == 1 else "producer_pass_1"),
                    f"{row}: regeneration origin differs")
            self.pin_module(linked, row, previous_call)
            self.pin_module(producer["outputs"][row], row, current_call)
        if "lower_command_entry" in self.stage0_roles:
            previous_lower = self.previous_net["levels"][label]["passes"][1]["remaining_stage0_modules"]["lower_command_entry"]
            lower = step["remaining_stage0_modules"]["lower_command_entry"]
            require(lower["source_pins"] == previous_lower["source_pins"]
                    and lower["rust_sha256"] == previous_lower["rust_sha256"],
                    f"{label}: carried lowerer differs from the authenticated v22 lowerer")
            lower["previous_stage0_module"] = previous_lower
        return parity

    def check_net_lineage(self, receipt, initial):
        super().check_net_lineage(receipt, initial)
        builds = {Path(build["artifact"]["path"]).name: build for build in self.builds}
        rewriter = self.checker_rows[self.rewriter_symbol]
        fingerprints = []
        for label in ("O0", "O3"):
            level = receipt["levels"][label]
            name = f"checker-warmup-{label}"
            seed_bytes = self.seed_rewriter[label]
            source = b"\n".join([seed_bytes, self.suite.STARTUP_BYTE_HELPERS, self.startup_transport])
            build, calls = self.measured_candidate(name, source, builds)
            warmup = level["checker_warmup"]
            require(len(calls) == len(self.checker_rows) and warmup["elf_sha256"] == build["artifact"]["sha256"]
                    and warmup["assembled_rust_sha256"] == build["rust_sha256"],
                    f"{label}: isolated warmup lineage differs")
            warmup["build"] = build
            seed = warmup["compiler_owned_inputs"][rewriter]
            require(seed["origin"] == "stage0_warmup" and seed["rust_sha256"] == sha256(seed_bytes)
                    and seed["producer_elf_sha256"] == level["stage0_seed_elf_sha256"],
                    f"{label}: warmup rewriter seed input differs")
            self.pin_module(seed, rewriter, self.seed_producer(seed, self.observed[rewriter]))
            for row in self.checker_rows.values():
                _, call = self.result_for(calls, name, row)
                self.pin_module(warmup["outputs"][row], row, call)
            fingerprints.append((build["rust_sha256"], [request_fingerprint(call) for call in calls]))
        require(fingerprints[0] == fingerprints[1], "warmup Rust or process results differ across O0/O3")


if __name__ == "__main__":
    sys.exit(main(CheckerAcceptance, __doc__))
