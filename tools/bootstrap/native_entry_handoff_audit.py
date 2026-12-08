"""Audit the frozen v17 own-entry producer against the isolated v19 launcher."""

import argparse
import json
from pathlib import Path
import subprocess
import sys
import tempfile

from bootstrap import seed_suite
from bootstrap.native_launch_producer import archive
from bootstrap.native_offline_seed import NET_REVISION, NET_SNAPSHOT, NET_TREE, REVISION, SNAPSHOT, TREE
from bootstrap.native_package_to_rust import sha256
from bootstrap.native_source_bundle import KERNEL, verify_bundle
from bootstrap.native_source_seam import IsolatedTransport, RUNTIME_FILES, bundle_fields
from bootstrap_conformance import BootstrapError, digest, executable, input_files, require


PRODUCER = "5d822ec12cd68b41246c3ec0c2a05226d89fad86"
PRODUCER_TREE = "bc72c095022c7c7e49057c81d7c2f978f84ef16b"
V17 = "4f43fe264395233932d6cca431737b7cc0bc01de"
V17_TREE = "685dbd0e9a4302975d61ca05c9ab142b6ec783f1"
V17_SNAPSHOT = "28c5822b033f9c0636a000cc4c12c3939aebcabb9f298f8a29130bdd60e80dbf"
ENTRY_PINS = ("implementation", "contract", "signature")
ENTRY_MODULES = ("field_end", "project_command_entry", "lower_command_entry")


def load_receipt(path, checksum, scope):
    require(digest(path) == checksum, f"{scope}: receipt SHA-256 differs")
    data = json.loads(path.read_bytes())
    require(data["scope"] == scope, f"unexpected receipt scope for {path}")
    return data


def verify_revision(checkout, revision, tree):
    actual = subprocess.run(
        ["/usr/bin/git", "-C", checkout, "rev-parse", f"{revision}^{{tree}}"],
        capture_output=True, check=True, text=True, timeout=30,
    ).stdout.strip()
    require(actual == tree, f"{revision}: published source tree differs")


def entry_identity(row):
    return dict(zip(ENTRY_PINS, (row[f"{name}_pin"] for name in ENTRY_PINS), strict=True)) | {
        "fields_sha256": row["fields_sha256"],
    }


def checked_elf(path, elf_sha256, rust_sha256):
    elf = executable(path)
    source = elf.with_suffix(".rs")
    with elf.open("rb") as stream:
        require(stream.read(4) == b"\x7fELF", f"{elf.name}: expected an ELF")
    require(digest(elf) == elf_sha256 and digest(source) == rust_sha256,
            f"{elf.name}: executable or Rust differs from its receipt")
    return elf, source


def compare_modules(gate, net, deps):
    comparisons = {}
    commands = {call["name"]: call for call in gate["commands"]}
    for level in ("O0", "O3"):
        old = gate["levels"][level]["seed_carried_modules"]
        current = net["levels"][level]["passes"][1]["producer"]["compiler_owned_inputs"]
        require(set(old) == set(current) == set(ENTRY_MODULES), f"{level}: producer module set differs")
        modules = {}
        for name in ENTRY_MODULES:
            before, after = old[name], current[name]
            require(before["origin"] == "stage0-built-v18"
                    and before["producer_elf_sha256"] == gate["levels"][level]["v18_native_target"]["sha256"],
                    f"{level} {name}: v18 carried provenance differs")
            old_call = commands[f"carry-{name}-{level}"]
            mode = "project-projector" if name == "field_end" else "project-launcher-projector"
            require(old_call["exit"] == 0 and old_call["argv"] == [
                gate["levels"][level]["v18_native_target"]["path"], mode,
                *(before[key] for key in ENTRY_PINS), *deps,
            ] and old_call["stdin"]["sha256"] == before["fields_sha256"]
                    and old_call["stdout_sha256"] == before["rust_sha256"],
                    f"{level} {name}: v18 carried invocation differs")
            pins = entry_identity(after["source_pins"])
            call = after["executed_request"]
            require(call["exit"] == 0 and (call["stdin_sha256"], call["stdout_sha256"], call["executable"]["sha256"])
                    == (pins["fields_sha256"], after["rust_sha256"], after["producer_elf_sha256"]),
                    f"{level} {name}: v19 producer invocation differs")
            same_fields = all(before[key] == value for key, value in pins.items())
            same_rust = before["rust_sha256"] == after["rust_sha256"]
            expected_origin = "producer_pass_1" if name == "field_end" else "stage0"
            require(after["origin"] == expected_origin and same_fields == same_rust == (name == "field_end"),
                    f"{level} {name}: frozen handoff boundary changed")
            modules[name] = {"same_canonical_fields": same_fields, "same_projected_rust": same_rust,
                             "v18": before | {"executed_request": old_call}, "v19": after}
        comparisons[level] = modules
    return comparisons


