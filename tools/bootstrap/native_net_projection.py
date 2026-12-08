"""Authenticate and isolate the two-pass reduction of seed-only projector inputs."""

import json
from pathlib import Path
import sys
from unittest.mock import patch

from bootstrap.native_launch_producer import READER_SNAPSHOT, STDIO_SNAPSHOT
from bootstrap.native_offline_seed import NET_REVISION, NET_SNAPSHOT, NET_TREE
from bootstrap.native_package_to_rust import sha256
from bootstrap.native_recursive_entry import AUTHENTICATED, EntryAcceptance, main
from bootstrap.native_recursive_validator import REVISION, SNAPSHOT
from bootstrap.seed_suite import DEPENDENCIES, PACKAGES, SNAPSHOTS
from bootstrap_conformance import TARGET, digest, input_files, require


REGENERATED = {"command_main": "canonical-entry", "field_end": "field_end",
               "emitter_projector": "emitter_projector"}


def request_fingerprint(call):
    return (call["name"].split(":", 1)[1], call["argv"][1:], call["exit"],
            call["stdin_sha256"], call["stdout_sha256"], call["stderr_sha256"])


class NetAcceptance(EntryAcceptance):
    revision, tree, snapshot = NET_REVISION, NET_TREE, NET_SNAPSHOT
    scope = "isolated-authenticated-net-projection"
    failure_scope = "failed-authenticated-net-projection"
    suite_name = "bootstrap_scalar_net_projection_e2e"
    reference_name = "net"
    measure_name = "measure"
    regenerated = REGENERATED
    removed_seed_modules = ("emitter_projector",)
    previous_launcher_count = 18
    previous_producer_count = 2
    carried_launcher_count = 16
    producer_omissions = ("field_end",)
    authenticated_roles = (*AUTHENTICATED, "field_end", "emitter_projector")

    @staticmethod
    def profile_arguments(parser):
        parser.add_argument("--stdio-receipt", type=Path)
        parser.add_argument("--stdio-receipt-sha256")

    def prepare_host_inputs(self, args, receipts, tools):
        require(bool(args.stdio_receipt) == bool(args.stdio_receipt_sha256),
                "provide both the host stdio receipt and its SHA-256")
        if args.stdio_receipt is None:
            return {}
        path = args.stdio_receipt.resolve(strict=True)
        require(digest(path) == args.stdio_receipt_sha256, "host stdio receipt differs")
        record = json.loads(path.read_bytes())
        package = "bootstrap_scalar_stdio"
        snapshots = {name: SNAPSHOTS[name] for name in DEPENDENCIES} | {package: STDIO_SNAPSHOT}
        request = {"snapshot_id": STDIO_SNAPSHOT, "target": "linux-x86_64", "optimize": True}
        require(record["scope"] == "adr016-v14-host-stdio-archive"
                and record["producer"] == "host-mcp-build-package"
                and record["revision"] == "f682269b5a4f64608e5ab5c26a2290826429e98e"
                and record["request"] == request and record["package_snapshots"] == snapshots
                and record["tools"]["rustc"]["sha256"] == tools[str(self.rustc)],
                "host stdio handoff pins differ")
        require(record["source_files"] == {
            name: input_files(self.run.root / PACKAGES / name) for name in snapshots
        }, "host stdio handoff byte inputs differ from v19")
        path_archive = path.with_name("libllmlang_native.rlib")
        receipts[str(path_archive)] = digest(path_archive)
        require(record["archive"] == {"name": path_archive.name, "sha256": receipts[str(path_archive)]},
                "host stdio archive differs")
        with path_archive.open("rb") as stream:
            require(stream.read(8) == b"!<arch>\n", "invalid host stdio archive")
        receipts[str(path)] = args.stdio_receipt_sha256
        self.host_builds[json.dumps(request, sort_keys=True)] = {
            "artifact": str(path_archive), "exports": record["exports"],
        }
        return {"host_stdio_handoff": {
            "receipt": str(path), "request": request, "producer": record["producer"],
            "revision": record["revision"], "archive": record["archive"], "package_snapshots": snapshots,
        }}

    def patch_suite(self, stack, entry, launcher):
        stack.enter_context(patch.object(self.suite, "missing_symbol_control", self.missing_symbol))
        self.assemble_launcher = entry.runtime_source
        self.closure = launcher.RUNTIME
        self.outputs = {}
        self.producer_transport = self.suite.TRANSPORT

    def run_cases(self, original, path, requests, *, cwd=None):
        outputs = super().run_cases(original, path, requests, cwd=cwd)
        if self.measuring:
            require(path.name not in self.outputs, f"duplicate measured candidate {path.name}")
            require(all(bool(outputs[name]) == (status == 0) for name, _, _, status in requests),
                    f"{path.name}: unexpected projection output")
            self.outputs[path.name] = outputs
        return outputs

    def missing_symbol(self, _work, name, source, level, symbol, archive=None):
        label = f"missing-{name}-O{level}"
        path = self.run.root / f"{label}.rs"
        path.write_bytes(source)
        elf = self.run.root / label
        command = [self.rustc, "--edition=2021", "--target", TARGET, "-C", f"linker={self.linker}",
                   "-C", f"opt-level={level}", "-C", "overflow-checks=yes"]
        if archive is not None:
            command += ["--extern", f"llmlang_native={archive}"]
        result = self.run.command(label, *command, path, "-o", elf, exit_status=1)
        require(b"E0425" in result.stderr and symbol.encode() in result.stderr
                and not result.stdout and not elf.exists(), f"{label}: missing symbol was not rejected")
        return {"exit_status": result.returncode, "diagnostic": "E0425", "missing_symbol": symbol,
                "rust_sha256": digest(path), "link": self.run.commands[-1]}

    def measure(self, original, work, prepared, entry_cases, requests, receipt, *inputs):
        require(set(self.authenticated) == set(self.authenticated_roles),
                "expected seven authenticated source roles")
        require((receipt["parent_commit"], receipt["parent_snapshot"], receipt["seed_snapshot"],
                 receipt["reader_snapshot"], receipt["stdio_snapshot"])
                == (REVISION, SNAPSHOT, self.snapshot, READER_SNAPSHOT, STDIO_SNAPSHOT),
                "published preparation pins differ")
        require(receipt["dependencies"] == {name: SNAPSHOTS[name] for name in ("builtin", "stdlib")},
                "published projection dependencies differ")
        self.retired_seeds = {str(item["seed"]): digest(item["seed"]) for item in prepared.values()}
        if self.offline_seeds:
            require(set(self.retired_seeds) == set(map(str, self.offline_seeds.values())),
                    "published suite used a different reference kernel")
        initial = {level: (data["source_modules"].copy(), data["entry_producer"].copy(), data["baseline"])
                   for level, data in prepared.items()}
        self.measuring = True
        self.phase = "isolated-net-projection"
        original(work, prepared, entry_cases, requests, receipt, *inputs)
        require(all(not Path(path).exists() for path in self.retired_seeds), "native seed was not retired")
        require(not {call["executable"]["sha256"] for call in self.measured_calls}
                & set(self.retired_seeds.values()), "native seed appears in measured process journal")
        receipt["retired_seeds"] = self.retired_seeds
        self.check_net_lineage(receipt, initial)
        self.phase = "complete"

    def measured_candidate(self, name, expected, builds):
        build = builds[name]
        rust = self.run.root / f"{name}.rs"
        require(rust.read_bytes() == expected and digest(rust) == build["rust_sha256"],
                f"{name}: linked Rust differs from assembled producer bytes")
        calls = [call for call in self.measured_calls if call["name"].split(":", 1)[0] == name]
        require(calls and all(call["executable"]["sha256"] == build["artifact"]["sha256"] for call in calls),
                f"{name}: measured executable differs from linked executable")
        return build, calls

    def check_net_lineage(self, receipt, initial):
        builds = {Path(build["artifact"]["path"]).name: build for build in self.builds}
        level_fingerprints = {}
        for opt, (modules, warmup, projected) in initial.items():
            label = f"O{opt}"
            level = receipt["levels"][label]
            first_modules = level["stage0_compiler_owned_outputs"]
            carried = {name: data for name, data in modules.items() if name not in self.regenerated}
            field = warmup.pop("field_end")
            field_producer = self.seed_producer(first_modules["field_end"], self.observed["field_end"])
            fingerprints = []
            carried_producer = self.carried_producer(warmup)
            for step in level["passes"]:
                generation = step["generation"]
                producer = step["producer"]
                launcher = step["launcher"]
                p_name, l_name = f"producer-{label}-{generation}", f"compiler-{label}-{generation}"
                producer_rust = self.producer_modules(warmup, field, label, generation)
                p_src = b"\n".join([*producer_rust.values(), self.producer_transport])
                p_build, p_calls = self.measured_candidate(p_name, p_src, builds)
                field_record = producer["compiler_owned_inputs"]["field_end"]
                require(field_record["origin"] == ("stage0_warmup" if generation == 1 else "producer_pass_1"),
                        "producer field reader origin differs")
                self.pin_module(field_record, "field_end", field_producer)
                for name in carried_producer:
                    record = producer["compiler_owned_inputs"][name]
                    self.pin_module(record, name, self.seed_producer(record, self.observed[name]))
                replacements = {}
                for name, case in self.regenerated.items():
                    data, call = self.result_for(p_calls, p_name, case)
                    require(call["stdin_sha256"] == self.observed[name]["fields_sha256"],
                            f"{name}: producer did not consume authenticated fields")
                    self.pin_module(producer["outputs"][name], name, call)
                    linked = launcher["compiler_owned_inputs"][name]
                    require(linked["origin"] == f"producer_pass_{generation}", f"{name}: launcher origin differs")
                    self.pin_module(linked, name, call)
                    replacements[name] = data
                launch_modules = {**carried, **replacements}
                for name in carried:
                    record = launcher["compiler_owned_inputs"][name]
                    self.pin_module(record, name, self.seed_producer(record, self.observed[name]))
                controls = level["negative_link_controls"]
                if generation == 1:
                    omissions = {"command_main": "launcher_without_entry",
                                 **{name: f"launcher_without_{name}" for name in self.removed_seed_modules}}
                    for name, control in omissions.items():
                        omitted = {key: data for key, data in launch_modules.items() if key != name}
                        require(controls[control]["rust_sha256"] == sha256(self.assemble_launcher(omitted, projected)),
                                f"{control}: missing module input differs")
                else:
                    for name in self.producer_omissions:
                        omitted = b"\n".join([*(data for key, data in producer_rust.items() if key != name),
                                              self.producer_transport])
                        control = controls[f"producer_without_{name}"]
                        require(control["rust_sha256"] == sha256(omitted) and control["missing_symbol"] == name,
                                f"{name}: omitted producer input or symbol differs")
                l_src = self.assemble_launcher(launch_modules, projected)
                l_build, l_calls = self.measured_candidate(l_name, l_src, builds)
                for part, build in ((producer, p_build), (launcher, l_build)):
                    require(part["assembled_rust_sha256"] == build["rust_sha256"]
                            and part["executed_elf_sha256"] == build["artifact"]["sha256"],
                            "measured link differs from published receipt")
                    part["build"] = build
                for name in self.closure:
                    record = launcher["compiler_owned_inputs"][name]
                    prior = (self.seed_producer(record, self.observed[name]) if generation == 1
                             else previous_outputs[name])
                    self.pin_module(record, name, prior)
                projected = self.outputs[l_name]
                previous_outputs = {}
                for name in self.closure:
                    _, call = self.result_for(l_calls, l_name, name)
                    self.pin_module(launcher["runtime_outputs"][name], name, call)
                    previous_outputs[name] = call
                field = replacements["field_end"]
                _, field_producer = self.result_for(p_calls, p_name, "field_end")
                extra = self.check_pass(step, label, replacements, builds)
                fingerprints.append((p_build["rust_sha256"], l_build["rust_sha256"], extra,
                                     [request_fingerprint(call) for call in p_calls + l_calls]))

            require(len(fingerprints) == 2 and len(carried) == self.carried_launcher_count and len(warmup) == 2,
                    "unexpected generation count or seed-only module set")
            require(level["stage0_only_compiler_modules"] == {
                "before": {"launcher": self.previous_launcher_count, "producer_only": self.previous_producer_count,
                           "total": self.previous_launcher_count + self.previous_producer_count},
                "after": {"launcher": len(carried), "producer_only": len(carried_producer),
                          "total": len(carried) + len(carried_producer)},
            }, "net count differs from actual linked modules")
            require(set(level["negative_link_controls"]) == {
                "launcher_without_entry", *(f"producer_without_{name}" for name in self.producer_omissions),
                *(f"launcher_without_{name}" for name in self.removed_seed_modules),
            }, "missing required link controls")
            level_fingerprints[label] = fingerprints

        require(set(level_fingerprints) == {"O0", "O3"}
                and level_fingerprints["O0"] == level_fingerprints["O3"],
                "assembled Rust or measured process results differ across O0/O3")
        receipt["cross_optimization_parity"] = {"assembled_rust": True, "statuses_and_io_bytes": True}

    def carried_producer(self, warmup):
        return warmup

    def producer_modules(self, warmup, field, label, generation):
        return {**warmup, "field_end": field}

    def check_pass(self, step, label, replacements, builds):
        return ()

    def result_for(self, calls, executable, case):
        matches = [call for call in calls if call["name"] == f"{executable}:{case}"]
        require(len(matches) == 1 and matches[0]["exit"] == 0, f"missing successful {executable}:{case}")
        data = self.outputs[executable][case]
        require(matches[0]["stdout_sha256"] == sha256(data), f"{case}: measured bytes differ")
        return data, matches[0]

    def pin_module(self, record, name, call):
        require(record["rust_sha256"] == call["stdout_sha256"]
                and record["producer_elf_sha256"] == call["executable"]["sha256"],
                f"{name}: linked module differs from observed producer output")
        record["source_pins"] = self.observed[name]
        record["executed_request"] = call


if __name__ == "__main__":
    sys.exit(main(NetAcceptance, __doc__))
