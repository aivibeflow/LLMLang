"""Check the proof receipt independently from the native launch smoke."""

import copy
import json
from pathlib import Path
import unittest
from unittest.mock import patch

from bootstrap import native_provider_proof as proof
from bootstrap.native_package_to_rust import sha256
from bootstrap_conformance import BootstrapError, input_files


class ProviderProofControls(unittest.TestCase):
    def setUp(self):
        self.pins = json.loads((proof.FIXTURE / "pins.json").read_bytes())
        self.package = proof.FIXTURE / "package"
        self.reader, self.kernel = Path("/native/reader"), Path("/native/kernel")
        self.rust = b"Rust verification fixture\n"
        self.pins["rust_sha256"] = sha256(self.rust)
        impl, contract, signature = (self.pins[key] for key in
                                    ("implementation_pin", "contract_pin", "signature_pin"))
        private = "/private/package"
        args = [
            [str(self.reader), "package", private],
            [str(self.reader), "snapshot", private, self.pins["snapshot_id"]],
            [str(self.reader), "resolve", private, self.pins["interface"]],
            [str(self.reader), "selected-fields", private, self.pins["interface"], self.pins["snapshot_id"],
             impl, contract, signature],
            [str(self.kernel), "project-guard", impl, contract, signature],
            [str(self.kernel)],
        ]
        steps = ["package", "snapshot", "resolve", "selected-fields", "project-guard", "emit-rust"]
        commands = [{"name": name, "argv": argv, "exit": 0, "stderr_sha256": sha256(b"")}
                    for name, argv in zip(steps, args)]
        commands[2]["stdout_sha256"] = sha256(f"{impl}\n{contract}\n".encode("ascii"))
        commands[3]["stdout_sha256"] = commands[4]["stdin_sha256"] = self.pins["fields_sha256"]
        commands[4]["stdout_sha256"] = commands[5]["stdin_sha256"] = sha256(b"LSX")
        commands[5]["stdout_sha256"] = sha256(self.rust)
        self.receipt = {
            "scope": "native-guard-package-to-rust", **self.pins, "package": str(self.package),
            "package_files": input_files(self.package),
            "artifacts": {"reader": {"path": str(self.reader)}, "kernel": {"path": str(self.kernel)}},
            "commands": commands,
        }

    def verify(self, receipt):
        with patch.object(proof, "native_artifact", side_effect=lambda path: {"path": str(path)}):
            proof.verify_receipt(receipt, self.pins, self.package, self.reader, self.kernel, self.rust)

    def test_rejects_different_signature_in_native_call(self):
        self.verify(self.receipt)
        altered = copy.deepcopy(self.receipt)
        altered["commands"][4]["argv"][-1] = "0" * 64
        with self.assertRaisesRegex(BootstrapError, "different arguments"):
            self.verify(altered)

    def test_rejects_projector_input_different_from_export(self):
        altered = copy.deepcopy(self.receipt)
        altered["commands"][4]["stdin_sha256"] = sha256(b"changed")
        with self.assertRaisesRegex(BootstrapError, "exported fields differ"):
            self.verify(altered)

    def test_rejects_different_executable_in_receipt(self):
        altered = copy.deepcopy(self.receipt)
        altered["artifacts"]["reader"]["path"] = "/another/reader"
        with self.assertRaisesRegex(BootstrapError, "executable identities differ"):
            self.verify(altered)

    def test_rejects_changed_lsx_even_when_both_stages_agree(self):
        self.pins["lsx_sha256"] = sha256(b"LSX")
        self.verify(self.receipt)
        altered = copy.deepcopy(self.receipt)
        changed = sha256(b"LSX different")
        altered["commands"][4]["stdout_sha256"] = altered["commands"][5]["stdin_sha256"] = changed
        with self.assertRaisesRegex(BootstrapError, "LSX bytes differ"):
            self.verify(altered)

    def test_saved_launch_receipt_requires_launcher_for_emission(self):
        launcher = Path("/native/launcher")
        receipt = copy.deepcopy(self.receipt)
        receipt["scope"] = "native-guard-saved-launch-package-to-rust"
        receipt["artifacts"]["launcher"] = {"path": str(launcher)}
        receipt["commands"][5]["argv"] = [str(launcher)]
        with patch.object(proof, "native_artifact", side_effect=lambda path: {"path": str(path)}):
            proof.verify_receipt(receipt, self.pins, self.package, self.reader, self.kernel, self.rust, launcher)
            receipt["commands"][5]["argv"] = [str(self.kernel)]
            with self.assertRaisesRegex(BootstrapError, "different arguments"):
                proof.verify_receipt(receipt, self.pins, self.package, self.reader, self.kernel, self.rust, launcher)
