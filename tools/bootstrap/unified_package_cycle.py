"""Re-link the two measured v22 generations with all three regenerated package routes.

The proof consumes hash-pinned SPG publications, generation captures and
receipts. It runs rustc and the existing executables without a daemon.
"""

import argparse
from dataclasses import dataclass
from hashlib import sha256
import json
from pathlib import Path
import shutil
import sys

from bootstrap import calculator_fields as calc, calculator_stage_cycle as calc_cycle
from bootstrap import hello_stage_cycle as cycle, hello_world_fields as hello, seed_suite
from bootstrap.native_example_cases import observe_cases, read_cases
from bootstrap_conformance import BootstrapError, Run, digest, executable, require

ECHO = Path("draft/examples/0002-echo")
ECHO_SOURCE = "746b32546948ec659ae2f5cbcf9746220bd291ab"
ECHO_TREE = "f9142e71fa5b47fc9f77fe69c217d6d8426acbdf"
ECHO_TRANSPORT = "tools/bootstrap/echo_stage_transport.rs"
ECHO_TRANSPORT_SHA = "d1d031141d8077a022e465962c4f0f08d70d333a0717959e2a8253bd3cc5ff4d"
EXAMPLES = {"hello": hello.EXAMPLE, "echo": ECHO, "calculator": calc.EXAMPLE}
PINNED = {
    "hello_receipt": "702235e52474a9b6292677380fb84047b1a62385eb7e8cb16a134ae1c93b3936",
    "echo_receipt": "5e34a942fadf4e467f6b5cf73bbcd3cfd666884247cd2d4e7980f3e624c50217",
    "calculator_receipt": "a530b3fac148775e2233e07d5d11e8c8d1a43fc96ae69c0d397b5b1d7f6066e3",
    "native_receipt": "c2d5b9caa6166d0a89fa5685b23d2c2aeaede74fb5204de9e864482ee21f8e21",
    "cycle_receipt": "4cd57125356589ce831352be8be2728652fda1f4223dfdc734ebb5f06e7210ba",
    "frame_parity": "a0e5b42a688040141bdb14af958fc70ab8ede81f267cd0001303ce91df116194",
    "sha_rust": "b01059d58763a9af4df2000c6325aeee891b8982ea9d37985efa53751e334de0",
    "reader": "8eb5932d3dc835688a7132e600ec86c42845c7d8d81d435c5638024b865fea93",
    "rustc": "f8d033fd72e878ec60493788c8bffec2e6c154dcab6f0cb4c145af8ada26a7ed",
    "linker": "a23ecab8ff08f09ad8c80602c2c5df7f49e09c25905cb8975902e101bf72635f",
}
MAIN = b'''
fn main() {
    let mut args = std::env::args_os().skip(1);
    if let Some(package) = args.next() {
        let package = Path::new(&package);
        if package.is_absolute() && args.next().is_none() {
            let Some(root) = std::env::var_os("LLMLANG_BOOTSTRAP_DEPENDENCIES") else {
                std::process::exit(1);
            };
            let Some(rust) = package_rust(package, Path::new(&root)) else { std::process::exit(1) };
            if std::io::stdout().lock().write_all(&rust).is_err() {
                std::process::exit(2);
            }
            return;
        }
    }
    original_main();
}
'''


@dataclass(frozen=True)
class Module:
    request: tuple
    frame: bytes
    path: Path
    body_end: int
    inventory: list
    emissions: dict


def pinned_inputs(args):
    for name, pin in PINNED.items():
        path = getattr(args, name).resolve(strict=True)
        if name in ("reader", "rustc", "linker"):
            path = executable(path)
        require(digest(path) == pin, f"{name}: input differs from verified pin")
        setattr(args, name, path)


def package_identity(package):
    return json.loads((package / "package.json").read_bytes())["snapshot_id"]


