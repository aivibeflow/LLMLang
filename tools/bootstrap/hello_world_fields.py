"""Build and probe the exact Hello World authored package-directory reader.

The profile binds the authoritative v15 dump/index pairs and declarations to
the committed source and dependency trees. It admits byte-identical copies of
those inputs. Process cases and proof records are authenticated as opaque data.
"""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import shutil
import sys
from unittest.mock import patch

from bootstrap import seed_suite
from bootstrap.native_launch_producer import archive
from bootstrap_conformance import BootstrapError, Run, TARGET, digest, executable, require

SOURCE = "fb587274bde200c462db2ff2cacdd25fd4098f7b"
TREE = "45e67021fc940288d39cedc54ad9c3cd744fb19e"
READER = "ab3a56d392fc9d2b9dda45acbfe714f942fd8108"
NAME = "0001-hello-world"
EXAMPLE = Path("draft/examples") / NAME
PROFILE = "bootstrap_hello_fields"
SNAPSHOT = "58da64c0065c0b98706c5bd807eb8be9528812fad3d9bc6415e93dbdf3950375"
IMPLEMENTATION = "d410c6577582f3ae3d005fe518b1a0a328fb5c84887350d0f61c04b7b06026e3"
CONTRACT = "4c66a446515e5c5efe5fa031765ec222d3c2cf3d54c1051fa15f241c51fe68f5"
SIGNATURE = "d2b7b1e4cf2da8dd72357b07d33b41a272c5770015e917ac85fdcd25dd83827c"
PLAIN = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
EMPTY_SHA = sha256(b"").hexdigest()
FIELD_SHA = "b4432e53f0dde1a40379d7f4d043a8d2efdd04ac8fb86f7d0b18333c19a2ebaa"
HELPERS = {
    "SHA": '(input: ByteSlice, output: "&mut [U8]") -> Bool',
    "PATH": '(directory: ByteSlice, suffix: ByteSlice) -> ByteVec',
    "READ": '(path: ByteSlice, bytes: "&mut [U8]") -> Usize',
    "FRAME": '(header: ByteSlice) -> U64',
    "LZ4": '(block: ByteSlice, output: "&mut [U8]") -> Bool',
    "TYPED": '(record: ByteSlice, mode: U8, fields: "&mut [U8]") -> Bool',
    "EXPORT": '(record: ByteSlice, fields: ByteSlice, count: U8) -> ByteVec',
    "WRITE": '(bytes: ByteSlice) -> I32',
}

# Authenticate every file before releasing output. Decode the selected dumps
# from the same buffer that was authenticated.
ENTRY = r'''
{
    if slice::len(args) != 8 { return 1; }
@PINS@
    if slice::len(args[1]) == 0 || slice::len(args[1]) > 4096 || args[1][0] != b'/'
        || slice::len(args[7]) == 0 || slice::len(args[7]) > 4096 || args[7][0] != b'/' { return 1; }
    let paths = [@PATHS@];
    let sizes = [@SIZES@];
    let hashes = [@HASHES@];
    let mut input = [0_u8; @BOUND@];
    let mut output = stdlib::to_vec(&b""[..]);
    let mut file: Usize = 0;
    while file < slice::len(paths) {
        let root = if file < @ROOT_FILES@ { &args[1][..] } else { &args[7][..] };
        let path = call("@PATH@", "@PLAIN@", root, paths[file]);
        let size = sizes[file];
        let length = call("@READ@", "@PLAIN@", &path[..], &mut input[..size + 1]);
        if length != size + 2 { return 1; }
        let mut digest = [0_u8; 32];
        if !call("@SHA@", "@PLAIN@", &input[..size], &mut digest[..])
            || &digest[..] != hashes[file] { return 1; }
        if file == @FUNCTION@ || file == @SIGNATURE@ {
            let lengths = call("@FRAME@", "@PLAIN@", &input[8..48]);
            let compressed = (lengths & 4294967295_u64) as Usize;
            let length = (lengths >> 32) as Usize;
            let mut raw = [0_u8; @RAW_BOUND@];
            if compressed + 48 != size || length == 0 || length > @RAW_BOUND@
                || !call("@LZ4@", "@PLAIN@", &input[48..size], &mut raw[..length]) { return 1; }
            let mut fields = [0_u8; 64];
            let mode = if file == @FUNCTION@ { 1u8 } else { 2u8 };
            let count = if file == @FUNCTION@ { 6u8 } else { 2u8 };
            if !call("@TYPED@", "@PLAIN@", &raw[..length], mode, &mut fields[..]) { return 1; }
            let exported = call("@EXPORT@", "@PLAIN@", &raw[..length], &fields[..], count);
            if slice::len(exported) == 0 { return 1; }
            stdlib::extend_from_slice(output, &exported[..]);
        }
        file += 1;
    }
    call("@WRITE@", "@PLAIN@", &output[..])
}
'''


