"""Prove exact Echo package admission and field export without a server process."""

import argparse
from hashlib import sha256
import io
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile

from bootstrap_conformance import BootstrapError, Run, TARGET, digest, executable, native_artifact, require


SOURCE = "fb587274bde200c462db2ff2cacdd25fd4098f7b"
TREE = "45e67021fc940288d39cedc54ad9c3cd744fb19e"
EXAMPLE = Path("draft/examples/0002-echo")
PACKAGES = Path("draft/packages")
PINS = (
    "selected-fields", "0002-echo.main",
    "b60b169b7ac668ab38951698f6c33323ef12c0804ead767551b0dfaa52f00227",
    "272f9d830d9151204ba977a6cb739316bcc57575985265f2b823ee0f167b4e0a",
    "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509",
    "db81768e3d6e813f315bc28fb67fa8909a31cbbfdd7f181ddf5d7b968f63159d",
)
DEPENDENCIES = {
    "builtin": ("0.4.32", "d0526cf34cc93eb289651b5201d37f7a698bf0cbbdc7f10014e7a1631d66ca1f", {}),
    "stdlib": ("0.9.41", "8055227a67e51e68cc31ea0679da42cea4d8a70a96dee7938c583da9506f4c1c",
               {"builtin": "0.4.32", "syscalls": "39"}),
    "syscalls": ("39", "01727a36a17aa09cb464d3bcbc3f294534c9966636f925fd4c6d581420c01661",
                 {"builtin": "0.4.32"}),
}
FIELD_SHA = "ff9ab680a2357f33092b5802f52a0c44546d184bafa7c1ce60fadccec3187b87"
READER_RUST = "6cc51747c6b60391a32115bf9422b19ebc36443d378edc5aeaeb55851e37ad18"
HELPER_READER_REVISION = "ab3a56d392fc9d2b9dda45acbfe714f942fd8108"
HELPER_READER_SNAPSHOT = "ca27a4dae9865a12d274da8b9bd08363d65f027d70d682c4f8313a21d429db14"
OBSERVER = "1fa2f839594327e81f53ab688061818c3bac4ea4889d69e7c2e3755986262432"
RUSTC = "f8d033fd72e878ec60493788c8bffec2e6c154dcab6f0cb4c145af8ada26a7ed"
LINKER = "a23ecab8ff08f09ad8c80602c2c5df7f49e09c25905cb8975902e101bf72635f"
WRAPPERS = """
pub fn sha256(input: &[u8], output: &mut [u8]) -> bool {
    llmlang_source_b137446b62f21a9bb3cc3685db4ca68ac279238d0839abf611e5cf5e8ec929e9(input, output)
}
pub fn frame_lengths(header: &[u8]) -> u64 {
    llmlang_source_29f94a3a42a2441fc0587a5fc365f719cf00c968b373dfb19b6a7ac832d636e3(header)
}
pub fn lz4_decode(input: &[u8], output: &mut [u8]) -> bool {
    llmlang_source_c1b40fe6f844ade82f62c61c2e140980cca551294bac051a9e42cea871e20491(input, output)
}
pub fn typed_fields(record: &[u8], mode: u8, fields: &mut [u8]) -> bool {
    llmlang_source_c0c639f3efcd51dac2606990ede210ead29a16dc080615443f2090f53537acd4(record, mode, fields)
}
pub fn export_fields(record: &[u8], fields: &[u8], count: u8) -> Vec<u8> {
    llmlang_source_5afdaf521125f45334465401962548574ecb08fed2642580764b07f167987c37(record, fields, count)
}
"""


def load_frozen(run, checkout):
    git = executable(Path("/usr/bin/git"))
    require(run.command("tree", git, "-C", checkout, "rev-parse", f"{SOURCE}^{{tree}}").stdout.strip().decode()
            == TREE, "Echo source tree differs from pin")
    members = (EXAMPLE, *(PACKAGES / name for name in DEPENDENCIES))
    data = run.command("archive", git, "-C", checkout, "archive", SOURCE, *members).stdout
    root = run.root / "frozen-source"
    root.mkdir()
    with tarfile.open(fileobj=io.BytesIO(data)) as source:
        source.extractall(root, filter="data")
    return root


