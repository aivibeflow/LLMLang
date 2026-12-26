"""Restore the V15 comparison compiler from two cold bundles and observe its first self-projection gate."""

import argparse
import hashlib
from itertools import product
import json
from pathlib import Path
import re
import subprocess
from tempfile import TemporaryDirectory

from bootstrap_spg_framing_e2e import historical_package
from bootstrap_scalar_e2e import PACKAGES, COMPILER, COMPILER_BINDINGS, COMPILER_CONTRACT
from bootstrap_scalar_call_projection_e2e import field_spans, project
from bootstrap_scalar_recursive_validator_e2e import VALIDATOR_PROJECTORS
from bootstrap_spg_framing_e2e import field_bytes
from bootstrap_u149_projector_gate_e2e import LOWERER, STDLIB_ARCHIVE, function_hash, invoke
from stage0_kernel_e2e import emit, link_kernel, prepare_bundle, reject

CALL_PROJECTION_PINS = {
    "projector": "64e3911b7d6c8311a51622eae824ff5afd55ba5dd795e55428dd510db9013bd0",
    "field_reader": "d74cc35d3f9fd456f7b22395c5c273a73a082250aef8b1162da4ff2199bb75bc",
    "helper_recognizer": "a1109f16d71323ca0097f4150f6e8d7a6996835a260b3af8344a8ad4ae68e2d9",
    "operand_writer": "407de3000b6f5a0a1e18bc79a6453c7e61b51da63f3b01ddefb746bebfcc6690",
}


def load(package, name):
    return json.loads((package / f"{name}.json").read_text(encoding="utf-8"))


def digest(data):
    return hashlib.sha256(data).hexdigest()


def exact_frame(compiler):
    """Derive the self-projection frame and its leading archived link guard."""
    functions = {row["implHash"]: row for row in load(compiler, "functions")}
    signatures = {row["functionSignatureHash"]: row for row in load(compiler, "function_signatures")}
    key = VALIDATOR_PROJECTORS["row_projector"]
    row = functions[key]
    source = row["canonicalBody"]
    signature = signatures[row["functionSignatureHash"]]
    assert row["providedContractHash"] == COMPILER_CONTRACT
    fields = [key, source, row["providedContractHash"], row["functionSignatureHash"], row["arch"], row["os"],
              signature["functionSignatureHash"], signature["functionSignatureContent"]]
    body = functions[LOWERER]["canonicalBody"]
    guard = re.match(
        r'\s*\{\s*if links != b"([0-9a-f]{64})([0-9a-f]{64})"\s*\{'
        r'\s*return stdlib::to_vec\(b""\);\s*\}'
        r'\s*let \(header, is_main\) = match implementation\b',
        body,
    )
    assert guard is not None, "archived link guard no longer leads exact-row dispatch"
    assert guard[2] == STDLIB_ARCHIVE, "changed archived stdlib requirement"
    return (fields[0], fields[2], fields[3]), field_bytes([value.encode() for value in fields]), guard.groups()


def verify_call_projection_pins(compiler):
    functions = {row["implHash"]: row for row in load(compiler, "functions")}
    signatures = {row["functionSignatureHash"]: row["functionSignatureContent"]
                  for row in load(compiler, "function_signatures")}
    for pin in CALL_PROJECTION_PINS.values():
        row = functions[pin]
        signature = signatures[row["functionSignatureHash"]].replace('"&mut [U8]"', '&mut [U8]')
        assert row["providedContractHash"] == COMPILER_CONTRACT
        assert function_hash(signature, row["canonicalBody"].encode(), COMPILER_CONTRACT) == pin
    projector = functions[CALL_PROJECTION_PINS["projector"]]["canonicalBody"]
    for role in ("field_reader", "helper_recognizer", "operand_writer"):
        assert f'call("{CALL_PROJECTION_PINS[role]}", "{COMPILER_CONTRACT}",' in projector, role