def literal(value):
    return '&b"' + "".join(f"\\x{byte:02x}" for byte in value) + '"[..]'


def authoritative(package):
    files = sorted(package.glob("*.dump"))
    require(files and {p.name.removesuffix(".dump") for p in files} ==
            {p.name.removesuffix(".index.json") for p in package.glob("*.index.json")},
            f"{package}: table inventory differs")
    return [*files, *(p.with_suffix(".index.json") for p in files),
            package / "manifest.json", package / "package.json"]


def reader_rows(source):
    directory = source / seed_suite.PACKAGES / "bootstrap_spg_framing"
    signatures = {row["functionSignatureHash"]: row["functionSignatureContent"]
                  for row in json.loads((directory / "function_signatures.json").read_bytes())}
    return {row["implHash"]: (signatures[row["functionSignatureHash"]], row["canonicalBody"])
            for row in json.loads((directory / "functions.json").read_bytes())
            if row["providedContractHash"] == PLAIN and row["arch"] == row["os"] == ""}


def build_entry(source, rows):
    package = source / EXAMPLE
    root = authoritative(package)
    deps = source / seed_suite.PACKAGES
    inventory = [(p, "/" + p.relative_to(package).as_posix()) for p in root]
    for name in seed_suite.DEPENDENCIES:
        inventory.extend((p, "/" + p.relative_to(deps).as_posix()) for p in authoritative(deps / name))
    function = root.index(package / "functions.dump")
    signature = root.index(package / "function_signatures.dump")
    # Projection is in function/signature order even though the table names sort differently.
    require(function == signature + 1, "unexpected selected table positions")
    inventory[signature], inventory[function] = inventory[function], inventory[signature]
    function, signature = signature, function
    raw_bound = max(int.from_bytes(inventory[i][0].read_bytes()[12:16], "little") for i in (function, signature))
    require(0 < raw_bound <= 16384, "unexpected selected record size")
    table = [(name, file.stat().st_size, digest(file)) for file, name in inventory]
    bound = max(size for _, size, _ in table) + 1
    require(bound <= 1048576, "exact source file exceeds read bound")
    pins = dict(zip((0, 2, 3, 4, 5, 6), ("selected-fields", f"{NAME}.main", SNAPSHOT,
                                            IMPLEMENTATION, CONTRACT, SIGNATURE)))
    values = {
        "PINS": "\n".join(f"    if &args[{pos}][..] != b{json.dumps(pin)} {{ return 1; }}"
                          for pos, pin in pins.items()),
        "PATHS": ", ".join(f'&b"{name}"[..]' for name, _, _ in table),
        "SIZES": ", ".join(f"{size}usize" for _, size, _ in table),
        "HASHES": ", ".join(literal(bytes.fromhex(value)) for _, _, value in table),
        "ROOT_FILES": len(root), "FUNCTION": function, "SIGNATURE": signature, "BOUND": bound,
        "RAW_BOUND": raw_bound, "PLAIN": PLAIN,
    }
    for helper, expected in HELPERS.items():
        pin, = (key for key, (signature, _) in rows.items() if signature == expected)
        values[helper] = pin
    body = ENTRY
    for key, value in values.items():
        body = body.replace(f"@{key}@", str(value))
    return body, table


