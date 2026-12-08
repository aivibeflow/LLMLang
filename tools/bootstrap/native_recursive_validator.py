"""Compare two isolated validator projections and the linked launcher."""

import argparse
from contextlib import contextmanager
import importlib
import json
import os
from pathlib import Path
import subprocess
import sys
from unittest.mock import patch

from bootstrap.native_launch_producer import READER_REVISION, READER_SNAPSHOT, STDIO_SNAPSHOT, archive
from bootstrap.native_offline_seed import REVISION, SNAPSHOT, TREE, verify_seed
from bootstrap.native_package_to_rust import sha256
from bootstrap.native_source_bundle import KERNEL, verify_bundle
from bootstrap.native_source_seam import IsolatedTransport, RUNTIME_FILES, bundle_fields, check_bundle_rejections
from bootstrap.native_validator import EMITTER_DEPENDENCIES, fixture_pins
from bootstrap.seed_suite import DEPENDENCIES, PACKAGES, SNAPSHOTS
from bootstrap_conformance import BootstrapError, Run, TARGET, digest, executable, native_artifact, require


LSC_CASE = "LSC module with exact local target"


def fingerprint_request(request):
    name, argv, data, status = request
    return name, list(argv), sha256(data), status


def native_module(name, data, rows, seed, calls):
    source = rows[name]
    result = sha256(data)
    matching = [call for call in calls if call["executable"]["sha256"] == seed
                and call["stdin_sha256"] == source["framed_row_sha256"]
                and call["exit"] == 0 and call["stdout_sha256"] == result]
    require(bool(matching), f"{name}: retained module lacks an observed native producer")
    return {"origin": "retained_native_seed_projection", "source": source,
            "producer": matching[0], "rust_sha256": result}