def call_projection_fixture(helper_first, helper_op, caller_op, arg0, arg1):
    helper_id, caller_id, helper_contract, caller_contract, signature = (
        bytes([byte]) * 64 for byte in b"abcde"
    )
    helper = b"{ return left %c right; }" % helper_op
    names = (b"left", b"right")
    caller = b'{ let delta = call("%s", "%s", %s, %s); return delta %c 1_i32; }' % (
        helper_id, helper_contract, names[arg0], names[arg1], caller_op)
    helper_row = [helper_id, helper, helper_contract, signature, b"", b""]
    caller_row = [caller_id, caller, caller_contract, signature, b"", b""]
    rows = helper_row + caller_row if helper_first else caller_row + helper_row
    return rows + [signature, b"(left: I32, right: I32) -> I32"]


def call_projection_cases():
    parameters = b"p\x00\x00\x00\x00p\x01\x00\x00\x00"
    for order, helper_op, caller_op, arg0, arg1 in product(
        (True, False), b"+-*", b"+-*", (0, 1), (0, 1)
    ):
        fields = call_projection_fixture(order, helper_op, caller_op, arg0, arg1)
        data = field_bytes(fields)
        expected = (b"LSC\x00\x13LSW\x02" + parameters + bytes([helper_op, 0, 1, 0, 0])
                    + b"LSW\x02" + parameters + bytes([ord("C"), 0, arg0, arg1, 0])
                    + b"c\x00\x00\x00\x01" + bytes([caller_op, 2, 3, 0, 0]))
        yield (order, helper_op, caller_op, arg0, arg1), data, expected
        if (helper_op, caller_op, arg0, arg1) == (ord("+"), ord("-"), 1, 0):
            for name, changed in call_projection_rejections(order, fields, data):
                yield (order, name), changed, b""


def call_projection_rejections(helper_first, fields, data):
    helper, caller = (0, 6) if helper_first else (6, 0)
    changed_fields = {
        "helper implementation window": (helper, b"f" * 64),
        "helper contract window": (helper + 2, b"f" * 64),
        # The caller contract is deliberately distinct and is not the required contract.
        "caller body window": (caller + 1, fields[caller + 1].replace(b"c" * 64, b"d" * 64)),
        "duplicate implementation": (caller, fields[helper]),
        "no recognized helper": (helper + 1, fields[caller + 1]),
        "two recognized helpers": (caller + 1, fields[helper + 1]),
        "first signature pin mismatch": (3, b"f" * 64),
        "second signature pin mismatch": (9, b"f" * 64),
        "signature row pin mismatch": (12, b"f" * 64),
        "signature text mismatch": (13, fields[13] + b" "),
    }
    for index in (0, 2, 3, 6, 8, 9, 12):
        changed_fields[f"nonhex key {index}"] = (index, b"g" + fields[index][1:])
        changed_fields[f"short key {index}"] = (index, fields[index][:-1])
    for index in (4, 5, 10, 11):
        changed_fields[f"nonempty scope {index}"] = (index, b"x")
    probes = {"trailing field": data + field_bytes([b""])}
    for name, (index, value) in changed_fields.items():
        probes[name] = field_bytes(fields[:index] + [value] + fields[index + 1:])
    for index, span in enumerate(field_spans(data)):
        prefix = span.start - 4
        probes[f"oversized field {index}"] = data[:prefix] + b"\xff" * 4 + data[span.start:]
    probes.update((f"proper prefix {end}", data[:end]) for end in range(len(data)))
    for name, probe in probes.items():
        assert probe != data, name
        yield name, probe


def check_call_projection(artifact):
    frames = []
    rejected = 0
    for label, data, expected in call_projection_cases():
        try:
            actual = project(artifact, data, status=0 if expected else 1)
            assert actual == expected, (actual, expected)
        except AssertionError as error:
            raise AssertionError(label) from error
        if expected:
            frames.append(actual)
        else:
            rejected += 1
    return {"accepted": len(frames), "rejected": rejected, "frames_sha256": digest(b"".join(frames))}


