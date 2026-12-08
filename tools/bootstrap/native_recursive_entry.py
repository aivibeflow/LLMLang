"""Authenticate and isolate the published recursive entry and runtime proof."""

import argparse
from contextlib import ExitStack
import importlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from unittest.mock import patch

from bootstrap.native_launch_producer import READER_REVISION, READER_SNAPSHOT, STDIO_SNAPSHOT, archive
from bootstrap.native_offline_seed import ENTRY_REVISION, ENTRY_SNAPSHOT, ENTRY_TREE, verify_seed
from bootstrap.native_package_to_rust import sha256
from bootstrap.native_recursive_validator import Acceptance, REVISION, SNAPSHOT, TREE
from bootstrap.native_source_bundle import KERNEL, verify_bundle
from bootstrap.native_source_seam import RUNTIME_FILES, bundle_fields
from bootstrap.seed_suite import DEPENDENCIES, PACKAGES
from bootstrap_conformance import BootstrapError, Run, TARGET, digest, executable, native_artifact, require


AUTHENTICATED = ("command_main", "launch", "row_projector", "project_call", "launch_projector")


class EntryAcceptance(Acceptance):
    revision, tree, snapshot = ENTRY_REVISION, ENTRY_TREE, ENTRY_SNAPSHOT
    scope = "isolated-authenticated-recursive-entry"
    failure_scope = "failed-authenticated-recursive-entry"
    suite_name = "bootstrap_scalar_recursive_entry_e2e"
    reference_name = "entry"
    measure_name = "measured_generations"
    authenticated_roles = AUTHENTICATED
    field_limit = 16384

    def __init__(self, run, suite, reader, bundle, parent, rustc, linker, bwrap):
        super().__init__(run, suite, reader, bundle, rustc, linker, bwrap)
        self.kernel_snapshot = self.snapshot
        self.parent = parent
        self.authenticated = {}
        self.authentication_calls = []
        self.retired_seeds = {}
        self.observed = {}
        self.runtime_jobs = 0
        self.measuring = False

    def transport(self, candidate):
        if self.measuring:
            require(all(not Path(path).exists() for path in self.retired_seeds)
                    and digest(candidate) not in self.retired_seeds.values(),
                    "native seed must be retired before isolated execution")
        return super().transport(candidate)

    def observe_source(self, original, observer, package, identities):
        native = original(observer, package, identities)
        verified = dict(native)
        for name, values in identities.items():
            role = "command_main" if name == "entry" else name
            pins = dict(zip(("implementation_pin", "contract_pin", "signature_pin"), values, strict=True))
            pins["fields_sha256"] = sha256(native[name])
            self.observed[role] = pins
            if role not in self.authenticated_roles:
                continue
            parent = role == "command_main"
            snapshot = SNAPSHOT if parent else self.snapshot
            require(json.loads((Path(package) / "package.json").read_bytes())["snapshot_id"] == snapshot,
                    f"{role}: observer used a different package")
            bundle = self.parent if parent else self.bundle
            isolated = self.transport(self.reader)
            isolated.commands = self.authentication_calls
            data, _ = bundle_fields(isolated, self.reader, bundle, snapshot, KERNEL, pins, self.field_limit)
            require(data == native[name], f"{role}: authenticated bytes differ from the native reference")
            verified[name] = data
            self.authenticated.setdefault(role, []).append({
                "snapshot": snapshot, "pins": pins, "producer": self.authentication_calls[-1],
            })
        return verified

    def run_cases(self, original, path, requests, *, cwd=None):
        if not self.measuring:
            return original(path, requests, cwd=cwd)
        isolated = self.transport(path)
        return {name: isolated.call(f"{path.name}:{name}", path, *args, stdin=data, status=status)
                for name, args, data, status in requests}

    def run_frame(self, original, path, data, *, status=0):
        if not self.measuring:
            return original(path, data, status=status)
        return self.transport(path).call(f"{path.name}:frame", path, stdin=data, status=status)

    def link(self, source, target, level, *, archive=None):
        elf, _ = self.build(target.name, level, source.read_bytes(), archive)
        shutil.copy2(elf, target)
        require(digest(elf) == digest(target), "copied measured executable differs")

    def missing_entry(self, _work, source, binary, archive_path, level):
        cmd = [self.rustc, "--edition=2021", "--target", TARGET, "-C", f"linker={self.linker}",
               "-C", f"opt-level={level}", "-C", "overflow-checks=yes",
               "--extern", f"llmlang_native={archive_path}", source, "-o", binary]
        result = self.run.command(f"missing-main-O{level}", *cmd, exit_status=1)
        require(b"E0601" in result.stderr and not result.stdout and not binary.exists(),
                "missing command entry did not fail with E0601")
        return {"exit_status": result.returncode, "reason": "E0601 missing main", "rust_sha256": digest(source),
                "link": self.run.commands[-1]}

    def run_program(self, _work, rust, assertions):
        self.runtime_jobs += 1
        source = rust + b"fn main() {\n" + assertions + b"\n}\n"
        for level in (0, 3):
            binary, _ = self.build(f"program-{self.runtime_jobs}-O{level}", level, source)
            output = self.transport(binary).call(f"{binary.name}:runtime", binary)
            require(not output, "projected local-call program emitted output")

    @staticmethod
    def profile_arguments(parser):
        pass

    def suite_arguments(self):
        return []

    def prepare_host_inputs(self, args, receipts, tools):
        return {}

    def patch_suite(self, stack, entry, launcher):
        pass

    def measure(self, original, work, prepared, entry_cases, requests, receipt):
        require(set(self.authenticated) == set(AUTHENTICATED), "expected five authenticated source roles")
        require((receipt["parent_commit"], receipt["parent_snapshot"], receipt["seed_snapshot"],
                 receipt["reader_snapshot"], receipt["stdio_snapshot"])
                == (REVISION, SNAPSHOT, ENTRY_SNAPSHOT, READER_SNAPSHOT, STDIO_SNAPSHOT),
                "published preparation pins differ")
        seeds = {str(item["seed"]): digest(item["seed"]) for item in prepared.values()}
        if self.offline_seeds:
            require(set(seeds) == set(map(str, self.offline_seeds.values())),
                    "published suite used a different reference kernel")
        self.measured_build_start = len(self.run.commands)
        self.retired_seeds = seeds
        self.measuring = True
        self.phase = "isolated-entry-and-runtime"
        original(work, prepared, entry_cases, requests, receipt)
        require(all(not Path(path).exists() for path in seeds), "native seed was not retired")
        require(not {step["executable"]["sha256"] for step in self.measured_calls} & set(seeds.values()),
                "native seed appears in the isolated process journal")
        receipt["retired_seeds"] = seeds
        self.check_lineage(receipt)
        self.phase = "complete"

    def seed_producer(self, module, source):
        matches = [
            call for call in self.producer_calls
            if call["executable"]["sha256"] == module["producer_elf_sha256"]
            and call["stdin_sha256"] == source["fields_sha256"]
            and call["stdout_sha256"] == module["rust_sha256"] and call["exit"] == 0
        ]
        require(bool(matches), "carried Rust lacks an observed seed invocation")
        return matches[0]

    def check_lineage(self, receipt):
        builds = {Path(record["artifact"]["path"]).name: record for record in self.builds}
        for level, record in receipt["levels"].items():
            label = f"entry-producer-{level}"
            producer = builds[label]
            require(producer["artifact"]["sha256"] == record["entry_producer"]["executed_elf_sha256"],
                    "entry producer executable differs")
            accepted = [call for call in self.measured_calls if call["name"] == f"{label}:canonical-entry"]
            require(len(accepted) == 2 and all(call["stdin_sha256"] == self.observed["command_main"]["fields_sha256"]
                                              for call in accepted), "regenerated command input differs")
            for name, entry in record["entry_producer_stage0_inputs"].items():
                source = self.observed[name]
                require(entry["implementation"] == source["implementation_pin"]
                        and entry["canonical_row_sha256"] == source["fields_sha256"]
                        and entry["producer_elf_sha256"] == record["stage0_seed_elf_sha256"],
                        f"{name}: carried entry producer inputs differ")
                entry["source_pins"] = source
                entry["executed_request"] = self.seed_producer(entry, source)
            for run, call in zip(record["passes"], accepted, strict=True):
                number = run["generation"]
                launcher = builds[f"compiler-{level}-{number}"]
                entry = run["compiler_owned_inputs"]["command_main"]
                require(entry["origin"] == "generated_entry_producer"
                        and entry["producer_elf_sha256"] == call["executable"]["sha256"]
                        and entry["rust_sha256"] == call["stdout_sha256"],
                        "compiler input did not come from the observed regenerated command entry")
                entry["source_pins"] = self.observed["command_main"]
                entry["executed_request"] = call
                require(launcher["artifact"]["sha256"] == run["executed_compiler_elf_sha256"]
                        and launcher["rust_sha256"] == run["assembled_compiler_rust_sha256"],
                        "linked launcher lineage differs")
                run["build"] = launcher
                for name, module in run["compiler_owned_inputs"].items():
                    if name in self.observed:
                        module["source_pins"] = self.observed[name]
                    if module["origin"] == "stage0":
                        module["executed_request"] = self.seed_producer(module, self.observed[name])
                for name, module in run["regenerated_runtime"].items():
                    actual = [step for step in self.measured_calls
                              if step["name"] == f"compiler-{level}-{number}:{name}"]
                    require(len(actual) == 1 and actual[0]["stdout_sha256"] == module["rust_sha256"]
                            and actual[0]["executable"]["sha256"] == module["producer_elf_sha256"],
                            f"{name}: regenerated runtime receipt differs")
                    module["executed_request"] = actual[0]
                    module["source_pins"] = self.observed[name]
                require(sum(module["origin"] == "stage0"
                            for name, module in run["compiler_owned_inputs"].items()
                            if name not in run["regenerated_runtime"]) == 18,
                        "expected 18 carried projector modules")
            first, second = record["passes"]
            runtime = second["compiler_owned_inputs"]["launch"]
            require(first["compiler_owned_inputs"]["launch"]["origin"] == "stage0"
                    and runtime["origin"] == "generation_1"
                    and runtime["producer_elf_sha256"] == first["executed_compiler_elf_sha256"]
                    and runtime["rust_sha256"] == first["regenerated_runtime"]["launch"]["rust_sha256"],
                    "pass two did not link the pass-one normal launcher")