class Acceptance:
    def __init__(self, run, suite, reader, bundle, rustc, linker, bwrap):
        self.run, self.suite = run, suite
        self.reader, self.bundle = reader, bundle
        self.rustc, self.linker, self.bwrap = rustc, linker, bwrap
        self.producer_calls, self.measured_calls, self.builds = [], [], []
        self.phase = "prepare-native-reference"
        self.kernel_snapshot = SNAPSHOT
        self.offline_seeds = {}
        self.host_builds = {}
        self.mcp_builds = []
        self.measured_build_start = 0

    @contextmanager
    def server(self, original, *args, **kwargs):
        acceptance = self

        class Session:
            def __init__(self, client):
                self.client = client

            def __getattr__(self, name):
                return getattr(self.client, name)

            def call(self, method, arguments, **kwargs):
                if method == "build_package" and arguments.get("snapshot_id") == acceptance.kernel_snapshot and acceptance.offline_seeds:
                    level = 3 if arguments.get("optimize") else 0
                    return {"artifact": str(acceptance.offline_seeds[level])}
                if method == "build_package":
                    host_build = acceptance.host_builds.get(json.dumps(arguments, sort_keys=True))
                    if host_build is not None:
                        return host_build
                result = self.client.call(method, arguments, **kwargs)
                if method == "build_package":
                    path = Path(result["artifact"])
                    acceptance.mcp_builds.append({
                        "request": arguments, "artifact": str(path), "sha256": digest(path),
                    })
                return result

        with original(*args, **kwargs) as client:
            yield Session(client)

    def observe_initial(self, initial, *args):
        original_run = subprocess.run

        def record(*argv, **kwargs):
            result = original_run(*argv, **kwargs)
            command = argv[0] if argv else kwargs["args"]
            data = kwargs.get("input")
            if isinstance(data, bytes) and isinstance(command, (tuple, list)):
                actual = [str(arg) for arg in command]
                path = Path(actual[0])
                if path.is_absolute() and path.is_file():
                    self.producer_calls.append({
                        "argv": actual, "executable": native_artifact(path), "exit": result.returncode,
                        "stdin_sha256": sha256(data), "stdout_sha256": sha256(result.stdout),
                        "stderr_sha256": sha256(result.stderr),
                    })
            return result

        with patch.object(subprocess, "run", record):
            return initial(*args)

    def build(self, label, level, source, archive_path=None):
        rust = self.run.root / f"{label}.rs"
        elf = self.run.root / label
        rust.write_bytes(source)
        cmd = [self.rustc, "--edition=2021", "--target", TARGET, "--crate-name", "bootstrap_artifact",
               "-C", f"linker={self.linker}", "-C", f"opt-level={level}", "-C", "overflow-checks=yes"]
        archive = None
        if archive_path is not None:
            archive = {"path": str(archive_path), "sha256": digest(archive_path)}
            cmd += ["--extern", f"llmlang_native={archive_path}"]
        self.run.command(f"link-{label}", *cmd, rust, "-o", elf)
        require(sha256(source) == digest(rust), f"{label}: linked source changed")
        require(archive is None or archive["sha256"] == digest(archive_path), "stdio archive changed")
        record = {"artifact": native_artifact(elf), "rust_sha256": sha256(source),
                  "link_argv": list(map(str, [*cmd, rust, "-o", elf])), "stdio_archive": archive}
        self.builds.append(record)
        return elf, record

    def transport(self, candidate):
        isolated = IsolatedTransport(self.bwrap, self.reader, candidate)
        isolated.commands = self.measured_calls
        return isolated

    def select(self, rows, baseline_requests):
        isolated = self.transport(self.reader)
        observed, identities, selection = {}, {}, {}
        pins = fixture_pins()["roles"]
        for role in self.suite.CLOSURE:
            source = rows[role]
            identities[role] = tuple(source[key] for key in ("implementation", "contract", "signature"))
            declared = pins[role]
            require(identities[role] == tuple(declared[key] for key in
                                             ("implementation_pin", "contract_pin", "signature_pin"))
                    and source["framed_row_sha256"] == declared["fields_sha256"],
                    f"{role}: published source row differs from the established fixture")
            limit = {"validate": 8192, "emit": 12288}.get(role, 1284)
            observed[role], cmd = bundle_fields(isolated, self.reader, self.bundle, SNAPSHOT, KERNEL,
                                                declared, limit)
            selection[role] = {"source": source, "producer": self.measured_calls[-1]}
            if role == "validate":
                check_bundle_rejections(isolated, self.reader, cmd)
        requests = self.suite.cases(observed, identities, tuple(SNAPSHOTS[name] for name in EMITTER_DEPENDENCIES))
        require(list(map(fingerprint_request, requests)) == list(map(fingerprint_request, baseline_requests)),
                "authenticated proof requests differ from native reference requests")
        return requests, selection

    def generations(self, _work, prepared, baseline_requests, receipt):
        self.measured_build_start = len(self.run.commands)
        rows = receipt["source_rows"]
        require(receipt["kernel_snapshot"] == SNAPSHOT and receipt["reader_snapshot"] == READER_SNAPSHOT
                and receipt["stdio_snapshot"] == STDIO_SNAPSHOT
                and receipt["dependencies"] == {name: SNAPSHOTS[name] for name in EMITTER_DEPENDENCIES},
                "native reference package or dependency identities differ")
        seeds = {str(item["seed"]): digest(item["seed"]) for item in prepared.values()}
        for initial in prepared.values():
            initial["seed"].unlink()
        require(all(not Path(path).exists() for path in seeds), "native seed still present before measurement")
        self.phase = "authenticate-source-rows"
        requests, selection = self.select(rows, baseline_requests)
        receipt["authenticated_selection"] = selection
        receipt["retired_native_seeds"] = seeds
        for level, initial in prepared.items():
            self.phase = f"O{level}-projection-and-launch"
            case = receipt["levels"][f"O{level}"]
            seed = case["initial_seed_sha256"]
            names = (*self.suite.VALIDATOR_PROJECTORS, "field_end", "emitter_projector")
            source_modules = {
                name: native_module(name, data, rows, seed, self.producer_calls)
                for name, data in zip(names, initial["projector_modules"][:-1], strict=True)
            }
            transport = {"origin": "host_argument_and_byte_transport", "source_commit": REVISION,
                         "rust_sha256": sha256(initial["projector_modules"][-1])}
            launcher = native_module("launch", initial["launcher"], rows, seed, self.producer_calls)
            modules = {
                name: native_module(name, initial["baseline"][name], rows, seed, self.producer_calls)
                for name in self.suite.CLOSURE
            }
            results = initial["baseline"]
            passes = []
            for generation in (1, 2):
                source = b"\n".join([*initial["projector_modules"], *(results[name] for name in self.suite.CLOSURE)])
                elf, built = self.build(f"projector-O{level}-{generation}", level, source)
                require(built["artifact"]["sha256"] not in seeds.values(), "projector matches a native seed")
                isolated = self.transport(elf)
                results, regenerated = {}, {}
                for name, arguments, data, status in requests:
                    label = f"O{level}-pass{generation}-{name}"
                    output = isolated.call(label, elf, *arguments, stdin=data, status=status)
                    require(output == initial["baseline"][name], f"{label}: output differs from native reference")
                    results[name] = output
                    if name in self.suite.CLOSURE:
                        regenerated[name] = {
                            "origin": "isolated_projection", "source": rows[name],
                            "producer": self.measured_calls[-1], "rust_sha256": sha256(output),
                        }
                passes.append({"build": built, "retained_projector_modules": source_modules,
                               "source_command_launcher": transport,
                               "compiler_module_inputs": modules, "regenerated": regenerated,
                               "matching_projection_cases": len(requests)})
                modules = regenerated

            linked = b"\n".join([initial["launcher"], *(results[name] for name in self.suite.CLOSURE)])
            elf, compiler = self.build(f"compiler-O{level}", level, linked, initial["archive"])
            require(compiler["artifact"]["sha256"] not in seeds.values(), "linked compiler matches a native seed")
            isolated = self.transport(elf)
            program = None
            for name, (frame, status) in self.suite.compiler_inputs().items():
                output = isolated.call(f"O{level}-frame-{name}", elf, stdin=frame, status=status)
                require(output == initial["frames"][name], f"{name}: linked launcher differs from native reference")
                if name == LSC_CASE:
                    program = output
            require(program is not None, "missing LSC runtime case")
            binary, runtime = self.build(f"lsc-oracle-O{level}", level,
                                         program + b"\nfn main() { assert_eq!(scalar(), Some(17)); }\n")
            require(not self.transport(binary).call(f"O{level}-execute-LSC", binary), "LSC oracle emitted output")
            case.update({
                "passes": passes, "real_launcher": launcher, "compiler": compiler,
                "compiler_module_inputs": modules, "runtime_oracle": runtime,
                "matching_compiler_frames": len(initial["frames"]),
            })
        require(not any(call["executable"]["sha256"] in seeds.values() for call in self.measured_calls),
                "a native seed appears in measured invocations")
        levels = receipt["levels"]
        require([entry["build"]["rust_sha256"] for entry in levels["O0"]["passes"]]
                == [entry["build"]["rust_sha256"] for entry in levels["O3"]["passes"]]
                and levels["O0"]["compiler"]["rust_sha256"] == levels["O3"]["compiler"]["rust_sha256"],
                "generated projector or compiler Rust differs by optimization level")
        receipt["rust_sources_match_across_optimization_levels"] = True
        self.phase = "complete"


