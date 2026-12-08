"""Verify the five portable scanners in the authenticated v20 reduction."""

from functools import partial
from pathlib import Path
import sys
from unittest.mock import patch

from bootstrap.native_entry_handoff_audit import load_receipt
from bootstrap.native_net_projection import NetAcceptance, REGENERATED, request_fingerprint
from bootstrap.native_offline_seed import NET_REVISION, NET_SNAPSHOT, NET_TREE, SCAN_REVISION, SCAN_SNAPSHOT, SCAN_TREE
from bootstrap.native_package_to_rust import sha256
from bootstrap.native_recursive_entry import main
from bootstrap_conformance import require


SCANNERS = ("token", "quoted", "read_i32", "operator", "parse_helper")
VALIDATOR_SCANNERS = {"token", "quoted", "read_i32"}


class ScannerAcceptance(NetAcceptance):
    revision, tree, snapshot = SCAN_REVISION, SCAN_TREE, SCAN_SNAPSHOT
    scope = "isolated-authenticated-portable-scanners"
    failure_scope = "failed-authenticated-portable-scanners"
    reference_name = "scanners"
    authenticated_roles = (*NetAcceptance.authenticated_roles, *SCANNERS)
    regenerated = REGENERATED | {name: name for name in SCANNERS}
    removed_seed_modules = (*NetAcceptance.removed_seed_modules, *SCANNERS)
    previous_launcher_count = 16
    carried_launcher_count = 11
    prior_revision, prior_tree, prior_snapshot = NET_REVISION, NET_TREE, NET_SNAPSHOT
    prior_scope = "isolated-authenticated-net-projection"
    transferred_modules = SCANNERS
    validator_modes = {name: 0 if name in VALIDATOR_SCANNERS else 1 for name in SCANNERS}
    validator_receipt_key = "validator_scanner_projection"

    @staticmethod
    def profile_arguments(parser):
        NetAcceptance.profile_arguments(parser)
        parser.add_argument("--prior-net-receipt", type=Path, required=True)
        parser.add_argument("--prior-net-sha256", required=True)

    def prepare_host_inputs(self, args, receipts, tools):
        host = super().prepare_host_inputs(args, receipts, tools)
        path = args.prior_net_receipt.resolve(strict=True)
        self.previous_net = load_receipt(path, args.prior_net_sha256, self.prior_scope)
        require((self.previous_net["source_revision"], self.previous_net["source_tree"],
                 self.previous_net["seed_snapshot"]) == (self.prior_revision, self.prior_tree, self.prior_snapshot),
                "expected the pinned authenticated baseline receipt")
        receipts[str(path)] = args.prior_net_sha256
        return host

    def patch_suite(self, stack, entry, launcher):
        super().patch_suite(stack, entry, launcher)
        require(tuple(self.suite.PARENT_SCANNER_RUST_SHA256) == SCANNERS, "published scanner module set differs")
        stack.enter_context(patch.object(self.suite, "run_scanner_probe", self.run_scanner_probe))

    def run_cases(self, original, path, requests, *, cwd=None):
        if not self.measuring:
            return self.observe_initial(partial(original, path, requests, cwd=cwd))
        return super().run_cases(original, path, requests, cwd=cwd)

    def run_scanner_probe(self, _work, level, generation, replacements):
        name = f"scanner-probe-O{level}-{generation}"
        source = self.scanner_source(replacements)
        elf, build = self.build(name, level, source)
        output = self.transport(elf).call(f"{name}:runtime", elf)
        require(not output, "generated scanner runtime probe printed output")
        return {"assertions": 15, "assembled_rust_sha256": build["rust_sha256"],
                "executed_elf_sha256": build["artifact"]["sha256"], "exit_status": 0}

    def scanner_source(self, replacements):
        return b"\n".join([*(replacements[name] for name in SCANNERS), self.suite.SCANNER_PROBE])

    def check_pass(self, step, label, replacements, builds):
        name = f"scanner-probe-{label}-{step['generation']}"
        build, calls = self.measured_candidate(name, self.scanner_source(replacements), builds)
        probe = step["scanner_probe"]
        require(len(calls) == 1 and probe["executed_elf_sha256"] == build["artifact"]["sha256"]
                and probe["assembled_rust_sha256"] == build["rust_sha256"], "scanner probe lineage differs")
        probe.update({"build": build, "executed_request": calls[0],
                      "host_assertions_sha256": sha256(self.suite.SCANNER_PROBE)})
        return build["rust_sha256"], request_fingerprint(calls[0])

    def check_net_lineage(self, receipt, initial):
        super().check_net_lineage(receipt, initial)
        for label, level in receipt["levels"].items():
            previous = self.previous_net["levels"][label]
            old = previous["passes"][1]["launcher"]["compiler_owned_inputs"]
            second = level["passes"][1]["launcher"]["compiler_owned_inputs"]
            old_carried = {name for name, module in old.items() if module["origin"] == "stage0"}
            carried = {name for name, module in second.items() if module["origin"] == "stage0"}
            require(old_carried - carried == set(self.transferred_modules) and carried <= old_carried
                    and (len(old_carried), len(carried)) == (self.previous_launcher_count,
                                                            self.carried_launcher_count),
                    "observed launcher lineage does not support the claimed module reduction")
            parent_outputs = self.parent_outputs()
            for name in self.transferred_modules:
                prior = old[name]
                current = second[name]
                require(prior["source_pins"] == current["source_pins"]
                        and prior["rust_sha256"] == current["rust_sha256"] == parent_outputs[name],
                        f"{name}: canonical field pins or emitted Rust differ from the prior receipt")
                current["previous_stage0_module"] = prior
            for name, expected_status in self.validator_modes.items():
                current = second[name]
                validation = level[self.validator_receipt_key][name]
                expected_output = old[name]["rust_sha256"] if not expected_status else sha256(b"")
                require(validation["argv"][0] == "project-validator-projector"
                        and validation["status"] == expected_status
                        and validation["stdin_sha256"] == current["source_pins"]["fields_sha256"]
                        and validation["stdout_sha256"] == expected_output, f"{name}: validator allowlist differs")
                calls = [call for call in self.producer_calls
                         if call["argv"][1:] == list(validation["argv"])
                         and call["executable"]["sha256"] == level["stage0_seed_elf_sha256"]
                         and call["stdin_sha256"] == validation["stdin_sha256"]
                         and call["stdout_sha256"] == expected_output
                         and call["stderr_sha256"] == sha256(b"") and call["exit"] == expected_status]
                require(len(calls) == 1, f"{name}: missing observed validator allowlist invocation")
                validation["executed_request"] = calls[0]

    def parent_outputs(self):
        return self.suite.PARENT_SCANNER_RUST_SHA256


if __name__ == "__main__":
    sys.exit(main(ScannerAcceptance, __doc__))
