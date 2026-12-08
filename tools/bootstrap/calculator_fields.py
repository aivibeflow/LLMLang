"""Verify exact Calculator SPG admission and emit its checked-I64 arithmetic leaf modules."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import runpy
import shutil
import struct
from unittest.mock import patch

from bootstrap import hello_world_fields as reader, seed_suite
from bootstrap_conformance import BootstrapError, Run, TARGET, digest, executable, require

NAME = "0003-calculator"
EXAMPLE = Path("draft/examples") / NAME
PROFILE = "bootstrap_calculator_fields"
SNAPSHOT = "a1d16f49cbb4e603a42722000fd9359d0f96dcc2bdff3120859bf3780d41c1dc"
ENTRY_ID = "c67c12d4d41919eb66ed538af38658638b2921b2b07ff54bcf3a315bb3101cda"
ENTRY_SIGNATURE = "d2b7b1e4cf2da8dd72357b07d33b41a272c5770015e917ac85fdcd25dd83827c"
ENTRY_FIELDS = "a73b3eca71c1d00e3c54bb7bd6832f9d4f452380d6f4a7ff770d2cc547a346c6"
BINARY_SIGNATURE = "5de68d0e514c7846299f6cd8ec84d134f571cf13608cae4c40dfbb156eda1006"
FROZEN_KERNEL = "a464fc9e37200ef96f923aac7ebcca3d9778d30bacacbb5e42c1401d321b37f8"
FROZEN_LOWERER = ("bf5eb11befeeb583b339ca9c595fd57ad7851eee13d046fe5b1aa778f38e2238", reader.PLAIN,
                  "c076e4cb1447ba9d0e87f0df1ba24011c82a203493701d6637cdbad09a6a6db2")
FROZEN_FRAME = "a888813cc0dec9ab73940e1ffaa3ea9525ea73e1c52bddd1bd784b17e7adb59e"
TABLES = ("functions", "function_signatures")
OBSERVER_TEST = Path("draft/build/server/tests/bootstrap_spg_framing_e2e.py")

ENTRY = r'''
{
    if slice::len(args) != 8 { return 1; }
    let closure = &args[0][..] == b"closure-fields";
    let arithmetic = &args[0][..] == b"arithmetic-rust";
    if !closure && !arithmetic && &args[0][..] != b"selected-fields" { return 1; }
@PINS@
    if slice::len(args[1]) == 0 || slice::len(args[1]) > 4096 || args[1][0] != b'/'
        || slice::len(args[7]) == 0 || slice::len(args[7]) > 4096 || args[7][0] != b'/' { return 1; }
    let paths = [@PATHS@];
    let sizes = [@SIZES@];
    let hashes = [@HASHES@];
    let mut input = [0_u8; @READ_BOUND@];
    let mut function_dump = [0_u8; @FUNCTION_SIZE@];
    let mut signature_dump = [0_u8; @SIGNATURE_SIZE@];
    let mut file: Usize = 0;
    while file < slice::len(paths) {
        let root = if file < @ROOT_COUNT@ { &args[1][..] } else { &args[7][..] };
        let path = call("@PATH@", "@PLAIN@", root, paths[file]);
        let size = sizes[file];
        let length = call("@READ@", "@PLAIN@", &path[..], &mut input[..size + 1]);
        if length != size + 2 { return 1; }
        let mut digest = [0_u8; 32];
        if !call("@SHA@", "@PLAIN@", &input[..size], &mut digest[..])
            || &digest[..] != hashes[file] { return 1; }
        if file == @FUNCTION_FILE@ || file == @SIGNATURE_FILE@ {
            let mut byte: Usize = 0;
            while byte < size {
                if file == @FUNCTION_FILE@ { function_dump[byte] = input[byte]; }
                else { signature_dump[byte] = input[byte]; }
                byte += 1;
            }
        }
        file += 1;
    }

    let implementations = [@IMPLEMENTATIONS@];
    let contracts = [@CONTRACTS@];
    let signatures = [@SIGNATURES@];
    let mut output = stdlib::to_vec(&b""[..]);
    if arithmetic {
        stdlib::extend_from_slice(output, b"#[derive(Debug, PartialEq, Eq)]\nenum ArithmeticError { Overflow, DivisionByZero }\n");
    }
    let mut row: Usize = if arithmetic { 1 } else { 0 };
    let count: Usize = if closure || arithmetic { slice::len(implementations) } else { 1 };
    let mut operators: U8 = 0;
    while row < count {
        let mut table: Usize = 0;
        while table < 2 {
            let dump = if table == 0 { &function_dump[..] } else { &signature_dump[..] };
            let key = if table == 0 { implementations[row] } else { signatures[row] };
            let mut offset: Usize = 8;
            let mut found = false;
            while offset < slice::len(dump) {
                if slice::len(dump) - offset < 40 { return 1; }
                let lengths = call("@FRAME@", "@PLAIN@", &dump[offset..offset + 40]);
                let compressed = (lengths & 4294967295_u64) as Usize;
                let length = (lengths >> 32) as Usize;
                offset += 40;
                let mut raw = [0_u8; @RAW_BOUND@];
                if compressed > slice::len(dump) - offset || length < 66 || length > @RAW_BOUND@ ||
                    !call("@LZ4@", "@PLAIN@", &dump[offset..offset + compressed], &mut raw[..length]) { return 1; }
                offset += compressed;
                let mut fields = [0_u8; 64];
                let mode = if table == 0 { 1u8 } else { 2u8 };
                if !call("@TYPED@", "@PLAIN@", &raw[..length], mode, &mut fields[..]) { return 1; }
                if &raw[2..66] == key {
                    if found { return 1; }
                    found = true;
                    let columns = if table == 0 { 6u8 } else { 2u8 };
                    let exported = call("@EXPORT@", "@PLAIN@", &raw[..length], &fields[..], columns);
                    if slice::len(exported) < 72 { return 1; }
                    if table == 0 {
                        let body_size = (exported[68] as Usize) | ((exported[69] as Usize) << 8)
                            | ((exported[70] as Usize) << 16) | ((exported[71] as Usize) << 24);
                        let next = 72 + body_size;
                        if next + 136 > slice::len(exported)
                            || &exported[next + 4..next + 68] != contracts[row]
                            || &exported[next + 72..next + 136] != signatures[row] { return 1; }
                        if arithmetic {
@OPERATIONS@
                        }
                    } else if arithmetic && &exported[72..] != b"(left: I64, right: I64) -> I64" {
                        return 1;
                    }
                    if !arithmetic {
                        stdlib::extend_from_slice(output, &exported[..]);
                    }
                }
            }
            if !found { return 1; }
            table += 1;
        }
        row += 1;
    }
    if arithmetic && operators != 15 { return 1; }
    call("@WRITE@", "@PLAIN@", &output[..])
}
'''

OPERATIONS = r'''
                            let body = &exported[72..next];
                            if slice::len(body) != 24 || &body[..14] != b"{ return left "
                                || &body[15..] != b" right; }" { return 1; }
                            let operator = body[14];
                            let bit = match operator {
                                b'+' => 1u8, b'-' => 2u8, b'*' => 4u8, b'/' => 8u8, _ => return 1,
                            };
                            if (operators & bit) != 0 { return 1; }
                            operators |= bit;
                            let suffix = match operator {
                                b'+' => &b"add"[..], b'-' => &b"sub"[..], b'*' => &b"mul"[..],
                                b'/' => &b"div"[..], _ => return 1,
                            };
                            stdlib::extend_from_slice(output, b"fn calculator_");
                            stdlib::extend_from_slice(output, suffix);
                            stdlib::extend_from_slice(output, b"(left: i64, right: i64) -> Result<i64, ArithmeticError> {\n");
                            if operator == b'/' {
                                stdlib::extend_from_slice(output, b"    if right == 0 { return Err(ArithmeticError::DivisionByZero); }\n");
                            }
                            stdlib::extend_from_slice(output, b"    left.checked_");
                            stdlib::extend_from_slice(output, suffix);
                            stdlib::extend_from_slice(output, b"(right).ok_or(ArithmeticError::Overflow)\n}\n");
'''.rstrip()


def archive_inventory(source):
    package = source / EXAMPLE
    dependencies = source / seed_suite.PACKAGES
    root = reader.authoritative(package)
    files = [(p, "/" + p.relative_to(package).as_posix()) for p in root]
    for name in seed_suite.DEPENDENCIES:
        files.extend((p, "/" + p.relative_to(dependencies).as_posix())
                     for p in reader.authoritative(dependencies / name))
    metadata = json.loads((package / "package.json").read_bytes())
    require(metadata["name"] == NAME and metadata["snapshot_id"] == SNAPSHOT
            and metadata["selection"] == {"version": "1", "entry_point": None}, "wrong Calculator declaration")
    manifest = json.loads((package / "manifest.json").read_bytes())
    require(manifest["dependencies"] == {"builtin": "0.4.32", "stdlib": "0.9.41"}, "wrong declared Calculator dependencies")
    for dependency in seed_suite.DEPENDENCIES:
        declared = json.loads((dependencies / dependency / "package.json").read_bytes())
        require(declared["name"] == dependency and declared["snapshot_id"] == seed_suite.SNAPSHOTS[dependency],
                f"{dependency}: wrong archived snapshot")
    return [(name, path.stat().st_size, digest(path)) for path, name in files], len(root)


def largest_record(path):
    data = path.read_bytes()
    require(data[:8] == b"LLSPG\x0b\r\n", f"{path.name}: invalid dump magic")
    offset, sizes = 8, []
    while offset < len(data):
        require(len(data) - offset >= 40, f"{path.name}: short frame header")
        compressed, raw = struct.unpack_from("<II", data, offset)
        require(compressed > 0 and 0 < raw <= 16384, f"{path.name}: frame outside profile")
        sizes.append(raw)
        offset += 40 + compressed
    require(offset == len(data) and sizes, f"{path.name}: invalid frame stream")
    return max(sizes)


def package_rows(path):
    binding, = json.loads((path / "bindings.json").read_bytes())
    require(binding["implHash"] == ENTRY_ID, "wrong Calculator binding")
    rows = {item["implHash"]: item for item in json.loads((path / "functions.json").read_bytes())}
    require(len(rows) == 5 and ENTRY_ID in rows, "wrong Calculator function inventory")
    entry = rows[ENTRY_ID]
    require(entry["providedContractHash"] == reader.PLAIN and entry["functionSignatureHash"] == ENTRY_SIGNATURE,
            "wrong Calculator entry contract or signature")
    result = [rows[key] for key in (ENTRY_ID, *sorted(rows.keys() - {ENTRY_ID}))]
    require(all(row["arch"] == row["os"] == "" for row in result)
            and all(row["functionSignatureHash"] == BINARY_SIGNATURE for row in result[1:]),
            "unexpected Calculator platform or arithmetic signatures")
    return [tuple(row[key] for key in ("implHash", "providedContractHash", "functionSignatureHash")) for row in result]


def build_entry(source, rows, inventory, root_count, pins):
    package = source / EXAMPLE
    names = [name for name, _, _ in inventory]
    function_file, signature_file = (names.index(f"/{name}.dump") for name in TABLES)
    bound = max(size for _, size, _ in inventory) + 1
    require(bound <= 1048576, "exact file exceeds read bound")
    values = {
        "PINS": "\n".join(f'    if &args[{position}][..] != b"{value}" {{ return 1; }}'
                          for position, value in enumerate((f"{NAME}.main", SNAPSHOT, *pins[0]), 2)),
        "PATHS": ", ".join(f'&b"{name}"[..]' for name, _, _ in inventory),
        "SIZES": ", ".join(f"{size}usize" for _, size, _ in inventory),
        "HASHES": ", ".join(reader.literal(bytes.fromhex(value)) for _, _, value in inventory),
        "ROOT_COUNT": root_count, "READ_BOUND": bound, "FUNCTION_FILE": function_file,
        "SIGNATURE_FILE": signature_file, "FUNCTION_SIZE": inventory[function_file][1],
        "SIGNATURE_SIZE": inventory[signature_file][1],
        "RAW_BOUND": max(largest_record(package / f"{table}.dump") for table in TABLES),
        "PLAIN": reader.PLAIN, "OPERATIONS": OPERATIONS,
    }
    for key, column in zip(("IMPLEMENTATIONS", "CONTRACTS", "SIGNATURES"), zip(*pins, strict=True), strict=True):
        values[key] = ", ".join(f'&b"{pin}"[..]' for pin in column)
    for label, signature in reader.HELPERS.items():
        values[label], = (key for key, (text, _) in rows.items() if text == signature)
    body = ENTRY
    for label, value in values.items():
        body = body.replace(f"@{label}@", str(value))
    return body


def observed_table(data, columns):
    output = {}
    while data:
        original, key = data, None
        for column in range(columns):
            require(len(data) >= 4, "native observer produced a short field prefix")
            size = int.from_bytes(data[:4], "little")
            require(size <= len(data) - 4, "native observer produced a short field")
            if column == 0:
                key = data[4:4 + size].decode("ascii")
            data = data[4 + size:]
        require(key not in output, "native observer produced duplicate rows")
        output[key] = original[:len(original) - len(data)]
    return output


def native_oracle(run, args, source, package, pins):
    from mcp_e2e import server, shutdown_suite_daemons

    observer = runpy.run_path(str(source / OBSERVER_TEST))["make_byte_observer"]
    with patch.dict("os.environ", run.environment, clear=True):
        try:
            with server(args.server, run.root / "native-observer-state") as client:
                for dep in seed_suite.DEPENDENCIES:
                    metadata = client.call("import_package", {"path": str(source / seed_suite.PACKAGES / dep)})
                    require(metadata["snapshot_id"] == seed_suite.SNAPSHOTS[dep], "wrong oracle dependency")
                original = client.call("import_package", {"path": str(source / seed_suite.PACKAGES / "bootstrap_spg_framing")})
                artifact = Path(observer(client, original))
                observed = {}
                for table, columns in zip(TABLES, (6, 2), strict=True):
                    result = run.command(f"oracle-{table}", artifact, table, stdin_path=package / f"{table}.dump")
                    require(not result.stderr, f"{table}: native observer produced diagnostics")
                    observed[table] = observed_table(result.stdout, columns)
                frames = [observed["functions"][impl] + observed["function_signatures"][sig] for impl, _, sig in pins]
                require(sha256(frames[0]).hexdigest() == ENTRY_FIELDS, "native entry disagrees with the pinned observer")
                return frames, digest(artifact)
        finally:
            shutdown_suite_daemons()


ARITHMETIC_TEST = b"""
fn main() {
    use ArithmeticError::{DivisionByZero, Overflow};
    for left in [i64::MIN, -1_000_000, -7, -1, 0, 1, 2, 1_000_000, i64::MAX] {
        for right in [i64::MIN, -1_000_000, -3, -1, 0, 1, 3, 1_000_000, i64::MAX] {
            let a = i128::from(left);
            let b = i128::from(right);
            let narrow = |value: i128| i64::try_from(value).map_err(|_| Overflow);
            assert_eq!(calculator_add(left, right), narrow(a + b));
            assert_eq!(calculator_sub(left, right), narrow(a - b));
            assert_eq!(calculator_mul(left, right), narrow(a * b));
            assert_eq!(calculator_div(left, right),
                       if right == 0 { Err(DivisionByZero) } else { narrow(a / b) });
        }
    }
}
"""


def link(run, args, source, executable_path, optimization):
    run.command(f"link-{executable_path.name}", args.rustc, "--edition=2021", "--target", TARGET,
                "-C", f"opt-level={optimization}", "-C", "overflow-checks=yes", "-C", f"linker={args.linker}",
                source, "-o", executable_path)


def corruptions(run, source, package_argv):
    cases = {}
    for name, pos, replacement in (
        ("wrong-interface", 2, f"{NAME}.other"), ("wrong-snapshot", 3, "0" * 64),
        ("wrong-implementation", 4, "0" * 64), ("wrong-contract", 5, "0" * 64),
        ("wrong-signature", 6, "0" * 64), ("unsupported-mode", 0, "project-launcher-projector"),
        ("unsupported-package", 1, source / seed_suite.PACKAGES / "bootstrap_scalar"),
    ):
        cases[name] = (*package_argv[:pos], replacement, *package_argv[pos + 1:])
    cases["missing-dependency-root"] = package_argv[:-1]
    cases["relative-dependency-root"] = (*package_argv[:-1], "draft/packages")
    for name, item, transform in (
        ("truncated-functions", EXAMPLE / "functions.dump", lambda b: b[:-1]),
        ("oversized-signatures", EXAMPLE / "function_signatures.dump", lambda b: b + b"\0"),
        ("changed-function-index", EXAMPLE / "functions.index.json", lambda b: b.replace(b":8", b":9", 1)),
        ("changed-process-rule", EXAMPLE / "contract_rules.dump",
         lambda b: b[:52] + bytes([b[52] ^ 1]) + b[53:]),
        ("wrong-dependency-snapshot", seed_suite.PACKAGES / "stdlib/package.json",
         lambda b: b.replace(seed_suite.SNAPSHOTS["stdlib"].encode(), b"0" * 64)),
    ):
        alternate = run.root / name
        shutil.copytree(source, alternate)
        target = alternate / item
        original = target.read_bytes()
        changed = transform(original)
        require(changed != original, f"{name}: ineffective fixture")
        target.write_bytes(changed)
        cases[name] = (package_argv[0], alternate / EXAMPLE, *package_argv[2:-1],
                       alternate / seed_suite.PACKAGES)
    return cases


def frozen_reader_probe(run, args, source):
    bundle = run.root / "frozen-v22-bundle"
    seed_suite.write_bundle(bundle, source, "bootstrap_scalar", seed_suite.HOSTED,
                            snapshots=seed_suite.SNAPSHOTS | {"bootstrap_scalar": FROZEN_KERNEL})
    result = run.command("frozen-v22-lowerer", args.legacy_reader, "bundle-fields", bundle, FROZEN_KERNEL,
                         "bootstrap_scalar", *FROZEN_LOWERER)
    require(not result.stderr and len(result.stdout) == 91675 and sha256(result.stdout).hexdigest() == FROZEN_FRAME,
            "frozen self-source lowerer fields disagree with pin")


def verify(args):
    checkout, output = args.checkout.resolve(strict=True), args.output.resolve()
    require(not output.is_relative_to(checkout), "proof output must be outside checkout")
    run = Run(output, output)
    names = ("server", "stage0", "legacy_reader", "rustc", "linker", "z3")
    for name in names:
        tool = executable(getattr(args, name))
        require(digest(tool) == getattr(args, f"{name}_sha256"), f"{name}: wrong pin")
        setattr(args, name, tool)
    run.environment.update(RUSTC=str(args.rustc), Z3=str(args.z3))
    git = executable(Path("/usr/bin/git"))
    actual_tree = run.command("tree", git, "-C", checkout, "rev-parse", f"{reader.SOURCE}^{{tree}}")
    require(actual_tree.stdout.decode().strip() == reader.TREE, "unexpected committed source tree")
    source = output / "source"
    source.mkdir()
    reader.archive(checkout, reader.SOURCE, [EXAMPLE,
        *(seed_suite.PACKAGES / name for name in (*seed_suite.DEPENDENCIES, "bootstrap_scalar"))], source)
    reader.archive(checkout, reader.READER, [seed_suite.PACKAGES / "bootstrap_spg_framing", OBSERVER_TEST], source)
    package = source / EXAMPLE
    pins = package_rows(package)
    inventory, root_count = archive_inventory(source)
    rows = reader.reader_rows(source)
    body = build_entry(source, rows, inventory, root_count, pins)
    packages, snapshot = reader.publish(run, checkout, args.server, source, body, rows, profile=PROFILE)
    bundle = output / "reader-bundle"
    seed_suite.write_bundle(bundle, packages, PROFILE, seed_suite.HOSTED,
                            snapshots=seed_suite.SNAPSHOTS | {PROFILE: snapshot})
    rust = output / "calculator-reader.rs"
    run.emit("emit-calculator-reader", args.stage0, bundle, rust)
    oracle, oracle_elf = native_oracle(run, args, source, package, pins)
    command = ("selected-fields", package, f"{NAME}.main", SNAPSHOT, *pins[0], source / seed_suite.PACKAGES)
    legacy = run.command("legacy-reader-refuses-calculator", args.legacy_reader, *command[:-1], exit_status=1)
    require(not (legacy.stdout or legacy.stderr), "legacy reader produced Calculator fields")
    frozen_reader_probe(run, args, source)
    refusals = corruptions(run, source, command)
    levels, arithmetic_rust = {}, None
    for level in (0, 3):
        label = f"O{level}"
        artifact = output / f"calculator-reader-{label}"
        link(run, args, rust, artifact, level)
        entry = run.command(f"selected-{label}", artifact, *command)
        closure = run.command(f"closure-{label}", artifact, "closure-fields", *command[1:])
        require(not entry.stderr and not closure.stderr and entry.stdout == oracle[0]
                and closure.stdout == b"".join(oracle), "authored fields differ from native observer")
        result = run.command(f"arithmetic-{label}", artifact, "arithmetic-rust", *command[1:])
        if arithmetic_rust is None:
            arithmetic_rust = result.stdout
        require(not result.stderr and result.stdout and result.stdout == arithmetic_rust,
                "authored arithmetic emission differs")
        arithmetic_source = output / f"calculator-leaves-{label}.rs"
        arithmetic_source.write_bytes(result.stdout + ARITHMETIC_TEST)
        probe = arithmetic_source.with_suffix("")
        link(run, args, arithmetic_source, probe, level)
        completed = run.command(f"checked-arithmetic-{label}", probe)
        require(not (completed.stdout or completed.stderr), "arithmetic probe emitted diagnostics")
        for name, argv in refusals.items():
            result = run.command(f"{name}-{label}", artifact, *argv, exit_status=1)
            require(not (result.stdout or result.stderr), f"{name}: refusal emitted bytes")
        for mode in ("closure-fields", "arithmetic-rust"):
            damaged = refusals["changed-function-index"]
            result = run.command(f"refuse-damaged-{mode}-{label}", artifact, mode, *damaged[1:], exit_status=1)
            require(not (result.stdout or result.stderr), f"{mode}: damaged input emitted partial output")
        levels[label] = {"reader_elf_sha256": digest(artifact), "entry_bytes": len(entry.stdout),
                         "closure_bytes": len(closure.stdout), "closure_sha256": sha256(closure.stdout).hexdigest(),
                         "arithmetic_probe_sha256": digest(probe), "arithmetic_pairs": 81,
                         "refusals": [*refusals, "damaged-closure-fields", "damaged-arithmetic-rust"]}
    report = output / "calculator-fields.json"
    report.write_text(json.dumps({
        "scope": "stage0-produced-calculator-admission-and-arithmetic-leaves",
        "source": reader.SOURCE, "source_tree": reader.TREE, "package_snapshot": SNAPSHOT,
        "ordered_dependency_snapshots": [seed_suite.SNAPSHOTS[name] for name in seed_suite.DEPENDENCIES],
        "runtime_input_inventory": inventory, "authored_reader_snapshot": snapshot,
        "authored_reader_rust_sha256": digest(rust), "native_observer_elf_sha256": oracle_elf,
        "native_observer_rows": [{"pins": row, "bytes": len(frame), "sha256": sha256(frame).hexdigest()}
                                 for row, frame in zip(pins, oracle, strict=True)],
        "arithmetic_rust_sha256": sha256(arithmetic_rust).hexdigest(), "levels": levels,
        "tools": {name: digest(getattr(args, name)) for name in names}, "commands": run.commands,
    }, indent=2) + "\n")
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "output"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    for name in ("server", "stage0", "legacy-reader", "rustc", "linker", "z3"):
        parser.add_argument(f"--{name}", type=Path, required=True)
        parser.add_argument(f"--{name}-sha256", required=True)
    try:
        print(verify(parser.parse_args()))
    except (BootstrapError, OSError, ValueError) as error:
        raise SystemExit(str(error)) from error