def load_modules(run, args, receipts):
    h, e, c = (receipts[name] for name in EXAMPLES)
    require(h["scope"] == "captured-measured-cycle-hello-extension"
            and e["scope"] == "captured-measured-cycle-echo-and-hello-extension"
            and c["scope"] == "captured-measured-cycle-calculator-extension"
            and all(item["cycle_source"] == cycle.CYCLE for item in (h, e, c)),
            "package proofs used different measured cycles")
    result = {}
    for route in EXAMPLES:
        evidence = receipts[route]
        root = getattr(args, f"{route}_receipt").parent / "portable-package"
        cap = calc_cycle.ROW_LIMIT if route == "calculator" else 16384
        frame, _ = cycle.selected_frame(root, raw_limit=cap)
        parts = cycle.split_frame(frame)
        require(len(frame) <= cap and parts[2] == hello.PLAIN.encode() and parts[3] == parts[6]
                and not (parts[4] or parts[5]) and parts[7] == cycle.SIGNATURE.encode(), "unexpected SPG frame")
        signature = parts[3].decode()
        if route == "hello":
            request = ("project-hello-module", evidence["source_snapshot"], evidence["module_implementation"],
                       hello.PLAIN, signature, *(seed_suite.SNAPSHOTS[dep] for dep in ("builtin", "stdlib")))
            row_pin, inventory = evidence["authored_source_row_sha256"], evidence["authenticated_files"]
            records = evidence["passes"]
            module_key, product_key = "regenerated_module_sha256", "hello_rust_sha256"
        elif route == "echo":
            request = ("project-echo-module", evidence["echo_module_snapshot"], evidence["echo_module_implementation"],
                       hello.PLAIN, signature, *(seed_suite.SNAPSHOTS[dep] for dep in ("builtin", "stdlib", "syscalls")))
            row_pin, inventory = evidence["echo_module_row_sha256"], evidence["echo_authoritative_files"]
            records = evidence["passes"]
            module_key, product_key = "echo_compiler_module_sha256", "emitted_echo_rust_sha256"
        else:
            request = tuple(evidence["portable_row_pins"])
            require(request[0] == calc_cycle.OPERATION and request[3:5] == (hello.PLAIN, signature),
                    "Calculator module request differs")
            row_pin = evidence["portable_row_sha256"]
            package_source = run.root / "source"
            files, count = calc.archive_inventory(package_source)
            inventory = [("root/" + name[1:] if i < count else name[1:], size, checksum)
                         for i, (name, size, checksum) in enumerate(files)]
            records = evidence["stage_passes"]
            module_key, product_key = "calculator_module_sha256", "calculator_rust_sha256"
        require(sha256(frame).hexdigest() == row_pin and parts[0].decode() == request[2]
                and package_identity(root) == request[1], f"{route}: compiler SPG differs from its published proof")
        emissions = {(level, item["generation"]): (item[module_key], item[product_key])
                     for level, stages in records.items() for item in stages}
        require(set(emissions) == {(level, generation) for level in ("O0", "O3") for generation in (1, 2)},
                f"{route}: need both measured generations at both optimization levels")
        path = run.root / f"{route}-compiler.frame"
        path.write_bytes(frame)
        result[route] = Module(request, frame, path, 72 + len(parts[1]), inventory, emissions)
    return result


def producer_source(original, modules):
    marker = b"\nfn main() -> std::process::ExitCode {"
    require(original.count(marker) == 1, "unexpected captured producer entry")
    arms = []
    for item in modules.values():
        pins = ", ".join(f'b"{value}".as_slice()' for value in item.request)
        arms.append(f'''
        Some(b"{item.request[0]}") => {{
            const PINS: &[&[u8]] = &[{pins}];
            (PINS, {len(item.frame)}usize, {item.body_end}usize, {list(sha256(item.frame).digest())})
        }}''')
    wrapper = '''
fn main() -> std::process::ExitCode {
    use std::io::{Read, Write};
    use std::os::unix::ffi::OsStringExt;
    let args: Vec<Vec<u8>> = std::env::args_os().skip(1).map(OsStringExt::into_vec).collect();
    let (pins, size, end, expected) = match args.first().map(Vec::as_slice) {
'''
    wrapper += "\n".join(arms)
    wrapper += f'''
        _ => return original_main(),
    }};
    if !args.iter().map(Vec::as_slice).eq(pins.iter().copied()) {{ return 1.into(); }}
    let mut frame = Vec::with_capacity(size + 1);
    if std::io::stdin().take((size + 1) as u64).read_to_end(&mut frame).is_err() {{ return 2.into(); }}
    let mut digest = [0; 32];
    if frame.len() != size || !llmlang_native::authenticated_sha256(&frame, &mut digest)
        || digest != expected {{ return 1.into(); }}
    let rust = lower_authenticated_source(&frame[72..end], b"{cycle.SIGNATURE}");
    if rust.is_empty() {{ return 1.into(); }}
    if std::io::stdout().lock().write_all(&rust).is_err() {{ return 2.into(); }}
    0.into()
}}
'''
    return original.replace(marker, b"\nfn original_main() -> std::process::ExitCode {", 1) + wrapper.encode()


