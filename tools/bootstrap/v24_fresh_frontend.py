"""Prepare and check the v24 front end from the enclosing clean run's outputs."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import subprocess
from types import SimpleNamespace

from bootstrap_conformance import Run, digest, native_artifact, require
from clean_live_gate import LIVE, TESTS
from v24_native_abi import load_native_abi
from package_suite_receipt import EMPTY_SHA256, PACKAGES, artifact, emission
from v24_clean_gate import DEPENDENCIES, FRONTEND, PACKAGE, package_inputs, source_archive


ROLES = {"gate": "route_gate", "exporter": "spg_exporter", "admission": "row_admission"}
COMMAND = "project-v24-front-end-policy"
CRYPTO_SHA256 = "a4e00ad0bb09d820ba5c41672567e965d4ca03153f7842751ef243355a569805"


def checker_frames(run, checkout, live):
    """Read only two frozen source records as compatibility-control inputs."""
    files = source_archive(checkout, run.environment, "draft/packages", (PACKAGE,))
    functions = {item["implHash"]: item for item in json.loads(files[f"{PACKAGE}/functions.json"])}
    signatures = {item["functionSignatureHash"]: item["functionSignatureContent"]
                  for item in json.loads(files[f"{PACKAGE}/function_signatures.json"])}
    for name in ("active-checker", "checker-rewriter"):
        item = live["authenticated_source_rows"][name]
        impl, contract, signature, *_ = item["pins"]
        row = functions[impl]
        require((row["providedContractHash"], row["functionSignatureHash"]) == (contract, signature),
                "wrong frozen compatibility control")
        parts = (impl, row["canonicalBody"], contract, signature, row["arch"], row["os"],
                 signature, signatures[signature])
        encoded = [value.encode() for value in parts]
        frame = b"".join(len(value).to_bytes(4, "little") + value for value in encoded)
        require(len(frame) == item["framed_bytes"] and sha256(frame).hexdigest() == item["framed_row_sha256"],
                "compatibility control differs from this live run")
        (run.root / f"{name}.frame").write_bytes(frame)


def check_capture(root, live):
    capture = root / "live-captures"
    files = live["hello_capture"]
    require(files.keys() == {entry.name for entry in capture.iterdir()}
            and all(digest(artifact(root, capture / name)) == pin for name, pin in files.items()),
            "front-end captures differ from the enclosing live proof")
    return capture



def check_capture_origin(root, live_path, captures, host_source, *, replay=False):
    if replay:
        return {"kind": "explicit-replay"}
    expected = root / "live-capture-provenance.json"
    require(expected.exists(), "fresh clean-run capture provenance missing; use --replay for comparison")
    path = artifact(root, expected)
    stamp = json.loads(path.read_bytes())
    live = json.loads(live_path.read_bytes())
    command = stamp["command"]
    expected_source = root / "live-source"
    require(stamp["scope"] == "adr016-clean-live-capture" and stamp["root"] == str(root)
            and stamp["suite_revision"] == LIVE and stamp["live_receipt_sha256"] == digest(live_path)
            and stamp["captures"] == str(captures) and stamp["capture_hashes"] == live["hello_capture"]
            and stamp["host_sha_source_sha256"] == digest(host_source)
            and command["step"] == "live-two-pass" and command["cwd"] == str(expected_source)
            and command["argv"][2] == str(expected_source / TESTS / "bootstrap_scalar_net_projection_e2e.py")
            and all(command["argv"][command["argv"].index(flag) + 1] == str(value)
                    for flag, value in (("--receipt", live_path), ("--capture-directory", captures))),
            "live producer command or captures belong to another clean run")
    require(all(digest(artifact(root, root / f"live-two-pass.{stream}")) == command[f"{stream}_sha256"]
                for stream in ("stdout", "stderr")), "fresh live producer logs differ")
    return {"kind": "fresh-clean-run", "receipt_sha256": digest(path)}


def check_frontend(root, report, live_path):
    """Require the gate lineage and actual same-run emissions, including link omission."""
    path = artifact(root, report)
    proof = json.loads(path.read_bytes())
    require(proof["kind"] == "adr016-v24-front-end-regeneration"
            and proof["live_receipt_sha256"] == digest(artifact(root, live_path)),
            "front-end proof does not belong to this live run")
    live = json.loads(live_path.read_bytes())
    require(set(proof["stages"]) == set(proof["gate_warmups"]) == {"O0", "O3"},
            "missing front-end optimization levels")
    rows = {item["role"]: item for item in proof["policy_rows"]}
    require(len(proof["policy_rows"]) == len(rows) == 3 and rows.keys() == ROLES.keys()
            and all(row["argv"][0] == COMMAND for row in rows.values()),
            "unexpected front-end policy identity")
    commands = {item["name"]: item for item in proof["commands"]}
    require(len(commands) == len(proof["commands"]), "duplicate front-end command")
    result = {}
    previous_modules = None
    for level, stages in proof["stages"].items():
        require([step["generation"] for step in stages] == [1, 2], "missing front-end generation")
        warmup = proof["gate_warmups"][level]
        require(warmup["kind"] == "single_archived_rewriter_warmup" and warmup["executable_removed"] is True
                and not (path.parent / f"warmup-{level}").exists()
                and warmup["body_sha256"] == rows["gate"]["body_sha256"],
                "front-end warmup was carried beyond preparation")
        origin = {"kind": "warmup", "producer_elf_sha256": warmup["compiler_elf_sha256"]}
        gate_sha = warmup["rust_sha256"]
        result[level] = []
        for stage, measured in zip(stages, live["levels"][level]["passes"], strict=True):
            generation = stage["generation"]
            label = f"{level}-pass{generation}"
            require(stage["input_gate_origin"] == origin and stage["linked_gate_rust_sha256"] == gate_sha,
                    f"{label}: carried prepared route gate after warmup or wrong producer")
            require(stage["full_capture_rust_sha256"] == measured["producer"]["assembled_rust_sha256"],
                    f"{label}: wrong enclosing measured producer capture")
            producer = artifact(root, path.parent / f"producer-{label}")
            source = artifact(root, producer.with_suffix(".rs"))
            require(native_artifact(producer)["sha256"] == stage["producer_elf_sha256"]
                    and digest(source) == stage["full_extended_producer_sha256"],
                    f"{label}: wrong linked front-end producer")
            omit = commands[f"link-omit-route-{label}"]
            require(stage["route_gate_omission_refused"] is True and omit["exit"] == 1
                    and b"front_end_policy_gate" in artifact(root, path.parent / f"{omit['name']}.stderr").read_bytes(),
                    f"{label}: route gate omission did not fail closed")
            require(generation == 1 or stage["wrong_gate_trust_refused"] is True,
                    f"{label}: wrong gate descriptor was accepted")
            modules = {}
            for role, linked_role in ROLES.items():
                record = commands[f"emit-{role}-{label}"]
                frame = artifact(root, path.parent / f"{role}-{label}.frame")
                require(record["stdin"] == {"path": str(frame), "sha256": digest(frame)}
                        and digest(frame) == rows[role]["frame_sha256"],
                        f"{label}/{role}: wrong canonical policy row")
                raw = emission(path.parent, record, [str(producer), *rows[role]["argv"]])
                sha = sha256(raw).hexdigest()
                for control in ("wrong-operation", "implementation"):
                    refused = commands[f"{role}-{control}-{label}"]
                    require(refused["argv"][0] == str(producer) and refused["exit"] == 1
                            and refused["stdout_sha256"] == refused["stderr_sha256"] == EMPTY_SHA256
                            and all(not artifact(root, path.parent / f"{refused['name']}.{stream}").stat().st_size
                                    for stream in ("stdout", "stderr")),
                            f"{label}/{role}: failed identity or operation control")
                if role == "gate":
                    gate = artifact(root, path.parent / label / "route-gate-definition.rs")
                    require(sha == stage["emitted_gate_rust_sha256"] == gate_sha
                            and gate.read_bytes() == raw and source.read_bytes().count(raw) == 1,
                            f"{label}: gate output differs from the linked module")
                modules[linked_role] = sha
            if previous_modules is None:
                previous_modules = modules
            require(modules == previous_modules, f"{label}: front-end byte parity differs")
            result[level].append({"producer_elf_sha256": stage["producer_elf_sha256"], "modules": modules})
            origin = {"kind": "measured_public_producer", "generation": generation,
                      "producer_elf_sha256": stage["producer_elf_sha256"]}
            gate_sha = stage["emitted_gate_rust_sha256"]
    return {"sha256": digest(path), "levels": result}



def seal_inputs(root, checkout, env):
    def git(repo, *argv):
        return subprocess.check_output(["/usr/bin/git", "-C", repo, *argv], env=env, text=True).strip()

    plan = package_inputs(checkout, git, env)
    for label, base, names, expected in (
        ("v24-input", "draft/packages", (PACKAGE, *DEPENDENCIES), plan["files"]),
        ("examples", "draft/examples", PACKAGES, plan["example_files"]),
    ):
        destination = root / label
        destination.mkdir()
        files = source_archive(checkout, env, base, names)
        require({key: sha256(value).hexdigest() for key, value in files.items()} == expected,
                f"{label} bytes differ from the frozen source inventory")
        for relative, data in files.items():
            path = destination / relative
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
    abi = root / "v24-abi.json"
    with abi.open("x", encoding="utf-8") as stream:
        json.dump(plan["abi"], stream, indent=2, sort_keys=True)
        stream.write("\n")
    _, host_source, native = load_native_abi(root, plan)
    with (root / "v24-host-primitives.rs").open("xb") as stream:
        stream.write(host_source)
    return native


def check_tool_source(checkout, module, relative):
    expected = subprocess.check_output(["/usr/bin/git", "-C", checkout, "show", f"{FRONTEND}:{relative}"])
    require(Path(module.__file__).read_bytes() == expected, f"front-end tool differs from {FRONTEND}: {relative}")


def support_preparation(run, frontend, own, args, captures, live):
    """Build the archived-rewriter-shaped handoff from this run's measured sources."""
    levels = {}
    for opt in (0, 3):
        level = f"O{opt}"
        producer = live["levels"][level]["passes"][0]["producer"]
        capture = captures / f"producer-{level}-1.rs"
        require(digest(capture) == producer["assembled_rust_sha256"], f"{level}: wrong preparation capture")
        origin = producer["compiler_owned_inputs"]["lower_authenticated_source"]
        definition = own.exact_component(capture.read_bytes(), b"fn lower_authenticated_source(", origin["rust_sha256"])
        source = run.root / f"rewriter-{level}.rs"
        source.write_bytes(own.REWRITER_WRAPPER + definition + b"\n")
        executable = source.with_suffix("")
        frontend.link(run, args, source, executable, opt)
        levels[level] = {"rewriter_elf_sha256": native_artifact(executable)["sha256"],
                         "capture_sha256": digest(capture), "component": origin}
    return levels