def publish(run, checkout, server_binary, source, body, rows, *, profile=PROFILE):
    sys.path.insert(0, str(checkout / "draft/build/server/tests"))
    from mcp_e2e import apply_request, local, scope, server, shutdown_suite_daemons

    with patch.dict("os.environ", run.environment, clear=True):
        try:
            with server(server_binary, run.root / "publish-state") as client:
                imports = {}
                for dep in seed_suite.DEPENDENCIES:
                    imports[dep] = client.call("import_package", {"path": str(source / seed_suite.PACKAGES / dep)})
                    require(imports[dep]["snapshot_id"] == seed_suite.SNAPSHOTS[dep], f"{dep}: wrong snapshot")
                workspace = client.call("create_package", {"name": profile, "language_version": "2.5.8.1.1"})
                wid = workspace["workspace_id"]

                def apply(label, operations):
                    nonlocal workspace
                    workspace = client.call("apply_change_set", apply_request(wid, workspace["revision"], label, operations))
                    return workspace["identities"]

                apply("hello-profile-dependencies", [
                    {"op": "set_version", "version": "1", "expected_version": None},
                    {"op": "put_contract", "id": "plain", "rules": []},
                    *({"op": "pin_dependency", "name": dep, "version": imports[dep]["version"],
                       "expected_version": None} for dep in ("builtin", "stdlib")),
                ])

                def calls(text):
                    return set(re.findall(r'call\("([0-9a-f]{64})"', text))

                needed = calls(body)
                pending = set()
                while needed:
                    key = needed.pop()
                    pending.add(key)
                    needed.update(calls(rows[key][1]) - pending)
                while pending:
                    ready = sorted(key for key in pending if not calls(rows[key][1]) & pending)
                    require(ready, "cyclic replay of reader helpers")
                    pins = apply("hello-replay-" + ready[0][:12], [
                        {"op": "put_function", "id": f"helper{i}", "signature": rows[key][0],
                         "canonical_body": rows[key][1], "provided_contract": PLAIN}
                        for i, key in enumerate(ready)
                    ])
                    require(all(pins[f"helper{i}"] == key for i, key in enumerate(ready)), "reader helper identity changed")
                    pending.difference_update(ready)
                apply("hello-profile-entry", [
                    {"op": "put_function", "id": "main", "signature": "(args: LaunchArgs) -> ExitStatus",
                     "canonical_body": body, "provided_contract": PLAIN, "arch": "x86_64", "os": "linux"},
                    {"op": "put_interface", "id": "entry", "name": f"{profile}.main", "public_contract": PLAIN},
                    {"op": "bind", "interface": local("entry"), "implementation": local("main"),
                     "expected_implementation": None, "arch": "x86_64", "os": "linux"},
                ])
                package = client.call("commit_workspace", scope(workspace))
                packages = run.root / "published"
                for dep in seed_suite.DEPENDENCIES:
                    path = seed_suite.PACKAGES / dep
                    shutil.copytree(source / path, packages / path)
                shutil.copytree(Path(package["package_path"]), packages / seed_suite.PACKAGES / profile)
                return packages, package["snapshot_id"]
        finally:
            shutdown_suite_daemons()