def route_transport(source, route):
    anchor = b"\nfn main() {"
    require(source.count(anchor) == 1, f"{route}: unexpected standalone adapter")
    body = source.split(anchor, 1)[0]
    declaration = f"fn {route}_package(package: &Path) -> Option<Vec<u8>> {{".encode()
    environment = (f'    let dependencies = std::path::PathBuf::from(std::env::var_os("LLMLANG_{route.upper()}_DEPENDENCIES")?);\n'
                   .encode())
    require(body.count(declaration) == body.count(environment) == 1, f"{route}: unexpected dependency adapter")
    return body.replace(declaration, declaration.replace(b"package: &Path", b"package: &Path, dependencies: &Path"),
                        1).replace(environment, b"", 1)


def package_dispatch(source):
    sizes = []
    routes = []
    for route, package in EXAMPLES.items():
        metadata = (source / package / "package.json").read_bytes()
        sizes.append(len(metadata))
        call = ("calculator_package::project" if route == "calculator" else f"{route}_package")
        routes.append(f"        {hello.literal(metadata).removeprefix('&').removesuffix('[..]')} => {call}(package, deps),")
    checks = "\n".join(routes)
    # The dispatcher uses fixed-size reads and exact declarations only. Each
    # selected adapter checks its own authoritative inventory again.
    lengths = ", ".join(map(str, sorted(set(sizes))))
    return f'''
fn package_rust(package: &Path, deps: &Path) -> Option<Vec<u8>> {{
    if !deps.is_absolute() {{ return None; }}
    let identity = [{lengths}].into_iter().find_map(|length| read_exact_file(&package.join("package.json"), length))?;
    match identity.as_slice() {{
{checks}
        _ => None,
    }}
}}
'''.encode()


def launcher_source(original, source, modules, regenerated, echo_transport, echo_field_sha):
    marker = b"\nfn original_main() {"
    base = original.replace(b"\nfn main() {", marker, 1)
    hello_src = cycle.launcher_route(original, modules["hello"].inventory, regenerated["hello"])
    hello_src = route_transport(hello_src, "hello")
    calc_src = calc_cycle.launcher_sources(original, modules["calculator"].inventory, regenerated["calculator"])
    require(calc_src.startswith(base) and calc_src.endswith(calc_cycle.ENTRY), "wrong Calculator standalone adapter")
    calc_src = calc_src.removeprefix(base).removesuffix(calc_cycle.ENTRY)
    require(calc_src.count(b"calculator_sha::") == 3, "unexpected Calculator SHA bridge")
    calc_src = calc_src.replace(b"calculator_sha::", b"hello_sha::")
    roles = {"root/functions.dump": "F", "root/function_signatures.dump": "S"}
    inventory = modules["echo"].inventory
    files = ",\n".join(f"    ({json.dumps(name)}, {length}, b'{roles.get(name, '-')}')"
                       for name, length, _ in inventory)
    echo_constants = f'''
const ECHO_FILES: [(&str, usize, u8); {len(inventory)}] = [
{files}
];
const ECHO_FRAME_SHA: [u8; 32] = {list(bytes.fromhex(echo_field_sha))};
'''.encode()
    echo_module = b"mod echo_projector {\nuse super::{projector_append, projector_bytes};\npub(super) "
    return (hello_src + b"\n" + calc_src + echo_constants
            + echo_module + regenerated["echo"] + b"\n}\n" + route_transport(echo_transport, "echo")
            + package_dispatch(source) + MAIN)