def audit(args):
    gate = load_receipt(args.gate_receipt, args.gate_sha256,
                        "adr016-authenticated-recursive-entry-profile-boundary")
    net = load_receipt(args.net_receipt, args.net_sha256, "isolated-authenticated-net-projection")
    require((net["source_revision"], net["source_tree"], net["seed_snapshot"]) == (NET_REVISION, NET_TREE, NET_SNAPSHOT),
            "expected the v19 reduction receipt")
    for revision, tree in ((PRODUCER, PRODUCER_TREE), (V17, V17_TREE), (NET_REVISION, NET_TREE)):
        verify_revision(args.checkout, revision, tree)
    own = gate["entry_fields"]["v17"]
    parent = gate["entry_fields"]["v16-control"]
    require(gate["revisions"]["v17"]["commit"] == V17 and own["snapshot"] == V17_SNAPSHOT
            and gate["revisions"]["v16-control"]["commit"] == REVISION and parent["snapshot"] == SNAPSHOT,
            "producer receipt source pins differ")
    reader, parent_bundle, reader_receipt = verify_bundle(args.parent_bundle_receipt)
    require((reader_receipt["kernel_revision"], reader_receipt["kernel_tree"], reader_receipt["kernel_snapshot"])
            == (REVISION, TREE, SNAPSHOT), "unexpected parent bundle")
    deps = tuple(seed_suite.SNAPSHOTS[name] for name in ("builtin", "stdlib"))
    require(tuple(net["dependencies"][name] for name in ("builtin", "stdlib")) == deps,
            "downstream dependency pins differ")

    bwrap = executable(args.bwrap)
    hosts = {str(path): digest(path) for path in (bwrap, *map(Path, RUNTIME_FILES))}
    require(hosts == {path: net["host_tools"][path] for path in hosts}, "isolated host tool or runtime changed")
    cached = {}
    for level in ("O0", "O3"):
        saved = gate["levels"][level]["own_entry_target"]
        cached[level] = checked_elf(args.gate_receipt.parent / f"own-launcher-{level}",
                                    saved["launcher"]["sha256"], saved["source_sha256"])
    last = net["levels"]["O3"]["passes"][1]
    downstream = last["launcher"]
    candidate, _ = checked_elf(args.net_compiler, downstream["executed_elf_sha256"], downstream["assembled_rust_sha256"])
    producer, _ = checked_elf(args.net_producer, last["producer"]["executed_elf_sha256"],
                              last["producer"]["assembled_rust_sha256"])
    selected = downstream["compiler_owned_inputs"]["command_main"]
    require(entry_identity(selected["source_pins"]) == {key: parent[key] for key in (*ENTRY_PINS, "fields_sha256")},
            "downstream entry does not select the authenticated v16 control")
    modules = compare_modules(gate, net, deps)
    calls = []
    with tempfile.TemporaryDirectory(prefix="adr016-entry-handoff-") as work:
        work = Path(work)
        archive(args.checkout, V17, tuple(seed_suite.PACKAGES / name for name in (*seed_suite.DEPENDENCIES, KERNEL)), work)
        v17_bundle = work / "bundle"
        seed_suite.write_bundle(v17_bundle, work, KERNEL, seed_suite.HOSTED,
                                snapshots=seed_suite.SNAPSHOTS | {KERNEL: V17_SNAPSHOT})
        bundle_hashes = input_files(v17_bundle)
        transport = IsolatedTransport(bwrap, reader, reader)
        transport.commands = calls
        rows = []
        for pin, bundle in ((own, v17_bundle), (parent, parent_bundle)):
            reader_pins = {f"{name}_pin": pin[name] for name in ENTRY_PINS} | {"fields_sha256": pin["fields_sha256"]}
            fields, _ = bundle_fields(transport, reader, bundle, pin["snapshot"], KERNEL, reader_pins, 16384)
            rows.append((("project-launcher-projector", *(pin[name] for name in ENTRY_PINS), *deps), fields))
        for level, (elf, rust) in cached.items():
            transport = IsolatedTransport(bwrap, reader, elf)
            transport.commands = calls
            own_args, own_row = rows[0]
            emitted = transport.call(f"v17-{level}-own", elf, *own_args, stdin=own_row)
            require(sha256(emitted) == gate["levels"][level]["own_entry_target"]["projected_entry_sha256"]
                    and rust.read_bytes().startswith(emitted + b"\n"),
                    f"{level}: saved launcher did not reproduce its own linked command entry")
            parent_args, parent_row = rows[1]
            transport.call(f"v17-{level}-downstream-entry", elf, *parent_args, stdin=parent_row, status=1)
        transport = IsolatedTransport(bwrap, reader, producer)
        transport.commands = calls
        baseline = transport.call("v19-O3-producer-published-entry", producer, *parent_args, stdin=parent_row)
        require(sha256(baseline) == selected["rust_sha256"], "v19 positive control Rust differs")
        transport.call("v19-O3-producer-v17-entry", producer, *own_args, stdin=own_row, status=1)
        transport = IsolatedTransport(bwrap, reader, candidate)
        transport.commands = calls
        transport.call("v19-O3-launcher-published-entry", candidate, *parent_args, stdin=parent_row, status=1)
        transport.call("v19-O3-launcher-v17-entry", candidate, *own_args, stdin=own_row, status=1)
        require(input_files(v17_bundle) == bundle_hashes, "v17 bundle changed during audit")

    return {
        "scope": "isolated-v17-v19-entry-handoff-boundary", "direct_handoff_admitted": False,
        "producer_revision": PRODUCER, "producer_tree": PRODUCER_TREE, "consumer_revision": NET_REVISION,
        "input_receipts": {"producer": args.gate_sha256, "consumer": args.net_sha256,
                           "reader": digest(args.parent_bundle_receipt)},
        "entries": {"v17": own, "v19_selected_v16": parent},
        "v17_bundle_files": bundle_hashes, "module_comparison": modules,
        "carried_compiler_backend": {
            level: {key: value for key, value in gate["levels"][level]["own_entry_target"]["seed_carried_backend"].items()
                    if key != "abi_exports_sha256"} for level in cached
        },
        "v17_specialized_projector_rust": {
            level: gate["levels"][level]["own_entry_target"]["specialized_projector_rust_sha256"] for level in cached
        },
        "host_inputs": {
            "isolated_tools": hosts, "v17_stdio": gate["host_stdio"],
            "v17_adapters": {level: gate["levels"][level]["own_entry_target"]["host_adapter_sha256"]
                             for level in cached},
            "v17_backend_abi_exports": {
                level: gate["levels"][level]["own_entry_target"]["seed_carried_backend"]["abi_exports_sha256"]
                for level in cached
            },
            "v19_stdio": downstream["build"]["stdio_archive"],
        },
        "isolated_invocations": calls,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "gate-receipt", "net-receipt", "net-compiler", "net-producer",
                 "parent-bundle-receipt"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    for name in ("gate-sha256", "net-sha256"):
        parser.add_argument(f"--{name}", required=True)
    parser.add_argument("--bwrap", type=Path, default=Path("/usr/bin/bwrap"))
    args = parser.parse_args()
    try:
        print(json.dumps(audit(args), indent=2, sort_keys=True))
    except (BootstrapError, KeyError, OSError, ValueError, subprocess.SubprocessError) as exc:
        print(exc, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