def authority(root):
    packages = {
        EXAMPLE: ("1", PINS[2], {"builtin": "0.4.32", "stdlib": "0.9.41"}),
        **{PACKAGES / name: pins for name, pins in DEPENDENCIES.items()},
    }
    result = {}
    for path, (version, snapshot, dependencies) in packages.items():
        directory = root / path
        selection = json.loads((directory / "package.json").read_bytes())
        manifest = json.loads((directory / "manifest.json").read_bytes())
        require(selection["name"] == path.name and selection["selection"]["version"] == version
                and selection["snapshot_id"] == snapshot and manifest["dependencies"] == dependencies,
                f"{path}: pinned dependency closure differs")
        dumps = sorted(directory.glob("*.dump"))
        indices = sorted(directory.glob("*.index.json"))
        require(dumps and {p.with_suffix(".index.json") for p in dumps} == set(indices),
                f"{path}: dump/index inventory differs")
        files = [*dumps, *indices, directory / "manifest.json", directory / "package.json"]
        require(all(0 < p.stat().st_size <= 1_048_576 for p in files), f"{path}: file exceeds proof bound")
        result[path.as_posix()] = [(p.name, p.stat().st_size, digest(p)) for p in files]
    return result


def rust_array(data):
    return "[" + ",".join(str(byte) for byte in data) + "]"


def write_authority(destination, inventory):
    lines = ["const AUTHORITY: [&[(&str, usize, [u8; 32])]; 4] = ["]
    for entries in inventory.values():
        lines.append("    &[")
        for name, size, checksum in entries:
            lines.append(f"        ({json.dumps(name)}, {size}, {rust_array(bytes.fromhex(checksum))}),")
        lines.append("    ],")
    lines.extend(["];", f"const PINS: [&str; 6] = {json.dumps(PINS)};",
                  f"const FIELD_SHA: [u8; 32] = {rust_array(bytes.fromhex(FIELD_SHA))};"])
    destination.write_text("\n".join(lines) + "\n")


def native_fields(run, observer, package):
    fields = bytearray()
    for table in ("functions", "function_signatures"):
        data = (package / f"{table}.dump").read_bytes()
        result = subprocess.run([observer, table], input=data, capture_output=True, timeout=15,
                                cwd=run.root, env=run.environment)
        require(result.returncode == 0 and not result.stderr and result.stdout, f"observer refused {table}")
        run.commands.append({
            "name": f"observer-{table}", "argv": [str(observer), table], "exit": result.returncode,
            "stdin_sha256": sha256(data).hexdigest(), "stdout_sha256": sha256(result.stdout).hexdigest(),
            "stderr_sha256": sha256(result.stderr).hexdigest(),
        })
        fields.extend(result.stdout)
    require(len(fields) == 629 and sha256(fields).hexdigest() == FIELD_SHA, "native observer output differs")
    (run.root / "native-fields.bin").write_bytes(fields)
    return bytes(fields)


def invocation(source):
    return (PINS[0], source / EXAMPLE, *PINS[1:], source / PACKAGES)


def rejection_controls(run, source):
    argv = invocation(source)
    wrong = {f"wrong-{name}": (*argv[:i], "0" * 64, *argv[i+1:])
             for i, name in enumerate(("interface", "snapshot", "implementation", "contract", "signature"), 2)}
    wrong["missing-dependency-argument"] = argv[:-1]
    wrong["wrong-package"] = (argv[0], source / PACKAGES / "stdlib", *argv[2:])
    for label, path, operation in (
        ("changed-function", EXAMPLE / "functions.dump", "flip"),
        ("changed-binding-index", EXAMPLE / "bindings.index.json", "flip"),
        ("truncated-process-contracts", EXAMPLE / "contract_rules.dump", "truncate"),
        ("wrong-stdlib-version", PACKAGES / "stdlib/package.json", "version"),
        ("changed-transitive-dependency", PACKAGES / "syscalls/functions.dump", "flip"),
        ("missing-builtin-manifest", PACKAGES / "builtin/manifest.json", "remove"),
        ("extra-table", EXAMPLE / "unadmitted.dump", "create"),
        ("symlinked-signature", EXAMPLE / "function_signatures.dump", "symlink"),
    ):
        copy = run.root / label
        shutil.copytree(source, copy)
        target = copy / path
        if operation == "remove":
            target.unlink()
        elif operation == "symlink":
            target.unlink()
            target.symlink_to(source / path)
        elif operation == "create":
            target.write_bytes(b"extra")
        elif operation == "version":
            selection = json.loads(target.read_bytes())
            selection["selection"]["version"] = "0.9.40"
            target.write_text(json.dumps(selection, separators=(",", ":")) + "\n")
        else:
            data = target.read_bytes()
            target.write_bytes(data[:-1] if operation == "truncate" else data[:-1] + bytes([data[-1] ^ 1]))
        wrong[label] = invocation(copy)
    return wrong