def native_baseline(run, args, source, receipts):
    baseline = json.loads(args.native_receipt.read_bytes())
    require(baseline["scope"] == "native-seed-runtime-baseline" and
            (baseline["source_revision"], baseline["source_tree"]) == (hello.SOURCE, hello.TREE),
            "native baseline used different sources")
    expected, cases, replays = {}, {}, {}
    for name, relative in EXAMPLES.items():
        package = source / relative
        record = baseline["programs"][package.name]
        cases[name] = read_cases(package)
        entries = record["cases"]
        require(record["build_request"]["snapshot_id"] == package_identity(package)
                and {case["case"] for case in entries} == {case["id"] for case in cases[name]}
                and all(case["matched"] for case in entries), f"{name}: native observations differ from fixture")
        expected[name] = entries
        if name == "hello":
            native = receipts[name]["native_reference"]
            path = args.hello_receipt.parent / "native-state/artifacts" / f"{package_identity(package)}-linux-x86_64"
        elif name == "echo":
            stage = receipts[name]["passes"]["O0"][0]
            require(stage["matching_echo_cases"] == entries, "Echo native observations differ from combined baseline")
            native = stage["native_echo_seed"]
            path = Path(native["path"])
        else:
            native = record["artifact"]
            path = Path(native["path"])
        if path.is_file():
            artifact = executable(path)
            require(digest(artifact) == native["sha256"], f"{name}: retained native ELF differs from pin")
            observed = observe_cases(artifact, cases[name], run.root)
            require(observed == entries, f"{name}: fresh native stream/status mismatch")
            replays[name] = {"artifact_sha256": digest(artifact), "cases": observed}
    require(sum(map(len, cases.values())) == 41, "expected all 41 checked-in cases")
    return cases, expected, replays


def make_package_controls(run, source, dependencies):
    controls = {}
    for route, relative in EXAMPLES.items():
        package = source / relative
        damaged = run.root / f"{route}-bad-index"
        wrong_selection = run.root / f"{route}-wrong-selection"
        for target in (damaged, wrong_selection):
            shutil.copytree(package, target)
        index = damaged / "bindings.index.json"
        data = index.read_bytes()
        index.write_bytes(data[:-1])
        declaration = wrong_selection / "package.json"
        snapshot = package_identity(package).encode()
        declaration.write_bytes(declaration.read_bytes().replace(snapshot, b"0" * 64))
        controls[f"{route}-bad-index"] = (damaged, dependencies)
        controls[f"{route}-wrong-selection"] = (wrong_selection, dependencies)
    wrong = run.root / "wrong-dependencies"
    shutil.copytree(dependencies, wrong)
    declaration = wrong / "stdlib/package.json"
    pin = seed_suite.SNAPSHOTS["stdlib"].encode()
    original = declaration.read_bytes()
    require(pin in original, "wrong dependency fixture ineffective")
    declaration.write_bytes(original.replace(pin, b"0" * 64))
    for route, relative in EXAMPLES.items():
        controls[f"{route}-wrong-dependencies"] = (source / relative, wrong)
    controls["unsupported-package"] = (dependencies / "builtin", dependencies)
    controls["absent-dependencies"] = (source / EXAMPLES["hello"], run.root / "absent")
    return controls


def producer_checks(run, binary, label, modules, evidence, measured, lowerer):
    for route, item in modules.items():
        other = modules["calculator" if route != "calculator" else "echo"]
        for control, argv, frame in (
            ("wrong-pin", (*item.request[:-1], "0" * 64), item.path),
            ("other-package-row", item.request, other.path),
        ):
            out = run.command(f"{route}-{control}-{label}", binary, *argv, stdin_path=frame, exit_status=1)
            require(not (out.stdout or out.stderr), "producer refusal emitted bytes")
    for role, path in (("active-checker", run.root / "active-checker.frame"), ("active-lowerer", lowerer)):
        record = evidence["authenticated_source_rows"][role]
        result = run.command(f"{role}-{label}", binary, "project-launcher-projector", *record["pins"], stdin_path=path)
        require(not result.stderr and sha256(result.stdout).hexdigest()
                == measured["producer"]["outputs"][role]["rust_sha256"], f"{role}: v22 producer output changed")