def prove(args):
    rustc, linker, server, z3, bwrap = (executable(path) for path in
                                       (args.rustc, args.linker, args.server, args.z3, args.bwrap))
    tools = {str(path): digest(path) for path in (rustc, linker, server, z3, bwrap, *map(Path, RUNTIME_FILES))}
    require(tools[str(linker)] == args.linker_sha256 and tools[str(bwrap)] == args.bwrap_sha256,
            "linker or bubblewrap differs from its declared pin")
    bundle_path = args.bundle_receipt.resolve(strict=True)
    bundle_hash = digest(bundle_path)
    reader, bundle, prepared = verify_bundle(bundle_path)
    require(prepared["kernel_revision"] == REVISION and prepared["kernel_tree"] == TREE
            and prepared["kernel_snapshot"] == SNAPSHOT,
            "expected the published recursive-validator bundle")
    require(all(prepared["host_tools"][str(path)] == tools[str(path)] for path in (rustc, linker, z3)),
            "producer tools differ from bundle tools")
    checkout = args.checkout.resolve(strict=True)
    run = Run(args.output.resolve(), args.cargo_home.resolve(strict=True))
    archive(checkout, REVISION, [Path("draft/build/server"),
                                *(PACKAGES / name for name in (*DEPENDENCIES, KERNEL, "bootstrap_scalar_stdio"))],
            run.root)
    observer = run.root / "observer"
    observer.mkdir()
    archive(checkout, READER_REVISION, [Path("draft/build/server/tests/bootstrap_spg_framing_e2e.py"),
                                      PACKAGES / "bootstrap_spg_framing"], observer)
    os.environ.update(RUSTC=str(rustc), Z3=str(z3))
    sys.path.insert(0, str(run.root / "draft/build/server/tests"))
    suite = importlib.import_module("bootstrap_scalar_recursive_validator_e2e")
    acceptance = Acceptance(run, suite, reader, bundle, rustc, linker, bwrap)
    upstream = run.root / "upstream.json"
    initial = suite.initial_generation
    original_server = suite.server
    seed_production = None
    try:
        if args.offline_seed_receipt:
            acceptance.phase = "prepare-offline-native-reference"
            path = args.offline_seed_receipt.resolve(strict=True)
            pin = digest(path)
            rust, source = verify_seed(path, bundle_path, {str(tool): tools[str(tool)] for tool in (rustc, linker, z3)})
            builds = {}
            for level in (0, 3):
                elf, builds[f"O{level}"] = acceptance.build(f"offline-reference-O{level}", level, rust)
                acceptance.offline_seeds[level] = elf
            seed_production = {"origin": "offline_rust_stage0", "receipt": {"path": str(path), "sha256": pin},
                               "producer": source["producer"], "bindings": source["bindings"], "builds": builds}
        with patch.object(suite, "server", lambda *a, **kw: acceptance.server(original_server, *a, **kw)),                 patch.object(suite, "initial_generation", lambda *a: acceptance.observe_initial(initial, *a)), \
                patch.object(suite, "run_projected_generations", acceptance.generations), \
                patch.object(sys, "argv", [str(suite.__file__), str(server), str(observer), "--receipt", str(upstream)]):
            suite.main()
        require(acceptance.phase == "complete", "measured test did not complete")
        require(tools == {path: digest(Path(path)) for path in tools}, "proof host tools changed")
        require(digest(bundle_path) == bundle_hash, "bundle receipt changed")
        verify_bundle(bundle_path)
        receipt = json.loads(upstream.read_bytes())
        if seed_production is not None:
            require(not any(step["request"].get("snapshot_id") == SNAPSHOT for step in acceptance.mcp_builds),
                    "MCP built a kernel despite offline seed selection")
            require(digest(Path(seed_production["receipt"]["path"])) == seed_production["receipt"]["sha256"],
                    "offline seed receipt changed")
            require(all(receipt["levels"][level]["initial_seed_sha256"] == record["artifact"]["sha256"]
                        for level, record in seed_production["builds"].items()),
                    "parity baseline used a different seed artifact")
        receipt.update({
            "scope": "isolated-authenticated-recursive-validator-and-launcher",
            "source_revision": REVISION, "source_tree": prepared["kernel_tree"],
            "bundle_receipt": {"path": str(bundle_path), "sha256": bundle_hash},
            "host_tools": tools, "producer_invocations": acceptance.producer_calls,
            "isolated_invocations": acceptance.measured_calls,
            "seed_production": seed_production or {"origin": "mcp_native_build"},
            "remaining_mcp_builds": acceptance.mcp_builds,
            "preparation_host_rust_invocations": run.commands[:acceptance.measured_build_start],
            "measured_host_rust_invocations": run.commands[acceptance.measured_build_start:],
            "source_modes_outside_measured_projector": ["project-call", "project-launch", "project-projector",
                                                        "project-validator-projector"],
        })
        (run.root / "evidence.json").write_text(json.dumps(receipt, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        return run.root / "evidence.json"
    except Exception as exc:
        failure = {
            "scope": "failed-authenticated-recursive-validator-proof", "phase": acceptance.phase,
            "source_revision": REVISION, "error": f"{type(exc).__name__}: {exc}",
            "producer_invocations": acceptance.producer_calls, "isolated_invocations": acceptance.measured_calls,
            "measured_host_rust_invocations": run.commands, "completed_builds": acceptance.builds,
        }
        (run.root / "failure.json").write_text(json.dumps(failure, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        raise BootstrapError(f"{acceptance.phase}: {exc}\nFailure receipt: {run.root / 'failure.json'}") from exc


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "bundle-receipt", "output", "server", "rustc", "linker", "z3", "cargo-home"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    parser.add_argument("--bwrap", type=Path, default=Path("/usr/bin/bwrap"))
    parser.add_argument("--offline-seed-receipt", type=Path,
                        help="use the pinned offline Stage 0 kernel as the initial reference")
    for name in ("linker-sha256", "bwrap-sha256"):
        parser.add_argument(f"--{name}", required=True)
    args = parser.parse_args()
    output = args.output.resolve()
    pristine = not output.exists()
    try:
        print(prove(args))
    except (BootstrapError, OSError, ValueError, KeyError, subprocess.SubprocessError) as exc:
        if pristine and not (output / "failure.json").exists():
            output.mkdir(parents=True, mode=0o700, exist_ok=True)
            record = {"scope": "failed-authenticated-recursive-validator-proof", "phase": "preflight",
                      "source_revision": REVISION, "error": f"{type(exc).__name__}: {exc}"}
            (output / "failure.json").write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8")
        print(exc, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
