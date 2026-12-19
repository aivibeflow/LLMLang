"""Generate a bounded, exact-row lane for the current bootstrap lowerer."""

from dataclasses import dataclass
import hashlib
from pathlib import Path
import subprocess
import sys

from bootstrap_scalar_own_frame_loop_e2e import emit
from bootstrap_spg_framing_e2e import field_bytes
from bootstrap_u149_projector_gate_e2e import LOWERER, function_hash
from stage0_kernel_e2e import link_kernel

TOOLS = Path(__file__).resolve().parents[4] / "tools" / "bootstrap"
sys.path[:0] = [str(TOOLS), str(TOOLS.parent)]
import v24_full_lowerer_admission as admission
import v24_full_lowerer_rewrite as rewrite
from v24_link_closure import exact_bytes, named_span


LAUNCHER = "217293a4911d3d5bcfe8c4a41fb16c094b2bee96d389962f8b321f7a29d733ac"
SIGNATURE = "(input: ByteSlice) -> ByteVec"
PROBE_LIMIT = admission.ROW_BYTES + 1


def byte_literal(data):
    def escaped(byte):
        if byte in (34, 92):
            return "\\" + chr(byte)
        if 32 <= byte < 127:
            return chr(byte)
        return f"\\x{byte:02x}"
    return 'b"' + "".join(map(escaped, data)) + '"'


def replace_once(source, old, new):
    assert source.count(old) == 1, old
    return source.replace(old, new, 1)


@dataclass(frozen=True)
class LowererSelection:
    implementation: str
    links: tuple[str, str]
    frame: bytes

    @classmethod
    def current(cls, row, body, implementation, links):
        assert row["implHash"] == LOWERER
        assert (row["providedContractHash"], row["functionSignatureHash"], row["arch"], row["os"]) == (
            admission.CONTRACT, admission.SIGNATURE, "", "",
        )
        assert function_hash(admission.SIGNATURE_TEXT, body.encode(), admission.CONTRACT) == implementation
        fields = (implementation, body, admission.CONTRACT, admission.SIGNATURE,
                  "", "", admission.SIGNATURE, admission.SIGNATURE_TEXT)
        frame = field_bytes([value.encode() for value in fields])
        assert len(body.encode()) == admission.BODY_BYTES and len(frame) == admission.ROW_BYTES
        return cls(implementation, links, frame)

    @property
    def pins(self):
        return (self.implementation, admission.CONTRACT, admission.SIGNATURE, *self.links)

    def authored_body(self):
        # The existing scoped lexer consumes a frame only after the full
        # byte comparison. Its inputs come from the verified current row.
        lowering = rewrite.LOWER.replace("@SIGNATURE@", '"' + admission.SIGNATURE_TEXT + '"')
        lowering = lowering.replace("@VEC@", rewrite.STD_VEC).replace("@EXTEND@", rewrite.STD_EXTEND)
        for slot, pin in zip((3, 4, 5), self.pins):
            lowering = lowering.replace(f"&args[{slot}][..]", byte_literal(pin.encode()))
        lowering = lowering.replace("return 1;", 'return stdlib::to_vec(b"");')
        assert "args[" not in lowering and "@" not in lowering
        return (
            "{\n"
            "    let used = slice::len(input);\n"
            f"    if used != {len(self.frame)} || input != {byte_literal(self.frame)} {{\n"
            '        return stdlib::to_vec(b"");\n'
            "    }\n"
            + lowering
            + "    output\n}\n"
        )

    def entry_body(self, body, helper):
        # Only the exact full-lowerer selection is entitled to the larger
        # read window. All other modes retain their original limits.
        stdin = "    let mut input = match stdlib :: io :: stdin ()"
        full = f'    let full_lowerer = mode == 11 && &args[1][..] == b"{self.implementation}";\n'
        bad = " || ".join(f'&args[{index}][..] != b"{pin}"' for index, pin in enumerate(self.pins[1:], 2))
        full += f"    if full_lowerer && ({bad}) {{ return 1; }}\n"
        body = replace_once(body, stdin, full + stdin)
        body = replace_once(body, "[0_u8; 98305]", f"[0_u8; {PROBE_LIMIT}]")
        body = replace_once(body, "11 => 98305,", f"11 if full_lowerer => {PROBE_LIMIT}, 11 => 98305,")
        body = replace_once(body, "    if mode >= 4 {",
                            f'    if full_lowerer {{ call("{helper}", "{admission.CONTRACT}", bytes) }} else if mode >= 4 {{')
        return body

    def execute(self, artifact, seed_rust, observed, current_entry, projector, *, work, level):
        assert observed == self.frame
        project = "project-launcher-projector"
        lowered = emit(artifact, project, self.pins, observed)
        symbol = "llmlang_source_" + self.implementation
        span = named_span(seed_rust, symbol)
        expected = exact_bytes(seed_rust, span)
        assert lowered.rstrip() == expected, (len(lowered), len(expected), hashlib.sha256(lowered).hexdigest())

        # One byte tests the overflow probe at the resource boundary.
        # Change a frame length without changing its total physical size.
        bad_length = observed[:68] + (admission.BODY_BYTES - 1).to_bytes(4, "little") + observed[72:]
        body_start = 72
        bad_frame = observed[:body_start] + bytes([observed[body_start] ^ 1]) + observed[body_start + 1:]
        for rejected in (observed[:-1], bad_length, bad_frame, observed + b"\0"):
            emit(artifact, project, self.pins, rejected, status=1)
        emit(artifact, "project-validator-projector", self.pins, observed, status=1)
        for index, pin in enumerate(self.pins):
            other = ("1" if pin[0] == "0" else "0") + pin[1:]
            emit(artifact, project, (*self.pins[:index], other, *self.pins[index + 1:]), observed, status=1)
        # Link with the lowerer emitted by Stage 1. Other compiler modules
        # still come from the cold seed, so this is a partial second stage.
        start, _, end = span
        hybrid_source = seed_rust[:start] + lowered.rstrip() + seed_rust[end:]
        work.mkdir()
        hybrid = link_kernel(work, hybrid_source, level=level)
        assert emit(hybrid, project, self.pins, observed) == lowered
        projector_pins, projector_frame, projector_rust = projector
        assert emit(hybrid, "project-validator-projector", (*projector_pins, *self.links),
                    projector_frame) == projector_rust

        # Try the actual regenerated entry source from the same cold
        # publication. Full assembly needs this module as well.
        entry_pins, entry_frame = current_entry
        first = subprocess.run([hybrid, project, *entry_pins, *self.links], input=entry_frame,
                               capture_output=True, timeout=10, check=False)
        assert not first.stderr and first.returncode in (0, 1), first
        assert bool(first.stdout) == (first.returncode == 0)
        return {"frame_bytes": len(observed), "frame_sha256": hashlib.sha256(observed).hexdigest(),
                "lowered_rust_sha256": hashlib.sha256(lowered).hexdigest(),
                "entry_impl_hash": entry_pins[0], "entry_frame_bytes": len(entry_frame),
                "entry_projection_status": first.returncode}