def compare_packages(run, args, source, launcher, level, suffix, cases, expected, modules, generation, common):
    results = {}
    compiler = digest(launcher)
    for route, relative in EXAMPLES.items():
        rust = run.root / f"{route}-{suffix}.rs"
        output = run.emit(f"{route}-package-{suffix}", launcher, source / relative, rust)
        common.setdefault(route, output.stdout)
        require(output.stdout == common[route] and digest(rust) == modules[route].emissions[(f"O{level}", generation)][1],
                f"{route}: full Rust differs from another measured invocation")
        elf = rust.with_suffix("")
        cycle.build(run, args, rust, elf, level)
        observed = observe_cases(elf, cases[route], run.root)
        require(observed == expected[route], f"{route}: raw stdout/stderr/status differ from the pinned native observations")
        require(digest(launcher) == compiler, f"{route}: compiler changed while testing packages")
        results[route] = {"compiler_elf_sha256": compiler, "rust_sha256": digest(rust),
                          "program_elf_sha256": digest(elf), "cases": observed}
    return results


def measured_suite(run, args, source, modules, receipts, echo_transport, cases, expected):
    evidence = json.loads(args.cycle_receipt.read_bytes())
    require(evidence["lowerer_input_mode"] == "live_authored_carrier_pipe", "wrong measured v22 cycle")
    # The frozen frame fixture imports the test client, even though the
    # fixture generator performs no daemon operations.
    support = run.root / "cycle-support"
    support.mkdir()
    client = Path("draft/build/server/mcp_client.py")
    hello.archive(args.checkout, cycle.CYCLE, [client, client.with_name("run_timing.py")], support)
    sys.path.insert(0, str((support / client).parent))
    lowerer, parity, fixtures = calc_cycle.captured_controls(run, args, evidence, source)
    deps = source / seed_suite.PACKAGES
    controls = make_package_controls(run, source, deps)
    common, results = {}, {}
    for level in (0, 3):
        label = f"O{level}"
        proof = evidence["levels"][label]
        require(proof["authored_lowerer_carrier"]["reader_sha_source_rust_sha256"] == digest(args.sha_rust),
                f"{label}: maintained SHA input differs from the measured cycle")
        shared = cycle.sha_archive(run, args, level)
        stdio = args.captures / (cycle.ARCHIVE + ("-opt.rlib" if level == 3 else ".rlib"))
        require(digest(stdio) == proof["host_link_inputs"]["stdio_archive_sha256"], f"{label}: wrong stdio archive")
        results[label] = []
        for measured in proof["passes"]:
            number = measured["generation"]
            suffix = f"{label}-{number}"
            require(number == len(results[label]) + 1, "unexpected generation counter")
            producer_base = (args.captures / f"producer-{suffix}.rs").read_bytes()
            launcher_base = (args.captures / f"compiler-{suffix}.rs").read_bytes()
            require(sha256(producer_base).hexdigest() == measured["producer"]["assembled_rust_sha256"]
                    and sha256(launcher_base).hexdigest() == measured["launcher"]["assembled_rust_sha256"],
                    f"{suffix}: pinned original measured Rust differs")
            producer_rust = run.root / f"producer-{suffix}.rs"
            producer_rust.write_bytes(producer_source(producer_base, modules))
            producer = producer_rust.with_suffix("")
            cycle.build(run, args, producer_rust, producer, level, (f"llmlang_native={shared}",))
            regenerated = {}
            for route, item in modules.items():
                emitted = run.command(f"regenerate-{route}-{suffix}", producer, *item.request, stdin_path=item.path)
                require(not emitted.stderr and emitted.stdout.startswith(cycle.HEADER)
                        and sha256(emitted.stdout).hexdigest() == item.emissions[(label, number)][0],
                        f"{route}: regenerated module bytes differ from the independent generation receipt")
                regenerated[route] = emitted.stdout
            producer_checks(run, producer, suffix, modules, evidence, measured, lowerer)
            launcher_rust = run.root / f"compiler-{suffix}.rs"
            launcher_rust.write_bytes(launcher_source(launcher_base, source, modules, regenerated, echo_transport,
                                                      receipts["echo"]["echo_package_field_sha256"]))
            launcher = launcher_rust.with_suffix("")
            cycle.build(run, args, launcher_rust, launcher, level, (f"llmlang_native={stdio}", f"hello_sha={shared}"))
            for i, (name, path) in enumerate(fixtures.items()):
                prior = parity[name]
                observed = run.command(f"v22-frame-{suffix}-{i}", launcher, stdin_path=path, exit_status=prior["status"])
                require(sha256(observed.stdout).hexdigest() == prior["stdout_sha256"] and
                        sha256(observed.stderr).hexdigest() == prior["stderr_sha256"], f"{name}: frozen frame changed")
            for name, (package, dependency) in controls.items():
                run.environment["LLMLANG_BOOTSTRAP_DEPENDENCIES"] = str(dependency)
                observed = run.command(f"{name}-{suffix}", launcher, package, exit_status=1)
                require(not (observed.stdout or observed.stderr), f"{name}: package refusal emitted bytes")
            run.environment["LLMLANG_BOOTSTRAP_DEPENDENCIES"] = str(deps)
            groups = compare_packages(run, args, source, launcher, level, suffix, cases, expected, modules, number, common)
            require(sum(len(group["cases"]) for group in groups.values()) == 41 and
                    {group["compiler_elf_sha256"] for group in groups.values()} == {digest(launcher)},
                    "shared launcher did not run all 41 contracts")
            results[label].append({"generation": number, "producer_elf_sha256": digest(producer),
                                   "launcher_elf_sha256": digest(launcher), "launcher_rust_sha256": digest(launcher_rust),
                                   "linked_modules": {route: sha256(rust).hexdigest() for route, rust in regenerated.items()},
                                   "packages": groups, "package_refusals": list(controls), "frozen_v22_frames": len(fixtures)})
        require(len(results[label]) == 2, f"{label}: missing measured generation")
    return results


