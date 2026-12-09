#!/usr/bin/env python3
"""Build and verify the pinned ADR-016 live two-pass proof from clean sources."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from bootstrap_conformance import (  # noqa: E402
    BootstrapError, RUST_COMMIT, RUST_VERSION, TARGET, digest, executable, native_artifact, require,
)

LIVE = "834d1a6524bc5b40b263ae459902d0555a95d320"
DETERMINISTIC = "ddd2d63d21b139cdf26c0b0aba774fa0e1e88779"
UNIFIED_TOOLS = "909da1358fddb243fc46b1fa2c90a38e8a7e6f67"
ECHO_TOOLS = "746b32546948ec659ae2f5cbcf9746220bd291ab"
READER_TOOLS = "d083ad2854822d63fdd47c87dd30e4514d8c1f13"
MCP_READER = "5668d2b4c06369b74b049de9a4818281acb21871"
V24_DIRECTORY = "048d5d6018b0c9fd9d99205ae3ac80d0005e7e06"
V24_BWRAP_SHA256 = "573236e5328ac2ebb08f59ae3a9805b4f8d12bdef14be8af4450d5463294985f"
V24_DIRECTORY_FILES = (
    "v24_own_directory.py", "v24_own_directory_io.rs", "v24_package_data_abi.patch", "v24_unified_receipt.py",
)
PINS = {
    "live_suite": LIVE,
    "deterministic_assembly": DETERMINISTIC,
    "unified_package_tools": UNIFIED_TOOLS,
    "echo_publication_tools": ECHO_TOOLS,
    "reader_tools": READER_TOOLS,
    "mcp_reader": MCP_READER,
    "stage0_seed": "5a95f3af4a00548e2e7c38e25a858613a85eacc2",
    "host_stdio_source": "f682269b5a4f64608e5ab5c26a2290826429e98e",
    "field_reader": "ab3a56d392fc9d2b9dda45acbfe714f942fd8108",
    "launcher": "4f43fe264395233932d6cca431737b7cc0bc01de",
    "launcher_parent": "c8298b23db9e15d996271d31e2bd8bbd71ef6526",
    "prior_projectors": "6c7230836efe64fe04c82072f04636be83942c6d",
    "v21_row": "77c234a5bfedbaeb95de3520bf6735f345b2eb0a",
    "v22_row": "fb587274bde200c462db2ff2cacdd25fd4098f7b",
}
RECEIVER = "e7c3658d473c0f7d86df0a25becdd16fa4b7a8794e4a036683d1e804567a7e50"
LOWERER_RUST = "8f2e3b70d032529ac2df2b4535dd0fc09a4f307fbb49789cfddcca2f420aae54"
LOWERER_ROW = "a888813cc0dec9ab73940e1ffaa3ea9525ea73e1c52bddd1bd784b17e7adb59e"
READER_SNAPSHOT = "e9027717be0d75f008cae05baa2ef242528e07480e49d663a43b526ddd4f7f8c"
SEED_SNAPSHOT = "47fd0c59cb6e8a05cbea26e5ec116c4e76543cc82e5d6390ac69317f8ba93f37"
SERVER_MANIFEST = Path("draft/build/server/Cargo.toml")
TESTS = SERVER_MANIFEST.parent / "tests"
GIT = "/usr/bin/git"
ENV = {
    "PATH": "/usr/bin:/bin", "LC_ALL": "C", "LANG": "C", "TZ": "UTC",
    "CARGO_INCREMENTAL": "0", "CARGO_PROFILE_DEV_DEBUG": "0", "CARGO_NET_OFFLINE": "true",
    "GIT_CONFIG_NOSYSTEM": "1", "GIT_CONFIG_GLOBAL": "/dev/null",
    "PYTHONDONTWRITEBYTECODE": "1",
}


def git(checkout, *args):
    return subprocess.check_output([GIT, "-C", checkout, *args], env=ENV, text=True).strip()


def preflight(args):
    checkout = args.checkout.resolve(strict=True)
    require(checkout == Path(git(checkout, "rev-parse", "--show-toplevel")), "expected the checkout root")
    require(not git(checkout, "status", "--porcelain", "--untracked-files=all"), "expected a clean checkout")
    output = args.output.absolute()
    require(output.parent.resolve(strict=True) == output.parent, "use a canonical output parent")
    require(not output.is_relative_to(checkout) and not os.path.lexists(output),
            "output must be a new directory outside the checkout")

    source_pins = PINS
    if getattr(args, "v24", False):
        attached = subprocess.run([GIT, "-C", checkout, "symbolic-ref", "--quiet", "HEAD"], env=ENV,
                                  stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        require(attached.returncode == 1, "v24 cold checkout must be detached at the exact source commit")
        from v24_clean_gate import FRONTEND, PACKAGE_REFERENCE, SOURCE, SUPPORT_REFERENCE, SUPPORT_SOURCE
        from v24_unified_receipt import VERIFIER

        source_pins = PINS | {"bound_v24_package": SOURCE, "v24_frontend": FRONTEND,
                              "v24_package_reference": PACKAGE_REFERENCE, "v24_support_reference": SUPPORT_REFERENCE,
                              "v24_support_source": SUPPORT_SOURCE, "v24_unified_verifier": VERIFIER,
                              "v24_directory": V24_DIRECTORY,
                              "v24_exporter_source": "9f524f73bcda14e70a3d94c1724b50c79bdbe511",
                              "v24_admission_source": "e8ce710bd2a871442eaec8d2fbeb13df38b8bcad"}
    for label, revision in source_pins.items():
        command = [GIT, "-C", checkout, "cat-file", "-e", revision + "^{commit}"]
        if subprocess.run(command, env=ENV, stderr=subprocess.DEVNULL).returncode:
            require(args.fetch_missing, f"missing pinned {label} commit {revision}; use --fetch-missing")
            subprocess.run([GIT, "-C", checkout, "fetch", "--no-tags", "origin", revision],
                           env=ENV, check=True)
            subprocess.run(command, env=ENV, check=True)
    head = git(checkout, "rev-parse", "HEAD")
    require(not git(checkout, "diff", "--name-only", LIVE, "HEAD", "--", "draft", "language-components.toml"),
            "live compiler build or suite differs from the frozen source")

    cargo_home = args.cargo_home.resolve(strict=True)
    require(cargo_home.is_dir() and not any(os.path.lexists(cargo_home / name)
                                          for name in ("config", "config.toml")),
            "use a Cargo home with offline dependencies and without configuration overrides")
    host = {
        "cargo": args.toolchain_bin / "cargo", "rustc": args.toolchain_bin / "rustc",
        "linker": args.linker, "z3": args.z3, "python": Path(sys.executable),
        **{name: Path("/usr/bin") / name for name in ("git", "cc", "ar", "as", "ld", "readelf")},
    }
    if getattr(args, "v24", False):
        host["bwrap"] = Path("/usr/bin/bwrap")
    tools = {}
    for name, candidate in host.items():
        path = executable(candidate)
        tools[name] = {"path": str(path), "sha256": digest(path)}
    for name in ("linker", "z3"):
        require(tools[name]["sha256"] == getattr(args, f"{name}_sha256"), f"{name} SHA-256 mismatch")
    rust = subprocess.check_output([tools["rustc"]["path"], "-vV"], env=ENV, text=True)
    for line in (f"release: {RUST_VERSION}", f"commit-hash: {RUST_COMMIT}", f"host: {TARGET}"):
        require(line in rust.splitlines(), f"unexpected rustc identity, expected {line}")
    cargo = subprocess.check_output([tools["cargo"]["path"], "--version"], env=ENV, text=True).strip()
    z3 = subprocess.check_output([tools["z3"]["path"], "--version"], env=ENV, text=True).strip()
    require(cargo.startswith(f"cargo {RUST_VERSION} "), "unexpected Cargo version")
    require(z3 == "Z3 version 4.13.3 - 64 bit", "unexpected Z3 version")
    plan = {
        "checkout": head, "sources": {label: {"commit": sha, "tree": git(checkout, "rev-parse", sha + "^{tree}")}
                                      for label, sha in source_pins.items()},
        "host_tools": tools, "versions": {"rustc": rust, "cargo": cargo, "z3": z3},
        "cargo_home": str(cargo_home), "output": str(output),
        "output_filesystem_free_bytes": shutil.disk_usage(output.parent).free,
        "target": TARGET,
    }
    for revision, path in (
        (LIVE, SERVER_MANIFEST), (LIVE, TESTS / "bootstrap_scalar_net_projection_e2e.py"),
        (MCP_READER, TESTS / "bootstrap_spg_framing_e2e.py"),
        (MCP_READER, Path("draft/packages/bootstrap_spg_framing")),
        (READER_TOOLS, Path("tools/bootstrap/v22_runtime_input.rs")),
    ):
        git(checkout, "cat-file", "-t", f"{revision}:{path}")
    if getattr(args, "v24", False):
        from v24_clean_gate import (
            FRONTEND, PACKAGE_REFERENCE, PACKAGE_REFERENCE_RECEIPT, POLICY, PRIMITIVES,
            SUPPORT_REFERENCE, SUPPORT_REFERENCE_RECEIPT, SUPPORT_SOURCE, host_primitives, package_inputs,
        )
        from v24_cold_capacity import snapshot
        from v24_native_abi import HOST

        require(tools["bwrap"]["sha256"] == V24_BWRAP_SHA256, "v24 isolation tool SHA-256 mismatch")
        git(checkout, "cat-file", "-t", f"{FRONTEND}:tools/bootstrap/v24_frontend_regeneration.py")
        git(checkout, "cat-file", "-t", f"{PACKAGE_REFERENCE}:tools/bootstrap/v24_link_row_policy.py")
        git(checkout, "cat-file", "-t", f"{SUPPORT_REFERENCE}:tools/bootstrap/v24_link_row_policy.py")
        git(checkout, "cat-file", "-t", f"{SUPPORT_SOURCE}:tools/bootstrap/v24_link_row_policy.py")
        git(checkout, "cat-file", "-t", f"{VERIFIER}:tools/bootstrap/v24_examples.py")
        directory_blobs = {}
        for name in V24_DIRECTORY_FILES:
            path = Path("tools/bootstrap") / name
            blob = git(checkout, "rev-parse", f"{V24_DIRECTORY}:{path}")
            require(git(checkout, "rev-parse", f"{head}:{path}") == blob, f"v24 directory source differs: {path}")
            directory_blobs[str(path)] = blob
        package = package_inputs(checkout, git, ENV)
        abi = (json.dumps(package["abi"], indent=2, sort_keys=True) + "\n").encode()
        host_source = git(checkout, "rev-parse", f"{head}:tools/bootstrap/v24_host_primitives.rs")
        checked_host_source = git(checkout, "hash-object", str(HOST))
        require(host_source == checked_host_source, "v24 host primitives differ from the detached checkout")
        plan["v24"] = {
            "status": "pinned-directory-proof-ready-for-cold-launch",
            "package": package,
            "capacity": snapshot(output),
            "native_abi": {"metadata_sha256": sha256(abi).hexdigest(),
                           "host_source_sha256": digest(HOST)},
            "cold_launch": {"directory_revision": V24_DIRECTORY, "directory_blobs": directory_blobs,
                            "cargo": ["--locked", "--offline", "--jobs", "1"],
                            "target": str(output / "target"), "attempts": 1},
            "compiler_policy": sorted(POLICY),
            "host_primitives": sorted(PRIMITIVES),
            "host_crypto": host_primitives(),
            "frontend_phase": {"revision": FRONTEND, "entry": "tools/bootstrap/v24_fresh_frontend.py",
                               "requires": ["live-cycle.json", "live-captures", "carrier/authored.rs"]},
            "package_reference": {"revision": PACKAGE_REFERENCE, "receipt_sha256": PACKAGE_REFERENCE_RECEIPT,
                                  "role": "evidence-only"},
            "support_reference": {"revision": SUPPORT_REFERENCE, "receipt_sha256": SUPPORT_REFERENCE_RECEIPT,
                                  "role": "evidence-only"},
            "support_source": {"revision": SUPPORT_SOURCE,
                               "abi_adapter": "tools/bootstrap/v24_package_data_abi.patch",
                               "host_primitives": "tools/bootstrap/v24_host_primitives.rs"},
            "unified_phase": {"revision": VERIFIER, "entry": "tools/bootstrap/v24_unified_phase.py",
                              "requires": ["same-run front-end", "same-run SPG publications"],
                              "own_package_input": "authenticated-package-directory"},
        }
    return checkout, output, plan


class Run:
    def __init__(self, output, plan):
        self.output = output
        self.tools = plan["host_tools"]
        self.commands = []
        output.mkdir(mode=0o700)
        scratch = output / "tmp"
        scratch.mkdir()
        self.env = {
            **ENV, "HOME": str(scratch), "TMPDIR": str(scratch), "CARGO_HOME": plan["cargo_home"],
            "RUSTC": self.tool("rustc"), "Z3": self.tool("z3"),
            "CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER": self.tool("linker"),
        }

    def tool(self, name):
        return self.tools[name]["path"]

    def step(self, name, *argv, cwd=None):
        stdout, stderr = (self.output / f"{name}.{stream}" for stream in ("stdout", "stderr"))
        command = list(map(str, argv))
        with stdout.open("xb") as out, stderr.open("xb") as err:
            process = subprocess.run(command, cwd=cwd or self.output, env=self.env, stdin=subprocess.DEVNULL,
                                     stdout=out, stderr=err, timeout=7200)
        require(process.returncode == 0, f"{name} failed with status {process.returncode}; see {stderr} and {stdout}")
        self.commands.append({"step": name, "argv": command, "cwd": str(cwd or self.output),
                              "stdout_sha256": digest(stdout), "stderr_sha256": digest(stderr)})
        return stdout


def stamped(name, path):
    return (f"--{name}", path, f"--{name}-sha256", digest(path))


def read_receipt(path, scope):
    require(path.is_file() and not path.is_symlink(), f"{path.name} was not generated")
    receipt = json.loads(path.read_text(encoding="utf-8"))
    require(receipt.get("scope") == scope, f"wrong receipt scope in {path.name}")
    return receipt


def check_live(receipt):
    require(receipt.get("lowerer_input_mode") == "live_authored_carrier_pipe"
            and receipt.get("live_receiver_revision") == READER_TOOLS
            and receipt.get("live_receiver_rust_sha256") == RECEIVER,
            "missing pinned live runtime input route")
    require((receipt.get("seed_snapshot"), receipt.get("reader_snapshot"))
            == (SEED_SNAPSHOT, READER_SNAPSHOT), "live proof source snapshot mismatch")
    require(set(receipt["levels"]) == {"O0", "O3"}, "missing optimization level")
    rust_by_level = {}
    for label, level in receipt["levels"].items():
        require(level["stage0_only_compiler_modules"]["after"]["total"] == 0,
                f"{label} links Stage 0-only compiler modules")
        retired = set(level["retired_seed_elf_sha256"])
        require(bool(retired) and retired.isdisjoint(level["checked_execution_elf_sha256"]),
                f"{label} missing retired seed exclusion")
        require([stage["generation"] for stage in level["passes"]] == [1, 2]
                and "producer_without_lower_command_entry" in level["negative_link_controls"],
                f"{label} missing measured passes or link omission controls")
        rust_by_level[label] = []
        for measurement in level["passes"]:
            producer = measurement["producer"]
            link = producer["compiler_owned_inputs"]["lower_command_entry"]
            expected = producer["outputs"]["active-lowerer"]
            pipe = producer["live_lowerer_requests"]["active-lowerer"]
            require(link["rust_sha256"] == expected["rust_sha256"] == LOWERER_RUST
                    and pipe["producer_stdout_sha256"] == LOWERER_RUST
                    and pipe["original_row_sha256"] == LOWERER_ROW
                    and all(pipe[name] == 0 for name in ("field_exporter_status", "reader_status", "producer_status")),
                    f"{label} missing exact live lowerer emission")
            rust_by_level[label].append({
                stage: {name: emitted["rust_sha256"] for name, emitted in outputs.items()}
                for stage, outputs in (("producer", producer["outputs"]),
                                       ("launcher", measurement["launcher"]["runtime_outputs"]))
            })
    require(rust_by_level["O0"] == rust_by_level["O3"], "O0/O3 emitted Rust differs")


def build_server(run, checkout, target):
    manifest = checkout / SERVER_MANIFEST
    events = run.step(
        "build-server", run.tool("cargo"), "build", "--locked", "--offline", "--manifest-path", manifest,
        "--target", TARGET, "--target-dir", target, "--jobs", "1", "--bin", "llmlang-server",
        "--message-format=json-render-diagnostics", cwd=checkout,
    )
    candidates = []
    with events.open(encoding="utf-8") as stream:
        for line in stream:
            event = json.loads(line)
            if (event.get("reason") == "compiler-artifact" and event["target"]["name"] == "llmlang-server"
                    and event["target"]["kind"] == ["bin"] and event.get("executable")
                    and Path(event["manifest_path"]) == manifest):
                candidates.append(Path(event["executable"]))
    require(len(candidates) == 1, "Cargo did not report exactly one daemon executable from the pinned manifest")
    server = candidates[0]
    require(server.resolve().is_relative_to(target), "Cargo executable outside the fresh target")
    native_artifact(server)
    return server


def checkout_sources(run, root, label, revision, paths):
    destination = run.output / label
    run.step(f"clone-{label}", GIT, "clone", "--shared", "--no-checkout", root, destination)
    run.step(f"sparse-{label}", GIT, "-C", destination, "sparse-checkout", "set", *paths)
    run.step(f"pin-{label}", GIT, "-C", destination, "checkout", "--detach", revision)
    require(git(destination, "rev-parse", "HEAD") == revision
            and not git(destination, "status", "--porcelain"),
            f"{label} checkout did not materialize clean pinned sources")
    return destination


def prove_packages(run, checkout, tools, echo, captures, live, carrier, server, reader):
    root = run.output / "package-suite"
    run.step("unified-package-proof", run.tool("python"), "-B", "-c",
             'import runpy, sys; sys.path.insert(0, sys.argv.pop(1)); '
             'runpy.run_path(sys.argv.pop(1), run_name="__main__")',
             tools / "tools", Path(__file__).resolve().with_name("cold_package_suite.py"),
             "--checkout", checkout, "--output", root, "--captures", captures,
             "--cycle-receipt", live, "--sha-rust", carrier.parent / "authored.rs",
             "--frame-parity", captures / "frame-parity.json", "--server", server, "--reader", reader,
             "--echo-tools", echo,
             *(arg for name in ("rustc", "linker", "z3") for arg in (f"--{name}", run.tool(name))))
    suite = root / "unified-package-cycle.json"
    inputs = root / "cold-input-provenance.json"
    report = read_receipt(inputs, "adr016-cold-unified-package-inputs")
    require(report["unified_receipt_sha256"] == digest(suite)
            and report["live_receipt_sha256"] == digest(live), "wrong same-run unified package receipt")
    publications = run.output / "package-publications/fresh-publications.json"
    require(report["fresh_publications_sha256"] == digest(publications),
            "wrong fresh publication receipt")
    return suite, inputs, publications



def capture_provenance(run, live, captures, carrier):
    """Seal the live command's outputs while the clean runner still owns the run."""
    data = json.loads(live.read_bytes())
    require(run.commands[-1]["step"] == "live-two-pass", "live capture was not the command just executed")
    path = run.output / "live-capture-provenance.json"
    with path.open("x", encoding="utf-8") as stream:
        json.dump({"scope": "adr016-clean-live-capture", "root": str(run.output), "suite_revision": LIVE,
                   "live_receipt_sha256": digest(live), "captures": str(captures),
                   "capture_hashes": data["hello_capture"], "host_sha_source_sha256": digest(carrier),
                   "command": run.commands[-1]}, stream, indent=2, sort_keys=True)
        stream.write("\n")
    return path


