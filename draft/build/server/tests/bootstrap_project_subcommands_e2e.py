"""Run the shipped launcher's projection subcommands on exact compiler rows."""

import argparse
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from bootstrap_spg_framing_e2e import historical_package
from bootstrap_scalar_e2e import COMPILER, COMPILER_BINDINGS, COMPILER_CONTRACT, PACKAGES
from bootstrap_scalar_own_frame_loop_e2e import emit as project
from bootstrap_spg_framing_e2e import field_bytes
from stage0_kernel_e2e import emit, link_kernel, prepare_bundle

CAPACITY = "5209a0ce2db345ef13c44c84f1e1237b682b60036da2162b67f29a4a9338be90"
OFFSET = "40241c204762e55e99cf2df233668edabb2bb669f8d7d4f87aa52c7fdc827139"
CAPACITY_LSX = bytes.fromhex("4c535802700000000070010000003c010000006202060000630000000072040000006300000001")


def emit_compiler(stage0, work):
    bundle = work / "bundle"
    index = prepare_bundle(bundle, historical_package(COMPILER))
    selection = work / "bindings.json"
    selection.write_text(json.dumps({
        "entry_point": f"{COMPILER}.main",
        "bindings": [{"interface": name, "implementation": pin, "required_contract": COMPILER_CONTRACT}
                     for name, pin in COMPILER_BINDINGS.items()],
    }), encoding="utf-8")
    output = emit(stage0, bundle, index, "--binding-selection", selection)
    assert (output.returncode, output.stderr) == (0, b""), output.stderr
    return output.stdout


def exercise(stage0, work):
    compiler = historical_package(COMPILER)
    rows = {row["implHash"]: row for row in json.loads((compiler / "functions.json").read_bytes())}
    signatures = {row["functionSignatureHash"]: row["functionSignatureContent"]
                  for row in json.loads((compiler / "function_signatures.json").read_bytes())}

    def frame(impl):
        row = rows[impl]
        sig = row["functionSignatureHash"]
        pins = (impl, row["providedContractHash"], sig)
        fields = (impl, row["canonicalBody"], pins[1], sig, row["arch"], row["os"], sig, signatures[sig])
        return pins, field_bytes([field.encode() for field in fields])

    capacity_pins, capacity_frame = frame(CAPACITY)
    offset_pins, offset_frame = frame(OFFSET)
    outputs = []
    for level in (0, 3):
        cold = work / f"o{level}"
        emitted = emit_compiler(stage0, cold)
        launcher = link_kernel(cold, emitted, level=level)
        guard = project(launcher, "project-guard", capacity_pins, capacity_frame)
        assert guard == CAPACITY_LSX, guard
        offset = project(launcher, "project-helper", offset_pins, offset_frame)
        for mode, pins, data in (("project-guard", capacity_pins, capacity_frame),
                                 ("project-helper", offset_pins, offset_frame)):
            project(launcher, mode, pins, data[:-1], status=1)
            project(launcher, mode, (pins[0], "0" * 64, pins[2]), data, status=1)
        symbol = f"pinned_{offset_pins[0]}_{offset_pins[1]}"
        runner = offset + f"""
fn main() {{
    for index in (-2..=257).chain([i32::MIN, i32::MAX]) {{
        let expected = if (0..=255).contains(&index) {{ 4 + 5 * index }} else {{ -1 }};
        assert_eq!({symbol}(index), Some(expected));
    }}
}}
""".encode()
        helper = cold / "helper"
        helper.mkdir()
        subprocess.run([link_kernel(helper, runner, level=level)], check=True, timeout=10)
        outputs.append((emitted, guard, offset))
    assert outputs[0] == outputs[1]
    print(f"Shipped {COMPILER}.main: project-guard emitted {len(CAPACITY_LSX)} bytes "
          "and project-helper matched the offset oracle at O0/O3.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stage0", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-project-subcommands-") as work:
        exercise(args.stage0.resolve(strict=True), Path(work))