def check_native(artifact, pins, links, frame):
    small = subprocess.run([artifact], input=b"LS1\x00c\x00\x00\x00\x07", capture_output=True, timeout=10)
    assert small.returncode == 0 and b"Some(" in small.stdout and not small.stderr, small
    truncated = subprocess.run([artifact], input=b"LS1\x00c\x00", capture_output=True, timeout=10)
    assert (truncated.returncode, truncated.stdout, truncated.stderr) == (1, b"", b""), truncated
    runner_directory = artifact.parent / "scalar"
    runner_directory.mkdir()
    runner = link_kernel(runner_directory, small.stdout + b"\nfn main() { assert_eq!(scalar(), Some(7)); }\n")
    subprocess.run([runner], check=True, timeout=10)
    invoke(artifact, pins + links, frame, 1)
    observed = invoke(artifact, pins + (links[0], STDLIB_ARCHIVE), frame, 0)
    assert b"fn project_row" in observed, observed[:240]
    return {"scalar_rust_sha256": digest(small.stdout), "exact_current_status": 1,
            "stale_metadata_control_rust_sha256": digest(observed),
            "call_projection": check_call_projection(artifact)}


def exercise(stage0, packages, work):
    compiler = historical_package(COMPILER) if packages == PACKAGES else packages / COMPILER
    pins, frame, expected_links = exact_frame(compiler)
    verify_call_projection_pins(compiler)
    bindings = [{"interface": name, "required_contract": COMPILER_CONTRACT, "implementation": identity}
                for name, identity in COMPILER_BINDINGS.items()]
    selection = {"entry_point": f"{COMPILER}.main", "bindings": bindings}
    builds = {}
    for level in (0, 3):
        run = work / f"o{level}"
        run.mkdir()
        bundle = run / "bundle"
        index = prepare_bundle(bundle, compiler, packages=packages)
        path = run / "binding-selection.json"
        if level == 0:
            wrong = {**bindings[0], "implementation": "f" * 64}
            path.write_text(json.dumps({**selection, "bindings": [wrong, *bindings[1:]]}), encoding="utf-8")
            reject(stage0, bundle, index, b"selected binding pin mismatch", "--binding-selection", path)
        ordered = bindings if level == 0 else list(reversed(bindings))
        path.write_text(json.dumps({**selection, "bindings": ordered}), encoding="utf-8")
        emitted = emit(stage0, bundle, index, "--binding-selection", path)
        assert emitted.returncode == 0 and emitted.stdout and not emitted.stderr, emitted.stderr
        binary = link_kernel(run, emitted.stdout, level=level)
        dependencies = {dep["path"]: dep["snapshot_id"] for dep in index["dependencies"]}
        links = dependencies["builtin"], dependencies["stdlib"]
        for name, selected in zip(("builtin", "stdlib"), links, strict=True):
            assert selected == load(packages / name, "package")["snapshot_id"], name
        differences = [
            name for name, expected, selected
            in zip(("builtin", "stdlib"), expected_links, links, strict=True)
            if expected != selected
        ]
        assert differences == ["stdlib"], (expected_links, links, differences)
        builds[str(level)] = {"rust_sha256": digest(emitted.stdout), "dependencies": dependencies,
                             "checks": check_native(binary, pins, links, frame)}
    assert builds["0"] == builds["3"], builds
    return {"compiler": load(compiler, "package")["snapshot_id"], "frame_sha256": digest(frame),
            "stage0_sha256": digest(stage0.read_bytes()), "call_projection_pins": CALL_PROJECTION_PINS,
            "builds": builds}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stage0", type=Path)
    parser.add_argument("--packages", type=Path, required=True)
    args = parser.parse_args()
    with TemporaryDirectory(prefix="llmlang-bootstrap-cold-boundary-") as work:
        print(json.dumps(exercise(args.stage0.resolve(strict=True), args.packages.resolve(strict=True),
                                  Path(work)), sort_keys=True))


if __name__ == "__main__":
    main()
