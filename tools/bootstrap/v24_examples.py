"""Regenerate and test the checked-in example routes on the measured v24 executable."""

from dataclasses import dataclass
from hashlib import sha256
import json
from pathlib import Path
import shutil
from unittest.mock import patch

from bootstrap import calculator_stage_cycle as calculator, hello_stage_cycle as cycle, hello_world_fields as hello
from bootstrap.native_example_cases import observe_cases, read_cases
from bootstrap_conformance import digest, native_artifact, require


REFERENCE = "fe284ad118c966864f2c9dd1d2dd1d52469209b10677d994396e1ac7a542892c"
REFERENCE_REVISION = "909da1358fddb243fc46b1fa2c90a38e8a7e6f67"
ECHO_REVISION = "746b32546948ec659ae2f5cbcf9746220bd291ab"
ECHO_TRANSPORT_SHA = "d1d031141d8077a022e465962c4f0f08d70d333a0717959e2a8253bd3cc5ff4d"
TRANSPORTS = {
    "hello": ("hello_stage_transport.rs", "081a20bf732d8bdb6f3db71a8bd835fbb771f4b40bd746238debffb06854f9a3"),
    "calculator": ("calculator_stage_transport.rs", "fda980ebf1ea09c8e2690d15f695e3ff9c2c5fa0d8c1928b15a64c2062ac8ca0"),
}
EXAMPLES = {
    "hello": ("0001-hello-world", 5),
    "echo": ("0002-echo", 9),
    "calculator": ("0003-calculator", 27),
}
SYMBOL = "lower_command_entry"


@dataclass(frozen=True)
class Example:
    frame: bytes
    body_path: Path
    request: tuple
    inventory: list
    package: Path
    cases: list
    expected: list
    module_sha256: str
    rust_sha256: str


def load(run, args):
    if args.example_suite is None:
        return None
    require(digest(args.example_suite) == REFERENCE, "wrong unified example evidence")
    comparison = json.loads(args.example_suite.read_bytes())
    require(comparison["scope"] == "captured-measured-cycle-unified-package-suite", "wrong example scope")
    source = run.root / "examples-source"
    source.mkdir()
    paths = [Path("draft/examples") / name for name, _ in EXAMPLES.values()]
    paths += [Path("draft/packages") / name for name in ("builtin", "syscalls", "stdlib")]
    hello.archive(args.checkout, hello.SOURCE, paths, source)
    examples = {}
    dependencies = source / "draft/packages"
    for route, (name, count) in EXAMPLES.items():
        evidence = comparison["module_rows"][route]
        request = tuple(evidence["pins"])
        publication = args.example_publications / route / "portable-package"
        cap = calculator.ROW_LIMIT if route == "calculator" else 16384
        frame, _ = cycle.selected_frame(publication, raw_limit=cap)
        impl, body, contract, signature, arch, os, signature_row, syntax = cycle.split_frame(frame)
        require(request[0] == f"project-{route}-module" and request[2:5] == (impl.decode(), contract.decode(), signature.decode())
                and request[1] == json.loads((publication / "package.json").read_bytes())["snapshot_id"]
                and sha256(frame).hexdigest() == evidence["sha256"] and not (arch or os)
                and signature == signature_row and syntax == cycle.SIGNATURE.encode(),
                f"{route}: wrong authenticated projector source")
        package = source / "draft/examples" / name
        cases = read_cases(package)
        first = comparison["stages"]["O0"][0]
        expected = first["packages"][route]["cases"]
        require(cases == read_cases(args.checkout / "draft/examples" / name)
                and len(cases) == len(expected) == count,
                f"{route}: wrong checked-in process contracts")
        inventory = evidence["authoritative_files"]
        hashes = bytearray()
        for relative, size, pin, *_ in inventory:
            group, filename = relative.split("/", 1)
            path = (package if group == "root" else dependencies / group) / filename
            require(path.stat().st_size == size and digest(path) == pin, f"{route}: wrong package authority file")
            if group == "root":
                require((args.checkout / "draft/examples" / name / filename).read_bytes() == path.read_bytes(),
                        f"{route}: checked-in package differs from the frozen package")
            hashes.extend(bytes.fromhex(pin))
        require(sha256(hashes).hexdigest() == evidence["authority_sha256"], f"{route}: wrong package authority")
        module_sha, rust_sha = first["linked_modules"][route], first["packages"][route]["rust_sha256"]
        require(all(row["linked_modules"][route] == module_sha and row["packages"][route]["rust_sha256"] == rust_sha
                    and row["packages"][route]["cases"] == expected for stages in comparison["stages"].values() for row in stages), f"{route}: invalid comparison pins")
        path = run.root / f"example-{route}.body"
        path.write_bytes(body)
        examples[route] = Example(frame, path, request, inventory, package, cases, expected, module_sha, rust_sha)
    echo = run.command("example-echo-transport", "/usr/bin/git", "-C", args.checkout, "show",
                       f"{ECHO_REVISION}:tools/bootstrap/echo_stage_transport.rs").stdout
    require(sha256(echo).hexdigest() == ECHO_TRANSPORT_SHA, "wrong pinned Echo I/O transport")
    transports = {"echo": echo}
    for route, (file, pin) in TRANSPORTS.items():
        transports[route] = (args.checkout / "tools/bootstrap" / file).read_bytes()
        require(sha256(transports[route]).hexdigest() == pin, f"{route}: wrong checked-in I/O transport")
    return Suite(examples, transports, dependencies, make_controls(run, examples, dependencies))


