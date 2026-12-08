"""Verify experimental lowerer regeneration with the linked authored-reader fixture."""

from pathlib import Path
import subprocess
import sys
from unittest.mock import patch

from bootstrap.native_active_checker import CheckerAcceptance
from bootstrap.native_entry_handoff_audit import load_receipt
from bootstrap.native_net_projection import request_fingerprint
from bootstrap.native_offline_seed import (
    CHECKER_REVISION, CHECKER_SNAPSHOT, CHECKER_TREE, DISPATCH_REVISION, DISPATCH_SNAPSHOT, DISPATCH_TREE,
    LOWERER_REVISION, LOWERER_SNAPSHOT, LOWERER_TREE,
)
from bootstrap.native_package_to_rust import sha256
from bootstrap.native_recursive_entry import main
from bootstrap_conformance import digest, require


LOWERER = "active-lowerer"
SYMBOLS = {"project_command_entry": "active-checker", "lower_authenticated_source": "checker-rewriter",
           "lower_command_entry": LOWERER}


class LowererAcceptance(CheckerAcceptance):
    revision, tree, snapshot = LOWERER_REVISION, LOWERER_TREE, LOWERER_SNAPSHOT
    scope = "isolated-experimental-linked-lowerer"
    failure_scope = "failed-experimental-linked-lowerer"
    reference_name = "linked-lowerer"
    prior_revision, prior_tree, prior_snapshot = CHECKER_REVISION, CHECKER_TREE, CHECKER_SNAPSHOT
    prior_scope = "isolated-authenticated-active-checker"
    checker_rows = SYMBOLS
    rewriter_symbol = "lower_authenticated_source"
    authenticated_roles = (*CheckerAcceptance.authenticated_roles, LOWERER, "unsupported")
    previous_producer_count = 1
    stage0_roles = {}
    producer_omissions = ("field_end", *SYMBOLS)
    wrong_inputs = (*CheckerAcceptance.wrong_inputs, "lowerer-truncated-fixture", "lowerer-altered-fixture",
                    "lowerer-wrong-contract", "lowerer-wrong-dependency", "lowerer-unknown-fixture",
                    "unsupported-canonical-source")

    @staticmethod
    def profile_arguments(parser):
        CheckerAcceptance.profile_arguments(parser)
        parser.add_argument("--authored-lowerer-input-receipt", type=Path, required=True)
        parser.add_argument("--authored-lowerer-input-receipt-sha256", required=True)

    def prepare_host_inputs(self, args, receipts, tools):
        result = super().prepare_host_inputs(args, receipts, tools)
        path = args.authored_lowerer_input_receipt.resolve(strict=True)
        checksum = args.authored_lowerer_input_receipt_sha256
        proof = load_receipt(path, checksum, self.suite.AUTHORED_INPUT_SCOPE)
        require(proof["source"] == {"commit": DISPATCH_REVISION, "snapshot": DISPATCH_SNAPSHOT, "tree": DISPATCH_TREE}
                and proof["maximum_bytes"] == 91675 and proof["overflow_probe_bytes"] == 91676,
                "unexpected authored carrier source or boundary")
        source = path.with_name("authored.rs")
        require(digest(source) == proof["emitted_rust_sha256"], "authored carrier Rust differs")
        receipts[str(path)] = checksum
        receipts[str(source)] = proof["emitted_rust_sha256"]
        self.carrier_input = (path, checksum)
        result["linked_fixture"] = {
            "carrier_receipt_sha256": checksum, "carrier_source": proof["source"],
            "carrier_rust_sha256": proof["emitted_rust_sha256"], "bytes": 91675, "direct_stdin_supported": False,
        }
        return result

    def suite_arguments(self):
        path, checksum = self.carrier_input
        return ["--host-fed-lowerer", "--authored-lowerer-input-receipt", str(path),
                "--authored-lowerer-input-receipt-sha256", checksum]

    def patch_suite(self, stack, entry, launcher):
        super().patch_suite(stack, entry, launcher)
        original = self.suite.admit_lowerer_with_reader
        stack.enter_context(patch.object(
            self.suite, "admit_lowerer_with_reader", lambda *args: self.admit_lowerer(original, *args),
        ))

    def admit_lowerer(self, original, work, level, requested, carrier):
        run = subprocess.run

        def isolated(argv, *, input, **_kwargs):
            artifact = Path(argv[0]).resolve(strict=True)
            with patch.object(subprocess, "run", run):
                transport = self.transport(artifact)
                output = transport.call(f"carrier-O{level}:framed-row", artifact, *argv[1:], stdin=input)
            return subprocess.CompletedProcess(argv, 0, output, b"")

        require(carrier == self.carrier_input, "measured carrier receipt differs from preflight")
        with patch.object(subprocess, "run", isolated):
            request, proof = original(work, level, requested, carrier)
        proof["executed_request"] = self.measured_calls[-1]
        require(request == requested and proof["row_sha256"] == self.suite.ACTIVE_LOWERER_FRAME_SHA256
                and proof["executed_request"]["stdout_sha256"] == proof["row_sha256"],
                "carrier did not return the exact authenticated frame")
        return request, proof

    def check_previous(self, label, data):
        previous = self.previous_net["levels"][label]["passes"][1]
        require(set(previous["remaining_stage0_modules"]) == {"lower_command_entry"},
                "expected the v23 one-module active closure")
        records = {
            "active-checker": previous["producer"]["outputs"]["active-checker"],
            LOWERER: previous["remaining_stage0_modules"]["lower_command_entry"],
        }
        for name, record in records.items():
            require(record["source_pins"] == self.authenticated[name][-1]["pins"]
                    and record["rust_sha256"] == sha256(data["authenticated_rust"][name]),
                    f"{label}: {name} differs from the pinned prior module")

    def freeze_transport(self, original, work, requests, signatures):
        startup, measured, invocations = original(work, requests, signatures)
        require(set(signatures) == set(SYMBOLS.values()), "unexpected experimental handoff targets")
        expected = {}
        for name, argv, data, status in requests:
            pins = self.authenticated[name][-1]["pins"]
            require(status == 0 and sha256(data) == pins["fields_sha256"]
                    and list(argv[1:4]) == [pins[key] for key in ("implementation_pin", "contract_pin", "signature_pin")],
                    f"{name}: fixture does not match authenticated bytes")
            expected[f"{name}.frame"] = data
        lowerer = expected[f"{LOWERER}.frame"]
        self.lowerer_frame = lowerer
        require(len(lowerer) == 91675 and sha256(lowerer) == self.suite.ACTIVE_LOWERER_FRAME_SHA256,
                "unexpected experimental lowerer frame")
        span = self.suite.field_spans(lowerer)[1]
        expected["lowerer-truncated.frame"] = lowerer[:-1]
        expected["lowerer-altered.frame"] = self.suite.corrupt_hash(lowerer, span.start + 2)
        if hasattr(self, "frames"):
            require((startup, measured) == (self.startup_transport, self.producer_transport),
                    "frozen host transport differs across optimization levels")
        self.startup_transport, self.producer_transport = startup, measured
        self.frames = {}
        for filename, data in expected.items():
            path = self.run.root / filename
            require((work / filename).read_bytes() == data, f"{filename}: authored fixture differs")
            if not path.exists():
                path.write_bytes(data)
            require(path.read_bytes() == data, f"{filename}: linked fixture differs")
            self.frames[path] = sha256(data)
        return startup, measured, invocations

    def carried_producer(self, warmup):
        return ()

    def archived_probe_lowerer(self, label, generation):
        return self.outputs[self.previous_producer(label, generation)][LOWERER]

    def producer_modules(self, warmup, field, label, generation):
        prior = self.outputs[self.previous_producer(label, generation)]
        symbols = {row: symbol for symbol, row in SYMBOLS.items()}
        # The published suite preserves request order in the warmup and
        # iterates its target set when collecting the next producer inputs.
        rows = tuple(symbols) if generation == 1 else set(symbols)
        return {"field_end": field, **{symbols[row]: prior[row] for row in rows}}

    def expected_input_sha256(self, row, pins):
        if row == LOWERER:
            return sha256(self.suite.HOST_LOWERER_EXACT)
        return super().expected_input_sha256(row, pins)

    def check_pass(self, step, label, replacements, builds):
        parity = super().check_pass(step, label, replacements, builds)
        number = step["generation"]
        producer = step["producer"]
        require(not step["remaining_stage0_modules"], "experimental measured closure still carries a seed module")
        linked = producer["compiler_owned_inputs"]["lower_command_entry"]
        require(linked["rust_sha256"] == self.suite.ACTIVE_LOWERER_RUST_SHA256,
                "linked lowerer Rust differs from the v22 reference")
        require(step["archived_checker_probe"]["lower_command_entry"] == linked,
                "archived probe lowerer provenance differs from the measured producer")
        rejected = producer["cases"]["unsupported-canonical-source"]
        require(rejected["stdin_sha256"] == self.authenticated["unsupported"][-1]["pins"]["fields_sha256"],
                "unsupported source refusal used different fields")
        argv = producer["cases"][LOWERER]["argv"]
        artifact = Path(producer["build"]["artifact"]["path"])
        transport = self.transport(artifact)
        transport.call(f"direct-frame-{label}-{number}:lowerer", artifact, *argv,
                       stdin=self.lowerer_frame, status=1)
        call = self.measured_calls[-1]
        step["direct_lowerer_stdin_control"] = call
        return parity, request_fingerprint(call)

    def check_net_lineage(self, receipt, initial):
        super().check_net_lineage(receipt, initial)
        require(receipt["lowerer_input_mode"] == "authored_carrier_stdout_then_linked_fixture"
                and receipt["portable_transport_max_bytes"] == 16384,
                "receipt did not identify the linked-fixture experimental mode")


if __name__ == "__main__":
    sys.exit(main(LowererAcceptance, __doc__))