def producer_baseline(path, checksum):
    require(digest(path) == checksum, "archived producer baseline differs from pin")
    baseline = json.loads(path.read_bytes())
    require(baseline["source_revision"] == SOURCE and baseline["source_tree"] == TREE,
            "archived producer used different sources")
    chosen = baseline["compile_gate"][NAME]
    require(chosen["snapshot"] == SNAPSHOT
            and chosen["entry_pins"] == dict(implementation=IMPLEMENTATION, contract=CONTRACT, signature=SIGNATURE),
            "archived producer used different selection")
    require(chosen["field_origin"]["producer"] == "native_seed_observer", "unexpected archived field origin")
    deps = [seed_suite.SNAPSHOTS[name] for name in ("builtin", "stdlib")]
    calls = chosen["gate_calls"]
    require(len(calls) == 4, "expected two archived generations at each optimization level")
    for probe in calls:
        require(probe["argv"][1:] == ["project-launcher-projector", IMPLEMENTATION, CONTRACT, SIGNATURE, *deps]
                and probe["stdin_sha256"] == FIELD_SHA and probe["exit"] == 1
                and probe["stdout_sha256"] == probe["stderr_sha256"] == EMPTY_SHA, "unexpected archived refusal")
    return {"receipt_sha256": checksum, "field_origin": "native_seed_observer",
            "matching_refusals": [{k: probe[k] for k in ("name", "executable", "exit")} for probe in calls]}