def make_controls(run, examples, dependencies):
    wrong = run.root / "example-wrong-dependencies"
    shutil.copytree(dependencies, wrong)
    manifest = wrong / "stdlib/package.json"
    raw = manifest.read_bytes()
    snapshot = json.loads(raw)["snapshot_id"].encode()
    require(raw.count(snapshot) == 1, "wrong-dependency mutation ineffective")
    manifest.write_bytes(raw.replace(snapshot, b"0" * 64))
    controls = {"unknown": (dependencies / "builtin", dependencies)}
    for route, example in examples.items():
        for kind in ("index", "snapshot"):
            target = run.root / f"example-{route}-wrong-{kind}"
            shutil.copytree(example.package, target)
            path = target / ("bindings.index.json" if kind == "index" else "package.json")
            raw = path.read_bytes()
            path.write_bytes(raw[:-1] if kind == "index" else raw.replace(
                json.loads(raw)["snapshot_id"].encode(), b"0" * 64))
            controls[f"{route}-wrong-{kind}"] = (target, dependencies)
        controls[f"{route}-wrong-dependencies"] = (example.package, wrong)
    return controls


def adapt_transport(raw, route):
    helper, main = raw.split(b"\nfn main() {", 1)
    declaration = f"fn {route}_package(package: &Path) -> Option<Vec<u8>> {{".encode()
    env = (f'    let dependencies = std::path::PathBuf::from(std::env::var_os("LLMLANG_{route.upper()}_DEPENDENCIES")?);\n'
           .encode())
    require(main and helper.count(declaration) == helper.count(env) == 1, f"{route}: wrong package transport shape")
    return helper.replace(declaration, declaration.replace(b"package: &Path", b"package: &Path, dependencies: &Path")
                          ).replace(env, b"")


def manifest_files(route, inventory):
    roles = {"root/functions.dump": "F", "root/function_signatures.dump": "S"}
    if route == "calculator":
        files = ",\n".join(f"    ({json.dumps(name)}, {size})" for name, size, *_ in inventory)
        known = f"const CALCULATOR_FRAME: [u8; 32] = {list(bytes.fromhex(calculator.projector.CLOSURE_SHA))};"
        return f"const CALCULATOR_FILES: [(&str, usize); {len(inventory)}] = [\n{files}\n];\n{known}\n".encode()
    files = ",\n".join(f"    ({json.dumps(name)}, {size}, b'{roles.get(name, '-')}')" for name, size, *_ in inventory)
    pin = hello.FIELD_SHA if route == "hello" else ECHO_FRAME_SHA
    known = f"const {route.upper()}_FRAME_SHA: [u8; 32] = {list(bytes.fromhex(pin))};"
    return (f"const {route.upper()}_FILES: [(&str, usize, u8); {len(inventory)}] = [\n{files}\n];\n{known}\n"
            ).encode()


ECHO_FRAME_SHA = "ff9ab680a2357f33092b5802f52a0c44546d184bafa7c1ce60fadccec3187b87"
MAIN_PREFIX = b"""
    if let Some(status) = v24_examples::run(&args) {
        std::process::exit(status);
    }
"""
RUST_HEAD = b"""
mod v24_examples {
use super::{lower_authenticated_source, projector_append, projector_bytes, v24_digest};
mod hello_sha {
    pub(super) fn authenticated_sha256(input: &[u8], output: &mut [u8]) -> bool {
        let digest = super::v24_digest(input);
        if digest.len() != 32 || output.len() != 32 {
            return false;
        }
        output.copy_from_slice(&digest);
        true
    }
}
"""
RUST_TAIL = """
pub(super) fn run(args: &[Vec<u8>]) -> Option<i32> {{
    let selected = match args.first().map(Vec::as_slice) {{
{regeneration}
        _ => None,
    }};
    if let Some((pins, size, end, expected)) = selected {{
        if !args.iter().map(Vec::as_slice).eq(pins.iter().copied()) {{
            return Some(1);
        }}
        let mut input = Vec::new();
        if std::io::stdin().lock().take((size + 1) as u64).read_to_end(&mut input).is_err() {{
            return Some(2);
        }}
        if input.len() != size || v24_digest(&input) != expected {{
            return Some(1);
        }}
        return Some(write(lower_authenticated_source(&input[72..end], b"{signature}")));
    }}
    let [package] = args else {{ return None }};
    let package = Path::new(std::ffi::OsStr::from_bytes(package));
    if !package.is_absolute() {{
        return None;
    }}
    Some(read_package(package).map_or(1, write))
}}

fn read_package(package: &Path) -> Option<Vec<u8>> {{
    let root = std::env::var_os("LLMLANG_BOOTSTRAP_DEPENDENCIES")?;
    let deps = Path::new(&root);
    if !deps.is_absolute() {{
        return None;
    }}
    let identity = [{lengths}].into_iter().find_map(|length| read_exact_file(&package.join("package.json"), length))?;
    match identity.as_slice() {{
{routes}
        _ => None,
    }}
}}

fn write(bytes: Vec<u8>) -> i32 {{
    if bytes.is_empty() {{
        return 1;
    }}
    match std::io::stdout().lock().write_all(&bytes) {{
        Ok(()) => 0,
        Err(_) => 2,
    }}
}}
}}
"""