def check_v24_launch(output, gate):
    from v24_cold_capacity import snapshot

    require(gate.get("cold_launch", {}).get("directory_revision") == V24_DIRECTORY,
            "the bound v24 gate needs a pinned fresh two-stage package and policy proof before Cargo")
    current = snapshot(output)
    require(current["capacity_ready"], f"v24 cold build deferred before Cargo: {json.dumps(current, sort_keys=True)}")
    gate["launch_capacity"] = current


def prove_v24(run, checkout, gate, server, capture_stamp):
    from v24_cold_receipt import check_cold

    output = run.output
    frontend = checkout_sources(run, checkout, "v24-frontend-tools", gate["frontend_phase"]["revision"], ("tools",))
    python, rustc, z3, linker = map(run.tool, ("python", "rustc", "z3", "linker"))
    scripts = Path(__file__).resolve().parent
    # Give the pinned frontend helpers priority while keeping the clean gate modules importable.
    run.step("v24-fresh-frontend", python, "-B", "-c",
             "import runpy, sys; sys.path[:0] = sys.argv[1:4]; del sys.argv[1:4]; "
             "runpy.run_path(sys.argv.pop(1), run_name='__main__')",
             frontend / "tools", frontend / "tools/bootstrap", scripts, scripts / "v24_fresh_frontend.py",
             "--checkout", checkout, "--run-root", output, "--rustc", rustc, "--linker", linker,
             "--crypto", gate["host_crypto"]["libcrypto.so.3"]["path"])
    stdout = run.step("v24-unified-directory", python, "-B", scripts / "v24_unified_phase.py",
                      "--checkout", checkout, "--run-root", output, "--rustc", rustc,
                      "--linker", linker, "--server", server, "--z3", z3)
    normalized = check_cold(checkout, output, capture_stamp, stdout, gate)
    for artifact in gate["host_crypto"].values():
        require(digest(Path(artifact["path"])) == artifact["sha256"], "v24 host crypto changed during the proof")
    return normalized


