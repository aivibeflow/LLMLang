"""Reproduce the full v24 compiler from its package directory in each measured ELF."""

from hashlib import sha256
import json
from pathlib import Path
import shutil
from unittest.mock import patch

from bootstrap import v24_own_package as own, v24_two_stage as stage, v24_examples as examples
from bootstrap_conformance import native_artifact, require


TRANSPORT = Path(__file__).with_name("v24_own_directory_io.rs")
FRAME_ABI = "(args: LaunchArgs, bytes: ByteSlice) -> ByteVec"
FRAME_HEADER = "fn llmlang_package_entry(args: LaunchArgs, bytes: &[u8]) -> Vec<u8> "
OLD_ABI = "(args: LaunchArgs) -> ExitStatus"
EXPORT_HEAD = b"\nmod v24_package_exporter {\nuse super::{projector_append, projector_bytes};\npub(super) "
EXPORT_END = b"\n}\n"
POLICY_HEADER = b"fn lower_command_entry(input: &[u8]) -> Vec<u8> "
COMPARE_MARKER = b"\nconst V24_REBUILD_PREFIX: &[u8] = "


def changes(sources):
    """Extract the existing authored two-mode dispatcher into a frame function."""
    scanner = sources["scanner"]
    scanner = replace_once(scanner, b"package-launcher " + OLD_ABI.encode(),
                           b"package-launcher " + FRAME_ABI.encode())
    scanner = replace_once(scanner, b"fn llmlang_package_entry(args: LaunchArgs) -> ExitStatus ",
                           FRAME_HEADER.encode())
    launcher = sources["package-launcher"]
    start = b"    if (mode == 12 || mode == 13) && "
    end = b"    let mut input = match "
    require(launcher.count(start) == launcher.count(end) == 1, "wrong authored launcher argument check")
    argument_check = launcher[launcher.index(start) : launcher.index(end)].replace(
        b"if (mode == 12 || mode == 13) && (", b"if (", 1)
    begin = b"    if mode == 13 {"
    stop = b"    } else if mode >= 4 {"
    require(launcher.count(begin) == launcher.count(stop) == 1, "wrong authored selected-frame dispatcher")
    body = launcher[launcher.index(begin) : launcher.index(stop)] + b"    }\n}"
    body = replace_once(body, b"    } else if mode == 12 {", b"    } else {")
    prefix = b'''{
    if slice::len(args) != 9 || slice::len(bytes) > 125128 { return stdlib::to_vec(b""); }
    let mode: U8 = match &args[0][..] {
        b"project-v24-module" => 12,
        b"project-v24-support" => 13,
        _ => return stdlib::to_vec(b""),
    };
    let used = slice::len(bytes);
'''
    # Each old status-1 return is the same compiler refusal. The I/O
    # adapter converts empty frame output back to status 1.
    launcher = prefix + (argument_check + body).replace(b"return 1;", b'return stdlib::to_vec(b"");')
    return sources | {"scanner": scanner, "package-launcher": launcher}


def replace_once(raw, old, new):
    require(raw.count(old) == 1, "unexpected measured v24 source anchor")
    return raw.replace(old, new, 1)


def byte_literal(value):
    result = bytearray(b'b"')
    escapes = {9: b"\\t", 10: b"\\n", 13: b"\\r", 34: b'\\"', 92: b"\\\\"}
    for byte in value:
        if byte in escapes:
            result.extend(escapes[byte])
        elif 32 <= byte <= 126:
            result.append(byte)
        else:
            result.extend(f"\\x{byte:02x}".encode())
    return bytes(result) + b'"'


def byte_slice(values):
    return b"&[" + b", ".join(byte_literal(value.encode()) for value in values) + b"]"


def constant(name, kind, payload):
    return f"\nconst {name}: {kind} = ".encode() + payload + b";\n"


def table(name, kind, entries):
    return constant(name, f"&[{kind}]", b"&[\n" + b",\n".join(entries) + b",\n]")


def support_args(role, module):
    return ("project-v24-support", own.SNAPSHOT, own.PACKAGE, role, module["sha256"], module["signature"],
            *own.DEPENDENCIES.values())


def example_head(route):
    return (f"mod {route}_projector {{\nuse super::{{projector_append, projector_bytes}};\npub(super) "
            ).encode()


def policy_templates(admission):
    require(admission.count(POLICY_HEADER) == 1 and admission.endswith(b"\n}\n"),
            "unexpected measured admission wrapper")
    head = admission.split(POLICY_HEADER, 1)[0]
    return {"exporter": (EXPORT_HEAD, EXPORT_END), "admission": (head, b"\n}\n")}