class Suite:
    def __init__(self, examples, transports, dependencies, controls):
        self.examples = examples
        self.dependencies = dependencies
        self.controls = controls
        chunks, modules, routes, sizes = [], [], [], set()
        for route, example in examples.items():
            chunks.append(manifest_files(route, example.inventory))
            transport = transports[route]
            if route != "calculator":
                transport = adapt_transport(transport, route)
            else:
                transport = transport.replace(b"calculator_sha::", b"super::hello_sha::")
            chunks.append(transport)
            request = ", ".join(f'b"{pin}".as_slice()' for pin in example.request)
            size = len(example.frame)
            end = 72 + len(example.body_path.read_bytes())
            frame = list(sha256(example.frame).digest())
            modules.append(f'        Some(b"{example.request[0]}") => {{\n'
                           f'            const PINS: &[&[u8]] = &[{request}];\n'
                           f'            Some((PINS, {size}usize, {end}usize, {frame}))\n        }}')
            metadata = (example.package / "package.json").read_bytes()
            sizes.add(len(metadata))
            literal = hello.literal(metadata).removeprefix("&").removesuffix("[..]")
            function = "calculator_package::project" if route == "calculator" else f"{route}_package"
            routes.append(f"        {literal} => {function}(package, deps),")
        chunks.append(RUST_TAIL.format(regeneration="\n".join(modules), signature=cycle.SIGNATURE,
                                       lengths=", ".join(map(str, sorted(sizes))), routes="\n".join(routes)).encode())
        self.transport = b"\n".join(chunks)

    def assemble(self, modules):
        require(modules.keys() == self.examples.keys(), "missing measured example compiler module")
        return RUST_HEAD + b"use std::os::unix::ffi::OsStrExt;\n" + b"".join(
            f"mod {route}_projector {{\nuse super::{{projector_append, projector_bytes}};\npub(super) ".encode()
            + modules[route] + b"\n}\n" for route in self.examples) + self.transport

    def prepare(self, transport, compiler, emit_source):
        modules = {route: emit_source(transport, compiler, f"prepare-example-{route}",
                                     example.body_path, cycle.SIGNATURE, SYMBOL)
                   for route, example in self.examples.items()}
        self.validate(modules)
        return modules

    def validate(self, modules):
        require(all(sha256(modules[route]).hexdigest() == item.module_sha256 for route, item in self.examples.items()),
                "example compiler Rust differs from pinned authored output")

    def measure(self, run, args, transport, compiler, level, count, link):
        linked = native_artifact(compiler)
        emitted, evidence = {}, {}
        for route, example in self.examples.items():
            emitted[route] = transport.call(f"{count}-example-{route}", compiler, *example.request, stdin=example.frame)
            for control, request, frame in (
                ("wrong-pin", (*example.request[:-1], "0" * 64), example.frame),
                ("truncated-row", example.request, example.frame[:-1]),
                ("overlong-row", example.request, example.frame + b"\0"),
                ("changed-row", example.request, example.frame[:-1] + bytes((example.frame[-1] ^ 1,))),
            ):
                transport.call(f"{count}-example-{route}-{control}", compiler, *request, stdin=frame, status=1)
        self.validate(emitted)
        suffix = f"{level}-{count}"
        for name, (package, dependencies) in self.controls.items():
            with patch.dict(run.environment, LLMLANG_BOOTSTRAP_DEPENDENCIES=str(dependencies)):
                refused = run.command(f"example-control-{name}-{suffix}", compiler, package, exit_status=1)
                require(not (refused.stdout or refused.stderr), f"{name}: refused example package emitted bytes")
        for route, example in self.examples.items():
            with patch.dict(run.environment, LLMLANG_BOOTSTRAP_DEPENDENCIES=str(self.dependencies)):
                result = run.command(f"emit-example-{route}-{suffix}", compiler, example.package)
            require(not result.stderr and sha256(result.stdout).hexdigest() == example.rust_sha256
                    and native_artifact(compiler) == linked, f"{route}: package output or compiler identity changed")
            program, _ = link(run, args, level, f"example-{route}-{count}", result.stdout)
            observed = observe_cases(program, example.cases, run.root)
            require(observed == example.expected, f"{route}: process case differs from reference")
            evidence[route] = {"compiler": linked, "rust_sha256": example.rust_sha256, "cases": observed,
                               "emitted_module_sha256": example.module_sha256,
                               "module_frame_sha256": sha256(example.frame).hexdigest(), "module_request": example.request}
        require(sum(len(value["cases"]) for value in evidence.values()) == 41, "example case inventories are incomplete")
        return emitted, evidence