def verify(args):
    checkout = args.checkout.resolve(strict=True)
    output = args.output.resolve()
    require(not output.is_relative_to(checkout), "proof output must be outside the checkout")
    run = Run(output, output)
    git = executable(Path("/usr/bin/git"))
    require(run.command("tree", git, "-C", checkout, "rev-parse", f"{SOURCE}^{{tree}}").stdout.strip().decode()
            == TREE, "unexpected committed source tree")
    for tool, pin in ((args.server, args.server_sha256), (args.stage0, args.stage0_sha256),
                      (args.legacy_reader, args.legacy_reader_sha256), (args.rustc, args.rustc_sha256),
                      (args.linker, args.linker_sha256), (args.z3, args.z3_sha256)):
        require(digest(executable(tool)) == pin, f"{tool}: SHA-256 differs from pin")
    run.environment.update(RUSTC=str(args.rustc), Z3=str(args.z3))
    source = run.root / "source"
    source.mkdir()
    archive(checkout, SOURCE, [EXAMPLE, *(seed_suite.PACKAGES / name for name in seed_suite.DEPENDENCIES)], source)
    archive(checkout, READER, [seed_suite.PACKAGES / "bootstrap_spg_framing"], source)
    rows = reader_rows(source)
    body, inventory = build_entry(source, rows)
    packages, snapshot = publish(run, checkout, args.server, source, body, rows)
    bundle = run.root / "reader-bundle"
    seed_suite.write_bundle(bundle, packages, PROFILE, seed_suite.HOSTED,
                            snapshots=seed_suite.SNAPSHOTS | {PROFILE: snapshot})
    rust = run.root / "hello-reader.rs"
    run.emit("emit-hello-reader", args.stage0, bundle, rust)
    package, dependencies = source / EXAMPLE, source / seed_suite.PACKAGES
    argv = ("selected-fields", package, f"{NAME}.main", SNAPSHOT, IMPLEMENTATION, CONTRACT, SIGNATURE)
    legacy = run.command("legacy-reader-refusal", args.legacy_reader, *argv, exit_status=1)
    require(not (legacy.stdout or legacy.stderr), "legacy reader emitted bytes")
    wrong = {
        "wrong-interface": (*argv[:2], f"{NAME}.other", *argv[3:], dependencies),
        "wrong-snapshot": (*argv[:3], "0" * 64, *argv[4:], dependencies),
        "wrong-implementation": (*argv[:4], "0" * 64, *argv[5:], dependencies),
        "wrong-contract": (*argv[:5], "0" * 64, argv[-1], dependencies),
        "wrong-signature": (*argv[:-1], "0" * 64, dependencies),
        "missing-dependencies": argv,
        "unsupported-package": (argv[0], dependencies / "stdlib", *argv[2:], dependencies),
    }
    for label, relative, truncate in [
        ("changed-dump", EXAMPLE / "functions.dump", False),
        ("changed-index", EXAMPLE / "bindings.index.json", False),
        ("truncated-rule", EXAMPLE / "contract_rules.dump", True),
        ("wrong-dependency", seed_suite.PACKAGES / "stdlib/package.json", False),
    ]:
        mutated = run.root / label
        shutil.copytree(source, mutated)
        path = mutated / relative
        current = path.read_bytes()
        if label == "wrong-dependency":
            require(b"0.9.41" in current, "unexpected stdlib selection")
            changed = current.replace(b"0.9.41", b"0.9.40", 1)
        elif truncate:
            changed = current[:-1]
        else:
            offset = len(current) // 2
            changed = current[:offset] + bytes([current[offset] ^ 1]) + current[offset + 1:]
        path.write_bytes(changed)
        wrong[label] = (argv[0], mutated / EXAMPLE, *argv[2:], mutated / seed_suite.PACKAGES)
    levels = {}
    for level in (0, 3):
        reader = run.root / f"hello-reader-O{level}"
        run.command(f"link-O{level}", args.rustc, "--target", TARGET, "--edition=2021",
                    "-C", f"opt-level={level}", "-C", "overflow-checks=yes", "-C", f"linker={args.linker}",
                    rust, "-o", reader)
        accepted = run.command(f"fields-O{level}", reader, *argv, dependencies)
        require(not accepted.stderr and sha256(accepted.stdout).hexdigest() == FIELD_SHA,
                "authored fields differ from the independent native observer fingerprint")
        for name, request in wrong.items():
            result = run.command(f"{name}-O{level}", reader, *request, exit_status=1)
            require(not (result.stdout or result.stderr), f"{name}: rejection emitted bytes")
        levels[f"O{level}"] = {"elf_sha256": digest(reader), "fields_bytes": len(accepted.stdout),
                              "fields_sha256": FIELD_SHA, "refusals": list(wrong)}
    deps = tuple(seed_suite.SNAPSHOTS[name] for name in ("builtin", "stdlib"))
    live = []
    for index, (path, checksum) in enumerate(args.producer):
        producer = executable(Path(path))
        require(digest(producer) == checksum, "portable producer differs from pin")
        result = run.command(f"producer-{index}-refusal", producer, "project-launcher-projector",
                             IMPLEMENTATION, CONTRACT, SIGNATURE, *deps,
                             stdin_path=run.root / "fields-O0.stdout", exit_status=1)
        require(not (result.stdout or result.stderr), "portable producer emitted bytes on refusal")
        live.append({"path": str(producer), "sha256": checksum, "exit": 1})
    baseline = producer_baseline(Path(args.baseline[0]), args.baseline[1]) if args.baseline else None
    report = run.root / "hello-fields.json"
    report.write_text(json.dumps({"scope": "exact-hello-world-authored-field-admission", "source": SOURCE,
                                  "tree": TREE, "snapshot": SNAPSHOT, "reader_source": READER,
                                  "reader_snapshot": snapshot, "emitted_rust_sha256": digest(rust),
                                  "required_files": inventory, "levels": levels, "commands": run.commands,
                                  "ordered_dependency_snapshots": list(deps), "live_producer_refusals": live,
                                  "archive_producer_baseline": baseline},
                                 indent=2) + "\n")
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "output"):
        parser.add_argument(f"--{name}", required=True, type=Path)
    for name in ("server", "stage0", "legacy-reader", "rustc", "linker", "z3"):
        parser.add_argument(f"--{name}", required=True, type=Path)
        parser.add_argument(f"--{name}-sha256", required=True)
    parser.add_argument("--producer", action="append", nargs=2, default=[], metavar=("ELF", "SHA256"))
    parser.add_argument("--baseline", nargs=2, metavar=("JSON", "SHA256"))
    try:
        print(verify(parser.parse_args()))
    except (BootstrapError, OSError, ValueError) as error:
        raise SystemExit(str(error)) from error