def prove(checkout, output, plan):
    gate = plan.get("v24")
    if gate is not None:
        check_v24_launch(output, gate)
    run = Run(output, plan)
    target = output / "target"
    live_source = checkout_sources(run, checkout, "live-source", LIVE, ("draft",))
    helper = checkout_sources(run, checkout, "reader-tools", READER_TOOLS, ("tools", str(TESTS)))
    if gate is None:
        unified_tools = checkout_sources(run, checkout, "unified-tools", UNIFIED_TOOLS, ("tools",))
        echo_tools = checkout_sources(run, checkout, "echo-tools", ECHO_TOOLS, ("tools",))
    reader = output / "mcp-reader"
    archive = run.step("archive-mcp-reader", GIT, "-C", checkout, "archive", MCP_READER,
                       "draft/packages/bootstrap_spg_framing", TESTS / "bootstrap_spg_framing_e2e.py")
    reader.mkdir()
    with tarfile.open(archive) as stream:
        stream.extractall(reader, filter="data")

    scripts = helper / "tools/bootstrap"
    receiver = scripts / "v22_runtime_input.rs"
    require(digest(receiver) == RECEIVER, "wrong live runtime receiver digest")
    server = build_server(run, live_source, target)
    python, rustc, z3, linker = map(run.tool, ("python", "rustc", "z3", "linker"))
    stdio = output / "stdio" / "stdio-archive.json"
    handoff = output / "handoff" / "v17-launcher-handoff.json"
    observer = output / "observer" / "v22-portable-observer.json"
    carrier = output / "carrier" / "v22-authored-input.json"
    run.step("produce-stdio", python, "-B", scripts / "stage0_v14_launcher.py", "produce-stdio",
             "--checkout", helper, "--output", stdio.parent,
             *stamped("rustc", Path(rustc)), *stamped("z3", Path(z3)), *stamped("server", server))
    read_receipt(stdio, "adr016-v14-host-stdio-archive")
    run.step("build-stage0-and-reader", python, "-B", scripts / "stage0_v17_launcher.py",
             "--checkout", helper, "--output", handoff.parent, "--toolchain-bin", Path(rustc).parent,
             "--cargo-home", plan["cargo_home"], "--cargo-target", target, "--jobs", "1",
             *stamped("z3", Path(z3)), *stamped("linker", Path(linker)), *stamped("stdio-receipt", stdio))
    tools = read_receipt(handoff, "adr016-v17-public-source-command-handoff")
    require(tools["seed_build"]["method"] == "cargo", "expected a newly built Stage 0 executable")
    run.step("observe-canonical-row", python, "-B", scripts / "stage0_v21_portable_observer.py",
             "--checkout", helper, "--output", observer.parent, "--profile", "v22", "--rustc", rustc,
             "--linker", linker, *stamped("tool-receipt", handoff))
    read_receipt(observer, "adr016-v22-authenticated-field-row-roundtrip")
    run.step("build-authored-carrier", python, "-B", scripts / "stage0_v22_authored_input.py",
             "--checkout", helper, "--output", carrier.parent, "--rustc", rustc, "--z3", z3,
             "--linker", linker, *stamped("tool-receipt", handoff), *stamped("observer-receipt", observer),
             *stamped("server", server))
    read_receipt(carrier, "adr016-v22-llmlang-authored-field-framing")

    field_reader = handoff.parent / "reader"
    native_artifact(field_reader)
    live = output / "live-cycle.json"
    captures = output / "live-captures"
    run.step("live-two-pass", python, "-B", live_source / TESTS / "bootstrap_scalar_net_projection_e2e.py",
             server, reader, "--receipt", live, "--capture-directory", captures,
             "--live-field-reader", field_reader,
             *stamped("live-lowerer-receiver", receiver), *stamped("authored-lowerer-input-receipt", carrier),
             cwd=live_source)
    check_live(json.loads(live.read_text(encoding="utf-8")))
    capture_stamp = capture_provenance(run, live, captures, carrier.parent / "authored.rs")
    receipts = [stdio, handoff, observer, carrier, live, capture_stamp]
    if gate is None:
        receipts.extend(prove_packages(run, live_source, unified_tools, echo_tools, captures, live, carrier,
                                       server, field_reader))
    else:
        closure = prove_v24(run, checkout, gate, server, capture_stamp)
        receipts.extend(output / relative for relative in closure["same_run_receipts"])
    for name, tool in run.tools.items():
        require(digest(Path(tool["path"])) == tool["sha256"], f"{name} changed during the proof")

    evidence = {
        "scope": "adr016-pinned-clean-checkout-live-two-pass", "inputs": plan, "commands": run.commands,
        "receipts": {str(path.relative_to(output)): digest(path)
                     for path in receipts},
        "artifacts": {"server_elf_sha256": digest(server), "field_reader_elf_sha256": digest(field_reader),
                      "live_receiver_rust_sha256": digest(receiver)},
    }
    if gate is not None:
        evidence["scope"] = closure["scope"]
        evidence["v24_closure"] = closure
    result = output / "clean-checkout-live-cycle.json"
    temporary = result.with_suffix(".partial")
    with temporary.open("x", encoding="utf-8") as stream:
        json.dump(evidence, stream, indent=2, sort_keys=True)
        stream.write("\n")
    temporary.rename(result)
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "output", "toolchain-bin", "cargo-home", "linker", "z3"):
        parser.add_argument(f"--{name}", required=True, type=Path)
    for name in ("linker", "z3"):
        parser.add_argument(f"--{name}-sha256", required=True)
    parser.add_argument("--fetch-missing", action="store_true", help="fetch missing exact commits from origin")
    parser.add_argument("--v24", action="store_true", help="verify the exact bound v24 compiler closure")
    parser.add_argument("--preflight-only", action="store_true", help="verify inputs without building")
    args = parser.parse_args()
    try:
        checkout, output, plan = preflight(args)
        print(json.dumps(plan, indent=2, sort_keys=True) if args.preflight_only else prove(checkout, output, plan))
    except (BootstrapError, subprocess.SubprocessError, OSError, KeyError, TypeError, ValueError) as exc:
        parser.exit(1, f"clean live gate: {exc}\n")


if __name__ == "__main__":
    main()