class Translation:
    def __init__(self, host, bundle, rows, support, suite, policy_bodies, policy_templates):
        self.rows, self.suite = rows, suite
        self.package = bundle / own.PACKAGE
        self.dependencies = bundle
        paths = []
        for name in (own.PACKAGE, *own.DEPENDENCIES):
            paths.extend(examples.hello.authoritative(bundle / name))
        files = []
        for path in paths:
            size = path.stat().st_size
            require(size <= 1_048_576, f"{path.name}: exceeds the exporter input bound")
            files.append(f"    ({json.dumps(path.relative_to(bundle).as_posix())}, {size})".encode())
        prefix = host + TRANSPORT.read_bytes()
        prefix += constant("V24_PACKAGE_DECLARATION", "&[u8]", byte_literal((self.package / "package.json").read_bytes()))
        prefix += constant("V24_BUNDLE_DECLARATION", "&[u8]",
                           byte_literal((bundle / "stage0-bundle.json").read_bytes()))
        prefix += table("V24_FILES", "(&str, usize)", files)
        prefix += table("V24_SELECTORS", "(&[&[u8]], &[&[u8]])", (
            b"    (" + byte_slice(("bundle-fields", own.SNAPSHOT, own.PACKAGE, *rows[impl]["pins"])) + b", "
            + byte_slice(stage.projection(rows[impl], stage.PACKAGE_OPERATION)) + b")" for impl in sorted(rows)))
        prefix += table("V24_REBUILD_SUPPORT", "(&[&[u8]], &[u8])", (
            b"    (" + byte_slice(support_args(role, module)) + b", " + byte_literal(module["path"].read_bytes()) + b")"
            for role, module in support.items()))
        self.example_top = examples.RUST_HEAD + b"use std::os::unix::ffi::OsStrExt;\n"
        prefix += constant("V24_EXAMPLE_HEAD", "&[u8]", byte_literal(self.example_top))
        prefix += constant("V24_EXAMPLE_TAIL", "&[u8]", byte_literal(suite.transport))
        prefix += table("V24_REBUILD_EXAMPLES", "(&[u8], &[u8], &[u8])", (
            b"    (" + b", ".join(map(byte_literal, (example_head(route), example.body_path.read_bytes(), b"\n}\n")))
            + b")" for route, example in suite.examples.items()))
        prefix += table("V24_REBUILD_POLICIES", "(&[u8], &[u8], &[u8])", (
            b"    (" + b", ".join(map(byte_literal, (head, policy_bodies[role], tail))) + b")"
            for role, (head, tail) in policy_templates.items()))
        self.prefix = prefix + COMPARE_MARKER + byte_literal(prefix) + b";\n"

    def compose(self, own_modules, support, example_modules, exporter, admission):
        require(len(support) == 3, "incomplete measured compiler support")
        return (stage.assemble(self.prefix, self.rows, own_modules)
                + b"".join(b"\n" + item for item in support.values())
                + self.suite.assemble(example_modules) + EXPORT_HEAD + exporter + EXPORT_END + admission)

    def measure(self, run, compiler, level, generation, expected, package):
        suffix = f"{level}-{generation}"
        name = f"rebuild-v24-package-{suffix}"
        identity = native_artifact(compiler)
        with patch.dict(run.environment, LLMLANG_BOOTSTRAP_DEPENDENCIES=str(package.parent)):
            result = run.emit(name, compiler, package, run.root / f"v24-rebuilt-{suffix}.rs")
        raw = result.stdout
        require(raw == expected and native_artifact(compiler) == identity,
                f"{suffix}: directory output differs from the complete authenticated module link")
        return raw, {"compiler": identity, "command": name, "rust_sha256": sha256(raw).hexdigest(),
                     "dependency_root": str(package.parent)}

    def negative_controls(self, run, compiler, suffix):
        for label, relative, mutate in (
            ("missing-functions", "bootstrap_scalar/functions.dump", None),
            ("changed-row", "bootstrap_scalar/functions.dump", lambda data: data[:-1] + bytes((data[-1] ^ 1,))),
            ("missing-signatures", "bootstrap_scalar/function_signatures.dump", None),
            ("changed-index", "bootstrap_scalar/functions.index.json", lambda data: data[:-1]),
            ("wrong-binding", "bootstrap_scalar/bindings.dump", lambda data: data[:-1] + bytes((data[-1] ^ 1,))),
            ("wrong-dependencies", "stdlib/package.json", lambda data: data[:-1]),
        ):
            root = run.root / f"own-package-{label}"
            target = root / relative
            if not root.exists():
                shutil.copytree(self.dependencies, root)
                if mutate is None:
                    target.unlink()
                else:
                    target.write_bytes(mutate(target.read_bytes()))
            with patch.dict(run.environment, LLMLANG_BOOTSTRAP_DEPENDENCIES=str(root)):
                result = run.command(f"own-package-{label}-{suffix}", compiler, root / own.PACKAGE, exit_status=1)
            require(not (result.stdout or result.stderr), f"{label}: invalid own package emitted bytes")