def verify(args):
    args.checkout = args.checkout.resolve(strict=True)
    args.captures = args.captures.resolve(strict=True)
    output = args.output.resolve()
    require(not output.is_relative_to(args.checkout), "proof output must be outside checkout")
    run = Run(output, output)
    pinned_inputs(args)
    git = executable(Path("/usr/bin/git"))
    for revision, tree in ((cycle.CYCLE, cycle.CYCLE_TREE), (hello.SOURCE, hello.TREE), (ECHO_SOURCE, ECHO_TREE)):
        observed = run.command(f"tree-{revision[:8]}", git, "-C", args.checkout, "rev-parse", f"{revision}^{{tree}}")
        require(observed.stdout.strip().decode() == tree, "pinned Git tree differs")
    echo = run.command("echo-adapter", git, "-C", args.checkout, "show", f"{ECHO_SOURCE}:{ECHO_TRANSPORT}").stdout
    require(sha256(echo).hexdigest() == ECHO_TRANSPORT_SHA, "published Echo adapter differs from pin")
    source = output / "source"
    source.mkdir()
    paths = [*EXAMPLES.values(), *(seed_suite.PACKAGES / name for name in (*seed_suite.DEPENDENCIES, "bootstrap_scalar"))]
    hello.archive(args.checkout, hello.SOURCE, paths, source)
    receipts = {name: json.loads(getattr(args, f"{name}_receipt").read_bytes()) for name in EXAMPLES}
    modules = load_modules(run, args, receipts)
    cases, expected, replays = native_baseline(run, args, source, receipts)
    stages = measured_suite(run, args, source, modules, receipts, echo, cases, expected)
    report = output / "unified-package-cycle.json"
    report.write_text(json.dumps({"scope": "captured-measured-cycle-unified-package-suite", "cycle_source": cycle.CYCLE,
                                  "echo_source": ECHO_SOURCE, "input_pins": PINNED,
                                  "module_rows": {name: {"pins": item.request, "sha256": digest(item.path)}
                                                  for name, item in modules.items()},
                                  "native_baseline": expected, "native_replays": replays, "stages": stages,
                                  "commands": run.commands}, indent=2) + "\n")
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "output", "captures", *PINNED):
        parser.add_argument("--" + name.replace("_", "-"), required=True, type=Path)
    try:
        print(verify(parser.parse_args()))
    except (BootstrapError, OSError, ValueError) as error:
        raise SystemExit(str(error)) from error
