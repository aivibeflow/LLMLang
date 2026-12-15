"""Restore the shipped compiler from two cold bundles and observe its first self-projection gate."""

import argparse
import hashlib
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from bootstrap_scalar_e2e import COMPILER, COMPILER_BINDINGS, COMPILER_CONTRACT
from bootstrap_scalar_recursive_validator_e2e import VALIDATOR_PROJECTORS
from bootstrap_spg_framing_e2e import field_bytes
from bootstrap_u149_projector_gate_e2e import LOWERER, STDLIB_ARCHIVE, invoke
from stage0_kernel_e2e import emit, link_kernel, prepare_bundle, reject


def load(package, name):
    return json.loads((package / f"{name}.json").read_text(encoding="utf-8"))


def digest(data):
    return hashlib.sha256(data).hexdigest()


def exact_frame(compiler):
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
    assert body.index("if links !=") < body.index("match implementation")
    assert STDLIB_ARCHIVE in body
    return (fields[0], fields[2], fields[3]), field_bytes([value.encode() for value in fields])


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
            "stale_metadata_control_rust_sha256": digest(observed)}


def exercise(stage0, packages, work):
    compiler = packages / COMPILER
    pins, frame = exact_frame(compiler)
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
        builds[str(level)] = {"rust_sha256": digest(emitted.stdout), "dependencies": dependencies,
                             "checks": check_native(binary, pins, links, frame)}
    assert builds["0"] == builds["3"], builds
    return {"compiler": load(compiler, "package")["snapshot_id"], "frame_sha256": digest(frame),
            "stage0_sha256": digest(stage0.read_bytes()), "builds": builds}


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
