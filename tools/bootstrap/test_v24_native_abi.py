"""Exercise the typed ABI and current-run capture boundaries."""

from hashlib import sha256
import json
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from bootstrap_conformance import BootstrapError
from clean_live_gate import LIVE, TESTS
from v24_fresh_frontend import check_capture_origin
from v24_native_abi import FALLIBLE_I32, RUN_FRAME, scanner_header


class V24NativeABITest(unittest.TestCase):
    def test_canonical_scalar_and_byte_types(self):
        impl = "c" * 64
        self.assertEqual(scanner_header(impl, '(input: ByteSlice, result: "&mut [U8]") -> Bool'),
                         f"fn llmlang_source_{impl} (input : & [u8] , result : & mut [u8]) -> bool ")
        self.assertIn("pub fn ", scanner_header(RUN_FRAME, "() -> U8"))
        self.assertIn("Result < I32 , LlmlangError >",
                      scanner_header(next(iter(FALLIBLE_I32)), "(index: I32) -> I32"))

    def test_rust_and_evaluator_cannot_be_abi_type_data(self):
        for invalid in ("(input: ByteSlice) -> ByteVec { panic!() }",
                        '(input: "eval(host_code)") -> ByteVec',
                        "(value: ByteSlice, value: ByteSlice) -> ByteVec"):
            with self.subTest(signature=invalid):
                with self.assertRaises(BootstrapError):
                    scanner_header("c" * 64, invalid)

    def test_old_or_replayed_capture_cannot_be_fresh(self):
        with TemporaryDirectory() as folder:
            root = Path(folder).resolve()
            live, captures, host = root / "live-cycle.json", root / "live-captures", root / "carrier/authored.rs"
            with self.assertRaisesRegex(BootstrapError, "fresh clean-run capture provenance missing"):
                check_capture_origin(root, live, captures, host)
            self.assertEqual(check_capture_origin(root, live, captures, host, replay=True),
                             {"kind": "explicit-replay"})
            live.write_text("{}")
            (root / "live-capture-provenance.json").write_text(json.dumps(
                {"scope": "adr016-clean-live-capture", "root": "/earlier-run", "command": {}}))
            with self.assertRaisesRegex(BootstrapError, "belong to another clean run"):
                check_capture_origin(root, live, captures, host)

    def test_current_live_command_can_seal_its_capture(self):
        with TemporaryDirectory() as folder:
            root = Path(folder).resolve()
            live, captures, host = root / "live-cycle.json", root / "live-captures", root / "host.rs"
            hashes = {"producer-O0-1.rs": "source-hash"}
            live.write_text(json.dumps({"hello_capture": hashes}))
            host.write_bytes(b"physically checked elsewhere")
            for stream in ("stdout", "stderr"):
                (root / f"live-two-pass.{stream}").write_bytes(b"")
            command = {"step": "live-two-pass", "cwd": str(root / "live-source"),
                       "argv": ["/usr/bin/python3", "-B",
                                str(root / "live-source" / TESTS / "bootstrap_scalar_net_projection_e2e.py"),
                                "--receipt", str(live), "--capture-directory", str(captures)],
                       **{f"{stream}_sha256": sha256(b"").hexdigest() for stream in ("stdout", "stderr")}}
            stamp = {"scope": "adr016-clean-live-capture", "root": str(root), "suite_revision": LIVE,
                     "live_receipt_sha256": sha256(live.read_bytes()).hexdigest(), "captures": str(captures),
                     "capture_hashes": hashes,
                     "host_sha_source_sha256": sha256(host.read_bytes()).hexdigest(), "command": command}
            path = root / "live-capture-provenance.json"
            path.write_text(json.dumps(stamp))
            self.assertEqual(check_capture_origin(root, live, captures, host),
                             {"kind": "fresh-clean-run", "receipt_sha256": sha256(path.read_bytes()).hexdigest()})
            command["argv"][-1] = "/earlier/live-captures"
            path.write_text(json.dumps(stamp))
            with self.assertRaisesRegex(BootstrapError, "belong to another clean run"):
                check_capture_origin(root, live, captures, host)
