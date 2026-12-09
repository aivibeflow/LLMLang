"""Re-link the two measured v22 generations with all three regenerated package routes.

The proof authenticates the current SPG publications against pinned recipes
and reuses the measured v22 captures. Optional historical observations are
read after generation. No daemon is needed.
"""

import argparse
from dataclasses import dataclass
from hashlib import sha256
from importlib import import_module
import json
from pathlib import Path
import shutil
import sys

from bootstrap import calculator_fields as calc, calculator_stage_cycle as calc_cycle
import bootstrap
from bootstrap import hello_stage_cycle as cycle, hello_world_fields as hello, seed_suite, unified_publication
from bootstrap.native_example_cases import observe_cases, read_cases
from bootstrap_conformance import BootstrapError, Run, digest, executable, require

ECHO = Path("draft/examples/0002-echo")
ECHO_SOURCE = "746b32546948ec659ae2f5cbcf9746220bd291ab"
ECHO_TREE = "f9142e71fa5b47fc9f77fe69c217d6d8426acbdf"
ECHO_TRANSPORT = "tools/bootstrap/echo_stage_transport.rs"
ECHO_TRANSPORT_SHA = "d1d031141d8077a022e465962c4f0f08d70d333a0717959e2a8253bd3cc5ff4d"
EXAMPLES = {"hello": hello.EXAMPLE, "echo": ECHO, "calculator": calc.EXAMPLE}
REFERENCE_PINS = {
    "hello_receipt": "702235e52474a9b6292677380fb84047b1a62385eb7e8cb16a134ae1c93b3936",
    "echo_receipt": "5e34a942fadf4e467f6b5cf73bbcd3cfd666884247cd2d4e7980f3e624c50217",
    "calculator_receipt": "a530b3fac148775e2233e07d5d11e8c8d1a43fc96ae69c0d397b5b1d7f6066e3",
    "native_receipt": "c2d5b9caa6166d0a89fa5685b23d2c2aeaede74fb5204de9e864482ee21f8e21",
}
PINNED = {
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
    publication: Path
    authority_sha256: str


def pinned_inputs(args):
    for name, pin in PINNED.items():
        path = getattr(args, name).resolve(strict=True)
        if name in ("reader", "rustc", "linker"):
            path = executable(path)
        require(digest(path) == pin, f"{name}: input differs from verified pin")
        setattr(args, name, path)


def package_identity(package):
    return json.loads((package / "package.json").read_bytes())["snapshot_id"]


def echo_recipe(run, checkout):
    source = run.root / "echo-source"
    source.mkdir()
    names = ("echo_fields", "echo_projector", "echo_stage_cycle")
    rooted = Path("tools/bootstrap")
    hello.archive(checkout, ECHO_SOURCE, [rooted / f"{name}.py" for name in names], source)
    pinned = source / rooted
    bootstrap.__path__.insert(0, str(pinned))
    for name in names:
        qualified = "bootstrap." + name
        existing = sys.modules.get(qualified)
        if existing is not None:
            require(digest(Path(existing.__file__)) == digest(pinned / f"{name}.py"),
                    f"{name}: loaded Echo tool differs from the pinned revision")
        else:
            import_module(qualified)
    return sys.modules["bootstrap.echo_stage_cycle"]


def calculator_recipe(run, source, rows):
    package = source / calc.EXAMPLE
    files, root_count = calc.archive_inventory(source)
    inventory = [("root/" + name[1:] if i < root_count else name[1:], size, pin)
                 for i, (name, size, pin) in enumerate(files)]
    scratch = run.root / "calculator-recipe.dump"
    functions = calc_cycle.dump_layout(package / "functions.dump", scratch, (2, 4, 5, 6, 7, 8))
    signatures = calc_cycle.dump_layout(package / "function_signatures.dump", scratch, (1, 2))
    pins = calc.package_rows(package)
    layouts = ([functions[impl] for impl, _, _ in pins], [signatures[sig] for _, _, sig in pins])
    frame = b"".join(function[4] + signature[4] for function, signature in zip(*layouts, strict=True))
    require(len(frame) == calc_cycle.projector.CLOSURE_SIZE
            and sha256(frame).hexdigest() == calc_cycle.projector.CLOSURE_SHA, "Calculator source closure differs")
    return calc_cycle.projection_source(rows, pins, layouts, [pin for _, _, pin in inventory]), inventory


def load_modules(run, args, source):
    rows = hello.reader_rows(source)
    echo = echo_recipe(run, args.checkout)
    echo_frame, echo_records = cycle.selected_frame(source / ECHO)
    echo_field_sha = sha256(echo_frame).hexdigest()
    require(echo_field_sha == echo.echo.FIELD_SHA, "Echo source frame differs")
    recipes = {
        "hello": cycle.authored_module(source, rows),
        "echo": echo.authored_echo(source, cycle, hello, rows, echo_frame, echo_records),
        "calculator": calculator_recipe(run, source, rows),
    }
    deps = source / seed_suite.PACKAGES
    for name in seed_suite.DEPENDENCIES:
        package = deps / name
        require(package_identity(package) == seed_suite.SNAPSHOTS[name], f"wrong exact dependency: {name}")
    orders = {"hello": ("builtin", "stdlib"),
              "echo": tuple(echo.echo.DEPENDENCIES),
              "calculator": seed_suite.DEPENDENCIES}
    result = {}
    for route, (body, inventory) in recipes.items():
        root = getattr(args, f"{route}_publication").resolve(strict=True)
        snapshot, implementation, contract, signature, frame = unified_publication.authenticate(
            root, f"bootstrap_{route}_stage_projector", body)
        cap = calc_cycle.ROW_LIMIT if route == "calculator" else 16384
        require(0 < len(frame) <= cap, f"{route}: compiler row exceeds its transport bound")
        request = (f"project-{route}-module", snapshot, implementation, contract, signature,
                   *(package_identity(deps / name) for name in orders[route]))
        path = run.root / f"{route}-compiler.frame"
        path.write_bytes(frame)
        authority = sha256(b"".join(bytes.fromhex(item[2]) for item in inventory)).hexdigest()
        result[route] = Module(request, frame, path, 72 + len(body.encode()), inventory, root, authority)
    return result, echo_field_sha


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


def compare_references(args, run, source, cases, stages):
    # References can attest to emitted bytes and unspecified process fields.
    # No reference is opened before generation and local checks complete.
    receipts, pins = {}, {}
    for name, pin in REFERENCE_PINS.items():
        path = getattr(args, name, None)
        if path is not None:
            path = path.resolve(strict=True)
            require(digest(path) == pin, f"{name}: reference differs from historical pin")
            setattr(args, name, path)
            receipts[name.removesuffix("_receipt")] = json.loads(path.read_bytes())
            pins[name] = pin
    expectations, replays = {}, {}
    schemas = {
        "hello": ("passes", "regenerated_module_sha256", "hello_rust_sha256"),
        "echo": ("passes", "echo_compiler_module_sha256", "emitted_echo_rust_sha256"),
        "calculator": ("stage_passes", "calculator_module_sha256", "calculator_rust_sha256"),
    }
    for route, (root, module_key, rust_key) in schemas.items():
        if route not in receipts:
            continue
        for level, generation_list in stages.items():
            for current, historical in zip(generation_list, receipts[route][root][level], strict=True):
                require(current["generation"] == historical["generation"]
                        and current["linked_modules"][route] == historical[module_key]
                        and current["packages"][route]["rust_sha256"] == historical[rust_key],
                        f"{route}: current Rust disagrees with optional reference")
    if "native" in receipts:
        baseline = receipts["native"]
        require(baseline["scope"] == "native-seed-runtime-baseline" and
                (baseline["source_revision"], baseline["source_tree"]) == (hello.SOURCE, hello.TREE),
                "native baseline used different checked-in sources")
        for route, package in EXAMPLES.items():
            record = baseline["programs"][package.name]
            require(record["build_request"]["snapshot_id"] == package_identity(source / package),
                    f"{route}: native snapshot differs")
            expectations[route] = record["cases"]
    for route, package in EXAMPLES.items():
        if route == "hello" and route in receipts:
            native = receipts[route]["native_reference"]
            artifact = args.hello_receipt.parent / "native-state/artifacts" / f"{package_identity(source / package)}-linux-x86_64"
            observations = native["cases"]
        elif route == "echo" and route in receipts:
            origin = receipts[route]["passes"]["O0"][0]
            native = origin["native_echo_seed"]
            artifact = Path(native["path"])
            observations = origin["matching_echo_cases"]
        elif route in expectations:
            native = receipts["native"]["programs"][package.name]["artifact"]
            artifact = Path(native["path"])
            observations = expectations[route]
        else:
            continue
        require(expectations.setdefault(route, observations) == observations, f"{route}: native references differ")
        for generation_list in stages.values():
            for stage in generation_list:
                require(stage["packages"][route]["cases"] == observations,
                        f"{route}: fresh streams/status disagree with native observations")
        if artifact.is_file():
            binary = executable(artifact)
            require(digest(binary) == native["sha256"], f"{route}: retained native ELF differs")
            replay = observe_cases(binary, cases[route], run.root)
            require(replay == observations, f"{route}: retained native runtime disagrees")
            replays[route] = {"artifact_sha256": digest(binary), "cases": replay}
    return expectations, replays, pins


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


def compare_packages(run, args, source, launcher, level, suffix, cases, common):
    results = {}
    compiler = digest(launcher)
    for route, relative in EXAMPLES.items():
        rust = run.root / f"{route}-{suffix}.rs"
        output = run.emit(f"{route}-package-{suffix}", launcher, source / relative, rust)
        require(output.stdout == common.setdefault((route, "rust"), output.stdout),
                f"{route}: full Rust differs from another measured invocation")
        elf = rust.with_suffix("")
        cycle.build(run, args, rust, elf, level)
        observed = observe_cases(elf, cases[route], run.root)
        require(all(case["matched"] for case in observed), f"{route}: checked-in process contract failed")
        require(observed == common.setdefault((route, "processes"), observed),
                f"{route}: raw stdout/stderr/status differ across fresh generations")
        require(digest(launcher) == compiler, f"{route}: compiler changed while testing packages")
        results[route] = {"compiler_elf_sha256": compiler, "rust_sha256": digest(rust),
                          "program_elf_sha256": digest(elf), "cases": observed}
    return results


def measured_suite(run, args, source, modules, echo_transport, echo_field_sha, cases):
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
    common, common_modules, results = {}, {}, {}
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
                        and emitted.stdout == common_modules.setdefault(route, emitted.stdout),
                        f"{route}: regenerated module bytes differ between current generations")
                regenerated[route] = emitted.stdout
            producer_checks(run, producer, suffix, modules, evidence, measured, lowerer)
            launcher_rust = run.root / f"compiler-{suffix}.rs"
            launcher_rust.write_bytes(launcher_source(launcher_base, source, modules, regenerated, echo_transport,
                                                      echo_field_sha))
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
            groups = compare_packages(run, args, source, launcher, level, suffix, cases, common)
            require(sum(len(group["cases"]) for group in groups.values()) == 41 and
                    {group["compiler_elf_sha256"] for group in groups.values()} == {digest(launcher)},
                    "shared launcher did not run all 41 contracts")
            results[label].append({"generation": number, "producer_elf_sha256": digest(producer),
                                   "producer_rust_sha256": digest(producer_rust),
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
    hello.archive(args.checkout, hello.READER, [seed_suite.PACKAGES / "bootstrap_spg_framing"], source)
    modules, echo_field_sha = load_modules(run, args, source)
    cases = {route: read_cases(source / path) for route, path in EXAMPLES.items()}
    require(sum(map(len, cases.values())) == 41, "expected all 41 checked-in cases")
    stages = measured_suite(run, args, source, modules, echo, echo_field_sha, cases)
    expected, replays, references = compare_references(args, run, source, cases, stages)
    report = output / "unified-package-cycle.json"
    report.write_text(json.dumps({"scope": "captured-measured-cycle-unified-package-suite", "cycle_source": cycle.CYCLE,
                                  "echo_source": ECHO_SOURCE, "input_pins": PINNED,
                                  "module_rows": {name: {"pins": item.request, "sha256": digest(item.path),
                                                          "publication": str(item.publication),
                                                          "authority_sha256": item.authority_sha256,
                                                          "authoritative_files": item.inventory}
                                                  for name, item in modules.items()},
                                  "reference_pins": references, "native_baseline": expected, "native_replays": replays,
                                  "stages": stages, "commands": run.commands}, indent=2) + "\n")
    return report


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "output", "captures", *PINNED, *(f"{route}_publication" for route in EXAMPLES)):
        parser.add_argument("--" + name.replace("_", "-"), required=True, type=Path)
    for name in REFERENCE_PINS:
        parser.add_argument("--" + name.replace("_", "-"), type=Path)
    try:
        print(verify(parser.parse_args()))
    except (BootstrapError, OSError, ValueError) as error:
        raise SystemExit(str(error)) from error