def prepare(args):
    # This module is invoked with the exact frontend checkout’s tools directory
    # first on sys.path. It consumes only the enclosing run’s live outputs.
    from unittest.mock import patch
    from bootstrap import hello_stage_cycle as cycle
    import v24_frontend_regeneration as frontend
    import v24_own_package as own

    check_tool_source(args.checkout, own, "tools/bootstrap/v24_own_package.py")
    check_tool_source(args.checkout, frontend, "tools/bootstrap/v24_frontend_regeneration.py")
    check_tool_source(args.checkout, cycle, "tools/bootstrap/hello_stage_cycle.py")
    root = args.run_root.resolve(strict=True)
    live_path = artifact(root, root / "live-cycle.json")
    live = json.loads(live_path.read_bytes())
    captures = check_capture(root, live)
    host_source = artifact(root, root / "carrier/authored.rs")
    capture_origin = check_capture_origin(root, live_path, captures, host_source, replay=args.replay)
    host_sha = digest(host_source)
    require(host_sha == frontend.HOST_SHA_SOURCE
            and all(item["authored_lowerer_carrier"]["reader_sha_source_rust_sha256"] == host_sha
                    for item in live["levels"].values()), "wrong same-run host SHA implementation")
    require(digest(args.crypto) == CRYPTO_SHA256, "wrong pinned runtime SHA primitive")
    prep = Run(root / "v24-frontend-inputs", root / "v24-frontend-inputs")
    native_abi = seal_inputs(root, args.checkout, prep.environment)
    checker_frames(prep, args.checkout, live)
    archives = {f"O{level}": digest(cycle.sha_archive(prep, SimpleNamespace(
        sha_rust=host_source, rustc=args.rustc), level)) for level in (0, 3)}
    manifest = prep.root / "fresh-frontend-inputs.json"
    manifest.write_text(json.dumps({"scope": "adr016-v24-same-run-front-end-inputs", "frontend_revision": FRONTEND,
                                    "input_pins": {"cycle_receipt": digest(live_path), "sha_rust": host_sha,
                                                   "rustc": digest(args.rustc), "linker": digest(args.linker)},
                                    "sha_archives": archives, "preparation_commands": prep.commands},
                                   indent=2) + "\n", encoding="utf-8")
    # The pinned runner originally consumed these three pins through its suite
    # receipt parameter. No suite executions or historical artifacts are inputs.
    with patch.object(frontend, "SHA_ARCHIVES", archives):
        frontend.verify(SimpleNamespace(
            checkout=args.checkout, output=root / "v24-frontend", live_receipt=live_path,
            live_receipt_sha256=digest(live_path), suite_receipt=manifest, suite_receipt_sha256=digest(manifest),
            captures=captures, suite=prep.root, rustc=args.rustc, linker=args.linker,
            crypto=args.crypto, crypto_sha256=CRYPTO_SHA256))
    path = root / "v24-frontend/v24-front-end-regeneration.json"
    proof = json.loads(path.read_bytes())
    require(proof["suite_receipt_sha256"] == digest(manifest)
            and all(stage["sha_archive_sha256"] == archives[level]
                    for level, stages in proof["stages"].items() for stage in stages),
            "front-end did not use its fresh prepared host inputs")
    checked = check_frontend(root, path, live_path)
    checked["abi_sha256"] = native_abi["abi_sha256"]
    checked["native_abi"] = native_abi
    checked["capture_origin"] = capture_origin
    support = Run(root / "v24-support-preparation", root / "v24-support-preparation")
    prepared = support_preparation(support, frontend, own, args, captures, live)
    provenance = support.root / "v24-row-policy.json"
    provenance.write_text(json.dumps({"scope": "adr016-v24-same-run-support-preparation",
                                     "kind": "same-run-authored-rewriter-preparation",
                                     "live_receipt_sha256": digest(live_path), "levels": prepared,
                                     "commands": support.commands}, indent=2) + "\n", encoding="utf-8")
    checked["support_preparation_sha256"] = digest(provenance)
    normalized = prep.root / "checked-frontend.json"
    normalized.write_text(json.dumps(checked, indent=2) + "\n", encoding="utf-8")
    return normalized


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "run-root", "rustc", "linker", "crypto"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    parser.add_argument("--replay", action="store_true", help="allow captured inputs for diagnostic replay only")
    print(prepare(parser.parse_args()))


if __name__ == "__main__":
    main()