def prove(args, run, profile=EntryAcceptance):
    checkout = args.checkout.resolve(strict=True)
    bound = args.bundle_receipt.resolve(strict=True)
    parent_path = args.parent_bundle_receipt.resolve(strict=True)
    reader, bundle, prepared = verify_bundle(bound)
    _, parent, previous = verify_bundle(parent_path)
    require((prepared["kernel_revision"], prepared["kernel_tree"], prepared["kernel_snapshot"])
            == (profile.revision, profile.tree, profile.snapshot), "unexpected entry source bundle")
    require((previous["kernel_revision"], previous["kernel_tree"], previous["kernel_snapshot"])
            == (REVISION, TREE, SNAPSHOT), "unexpected parent source bundle")
    rustc, linker, z3, server, bwrap = (executable(path) for path in
                                       (args.rustc, args.linker, args.z3, args.server, args.bwrap))
    tools = {str(path): digest(path) for path in (rustc, linker, z3, server, bwrap, *map(Path, RUNTIME_FILES))}
    require(tools[str(linker)] == args.linker_sha256 and tools[str(bwrap)] == args.bwrap_sha256,
            "linker or bubblewrap differs from its declared pin")
    require(all(prepared["host_tools"].get(str(path)) == tools[str(path)] for path in (rustc, linker, z3)),
            "host tools differ from the authenticated bundle receipt")

    archive(checkout, profile.revision, [Path("draft/build/server"),
                                      *(PACKAGES / name for name in (*DEPENDENCIES, KERNEL, "bootstrap_scalar_stdio"))],
            run.root)
    observer = run.root / "observer"
    observer.mkdir()
    archive(checkout, READER_REVISION,
            [Path("draft/build/server/tests/bootstrap_spg_framing_e2e.py"), PACKAGES / "bootstrap_spg_framing"],
            observer)
    archived_parent = run.root / "entry-parent"
    archived_parent.mkdir()
    archive(checkout, REVISION, [PACKAGES / KERNEL], archived_parent)
    os.environ.update(RUSTC=str(rustc), Z3=str(z3), TMPDIR=str(run.root / "tmp"))
    sys.path.insert(0, str(run.root / "draft/build/server/tests"))
    suite = importlib.import_module(profile.suite_name)
    entry = importlib.import_module("bootstrap_scalar_recursive_entry_e2e")
    launcher = importlib.import_module("bootstrap_scalar_recursive_launcher_e2e")
    acceptance = profile(run, suite, reader, bundle, parent, rustc, linker, bwrap)
    upstream = run.root / "upstream.json"
    receipts = {str(path): digest(path) for path in (bound, parent_path)}
    seed = {"origin": "mcp_native_build"}
    try:
        if args.offline_seed_receipt:
            acceptance.phase = "offline-seed-link"
            path = args.offline_seed_receipt.resolve(strict=True)
            receipts[str(path)] = digest(path)
            rust, stage0 = verify_seed(path, bound, {str(path): tools[str(path)] for path in (rustc, linker, z3)})
            builds = {}
            for level in (0, 3):
                elf, builds[f"O{level}"] = acceptance.build(f"offline-{profile.reference_name}-reference-O{level}", level, rust)
                acceptance.offline_seeds[level] = elf
            seed = {"origin": "offline_rust_stage0", "producer": stage0["producer"], "builds": builds}
        acceptance.phase = "prepare-native-reference"
        host_inputs = acceptance.prepare_host_inputs(args, receipts, tools)
        with ExitStack() as stack:
            def wrap(module, name, replacement):
                original = getattr(module, name)
                stack.enter_context(patch.object(module, name, lambda *a, **kw: replacement(original, *a, **kw)))

            wrap(suite, "server", acceptance.server)
            wrap(suite, "first_generation", acceptance.observe_initial)
            wrap(suite, "prepare_producer", acceptance.observe_initial)
            for source in dict.fromkeys((suite, entry, launcher)):
                wrap(source, "observe_functions", acceptance.observe_source)
            wrap(suite, "run_cases", acceptance.run_cases)
            wrap(suite, "kernel", acceptance.run_frame)
            wrap(suite, profile.measure_name, acceptance.measure)
            acceptance.patch_suite(stack, entry, launcher)
            for name, implementation in (
                ("extract_parent", lambda _: archived_parent / PACKAGES / KERNEL),
                ("compile_rust", acceptance.link), ("run_rust", acceptance.run_program),
                ("missing_entry_control", acceptance.missing_entry),
            ):
                stack.enter_context(patch.object(suite, name, implementation))
            stack.enter_context(patch.object(
                sys, "argv", [str(suite.__file__), str(server), str(observer), "--receipt", str(upstream),
                              *acceptance.suite_arguments()],
            ))
            suite.main()
        require(acceptance.phase == "complete", "isolated entry measurement did not complete")
        require(not acceptance.offline_seeds or
                all(item["request"].get("snapshot_id") != profile.snapshot for item in acceptance.mcp_builds),
                "MCP built the entry kernel despite offline mode")
        require(tools == {path: digest(Path(path)) for path in tools}, "host tools changed")
        require(receipts == {path: digest(Path(path)) for path in receipts}, "input receipt changed")
        verify_bundle(bound)
        verify_bundle(parent_path)
        evidence = json.loads(upstream.read_bytes())
        evidence.update({
            "scope": profile.scope,
            "source_revision": profile.revision, "source_tree": profile.tree, "seed_production": seed,
            "host_tools": tools, "receipts": receipts, "remaining_mcp_builds": acceptance.mcp_builds,
            **host_inputs,
            "authenticated_fields": acceptance.authenticated, "authentication_invocations": acceptance.authentication_calls,
            "producer_invocations": acceptance.producer_calls,
            "isolated_invocations": acceptance.measured_calls, "actual_rust_links": run.commands,
            "built_executables": acceptance.builds,
        })
        result = run.root / "evidence.json"
        result.write_text(json.dumps(evidence, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        return result
    except Exception as exc:
        failure = {
            "scope": profile.failure_scope, "phase": acceptance.phase,
            "error": f"{type(exc).__name__}: {exc}", "producer_invocations": acceptance.producer_calls,
            "authentication_invocations": acceptance.authentication_calls,
            "isolated_invocations": acceptance.measured_calls, "actual_rust_links": run.commands,
        }
        (run.root / "failure.json").write_text(json.dumps(failure, indent=2) + "\n", encoding="utf-8")
        raise BootstrapError(f"{acceptance.phase}: {exc}\nFailure receipt: {run.root / 'failure.json'}") from exc


def main(profile=EntryAcceptance, description=__doc__):
    parser = argparse.ArgumentParser(description=description)
    for name in ("checkout", "bundle-receipt", "parent-bundle-receipt", "output", "server", "rustc", "z3",
                 "linker", "cargo-home"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    parser.add_argument("--offline-seed-receipt", type=Path)
    parser.add_argument("--bwrap", type=Path, default=Path("/usr/bin/bwrap"))
    for name in ("bwrap-sha256", "linker-sha256"):
        parser.add_argument(f"--{name}", required=True)
    profile.profile_arguments(parser)
    args = parser.parse_args()
    run = None
    try:
        run = Run(args.output.resolve(), args.cargo_home.resolve(strict=True))
        print(prove(args, run, profile))
    except (BootstrapError, OSError, ValueError, KeyError, subprocess.SubprocessError) as exc:
        if run is not None and not (run.root / "failure.json").exists():
            (run.root / "failure.json").write_text(json.dumps({
                "scope": profile.failure_scope, "phase": "preflight", "error": str(exc),
            }, indent=2) + "\n", encoding="utf-8")
        print(exc, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