def verify(args):
    checkout = args.checkout.resolve(strict=True)
    run = Run(args.output.resolve(), args.output.resolve())
    reader = args.reader_rust.resolve(strict=True)
    observer, rustc, linker = map(executable, (args.native_observer, args.rustc, args.linker))
    for path, pin in ((reader, READER_RUST), (observer, OBSERVER), (rustc, RUSTC), (linker, LINKER)):
        require(digest(path) == pin, f"{path.name}: expected pinned bytes")
    frozen = load_frozen(run, checkout)
    inventory = authority(frozen)
    expected = native_fields(run, observer, frozen / EXAMPLE)
    write_authority(run.root / "echo_authority.rs", inventory)
    helper_source = run.root / "echo_reader_helpers.rs"
    helper_source.write_bytes(reader.read_bytes() + WRAPPERS.encode())
    gate_source = run.root / "echo_fields_gate.rs"
    shutil.copyfile(Path(__file__).with_name("echo_fields_gate.rs"), gate_source)
    relocated = run.root / "relocated"
    shutil.copytree(frozen, relocated)
    wrong = rejection_controls(run, frozen)
    levels = {}
    for level in (0, 3):
        flags = ("--edition=2021", "--target", TARGET, "-C", f"opt-level={level}", "-C", "overflow-checks=yes")
        archive = run.root / f"libecho_reader_helpers_O{level}.rlib"
        run.command(f"helpers-O{level}", rustc, *flags, "--crate-type", "rlib", "--crate-name", "echo_reader_helpers",
                    helper_source, "-o", archive)
        gate = run.root / f"echo-fields-O{level}"
        run.command(f"link-O{level}", rustc, *flags, "-C", f"linker={linker}",
                    "--extern", f"echo_reader_helpers={archive}", gate_source, "-o", gate)
        for name, source in (("canonical", frozen), ("relocated", relocated)):
            result = run.command(f"{name}-O{level}", gate, *invocation(source))
            require(result.stdout == expected and not result.stderr, f"{name}: Echo export differs from native observer")
        for name, argv in wrong.items():
            result = run.command(f"{name}-O{level}", gate, *argv, exit_status=1)
            require(not (result.stdout or result.stderr), f"{name}: refused input emitted bytes")
        levels[f"O{level}"] = {"elf": native_artifact(gate), "helper_archive_sha256": digest(archive),
                              "refusals": list(wrong), "matching_exports": 2}
    report = {
        "scope": "exact-echo-package-field-admission", "source": SOURCE, "tree": TREE,
        "reader_source": HELPER_READER_REVISION, "reader_snapshot": HELPER_READER_SNAPSHOT,
        "reader_rust_sha256": READER_RUST, "gate_rust_sha256": digest(gate_source),
        "authority_rust_sha256": digest(run.root / "echo_authority.rs"),
        "native_observer": native_artifact(observer), "entry_pins": PINS, "dependencies": DEPENDENCIES,
        "required_files": inventory, "fields_bytes": len(expected), "fields_sha256": FIELD_SHA,
        "levels": levels, "commands": run.commands,
    }
    path = run.root / "echo-fields.json"
    path.write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    return path


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "output", "reader-rust", "native-observer", "rustc", "linker"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    try:
        print(verify(parser.parse_args()))
    except (BootstrapError, OSError, ValueError, KeyError, subprocess.SubprocessError, tarfile.TarError) as exc:
        print(exc, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
