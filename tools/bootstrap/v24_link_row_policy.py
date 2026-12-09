"""Link the published authored selected-row provider into the measured v24 package command."""

import argparse
import ast
import json
from pathlib import Path
import subprocess
import sys

from bootstrap import v24_entry_rewrite as entry, v24_link_closure as closure, v24_own_package as prior
from bootstrap import v24_package_dispatch as dispatch, v24_provider_package as package, v24_two_stage as stage
from bootstrap.native_source_seam import IsolatedTransport
from bootstrap_conformance import BootstrapError, Run, TARGET, digest, executable, native_artifact, require


FRONTEND_REV = "64c6c91cea391ee4a5ca3fa612b704c5e0311213"
GATE_RUST = "df636b6c6f73df611b4ed10f0ba6e00064c4e5495269a91943955f20997a5bc3"
BASELINE_RECEIPT = "3e8f5437ef6cc64a3e2b9ed4094521f2aa5ad840b6029c8a945edcf0add3aded"
SUPPORT_OPERATION = "project-v24-support"
SUPPORT_SIGNATURES = {
    "scanner": ("lower_authenticated_source", entry.REWRITER_SIGNATURE,
                "fn lower_authenticated_source(input: &[u8], links: &[u8]) -> Vec<u8> "),
    "full-lexer": ("v24_lower_full", entry.REWRITER_SIGNATURE,
                   "fn v24_lower_full(input: &[u8], links: &[u8]) -> Vec<u8> "),
    "package-launcher": ("llmlang_package_entry", "(args: LaunchArgs) -> ExitStatus",
                         "fn llmlang_package_entry(args: LaunchArgs) -> ExitStatus "),
}
POLICY_REV = "e8ce710bd2a871442eaec8d2fbeb13df38b8bcad"
POLICY_RUST = "776e0d74c7aff7df08aa94e58155c6b3e0bfe1f7aeb6114740f32a39e83a573f"
LOWER_REV = "0a7c2be794d52a2c090846292635f5bbfad04388"
EXPORTER_REV = "9f524f73bcda14e70a3d94c1724b50c79bdbe511"
EXPORTER_RUST = "9c7430f1a28b445b5b5feb810301c840904bdc2bdd2610daf7288d1f5e317360"
FRAME_SET_SHA256 = "5b7d1e0b2d4dcc4147955e8ed3d88be96411f4018649b71fb373c05b1be307d6"
FIELD_RUST_SHA256 = "c76a15eeac86975ac3267453e1b3fa3a47b667e6ece5a766f1f24eee736c842f"
EXPORTER_RUNTIME = {
    "libcrypto.so.3": "a4e00ad0bb09d820ba5c41672567e965d4ca03153f7842751ef243355a569805",
    "libz.so.1": "6c13931760210e8b391b63a337dfe4071346c4ad6e3827694edb7b6989bb16dd",
    "libzstd.so.1": "2b6086dc619ad12d716a5a6a6cec162b7ff9a71bd772b1d07b51751c503afefd",
}
HOST_CRYPTO = Path("/usr/lib/x86_64-linux-gnu/libcrypto.a")
CRYPTO_PIN = "d8089260dc704bda3d3985ffb0ec250065f4554009208fc11031061ec1260614"
COMPRESSION_PINS = {
    "z": "7818da3ec35f602c6f3ea5b0e574a208bb3e492a247e9c2fa994ee539d3c5069",
    "zstd": "e676109feb647fc46e658d9a85849723426dead95a487733fbfed06aff4060a4",
}
SIGNATURE_ONLY = (prior.ENTRY, prior.FULL_CHECKER, prior.LEGACY_LOWERER)
MAIN = b"""
fn main() {
    let args: LaunchArgs = std::env::args_os().skip(1).map(std::os::unix::ffi::OsStringExt::into_vec).collect();
    if args.first().is_some_and(|arg| arg == b"project-v24-module" || arg == b"project-v24-support") {
        std::process::exit(llmlang_package_entry(args));
    }
    std::process::exit(llmlang_main(args));
}
"""
BYTE_ABI = b"""
fn projector_bytes(bytes: &[u8]) -> Vec<u8> { bytes.to_vec() }
fn projector_append(out: &mut Vec<u8>, bytes: &[u8]) { out.extend_from_slice(bytes); }
"""
SHA_TRANSPORT = b"""
#[link(name = "crypto", kind = "static")]
extern "C" {
    fn SHA256(data: *const u8, len: usize, output: *mut u8) -> *mut u8;
}

fn v24_digest(row: &[u8]) -> Vec<u8> {
    let mut digest = [0; 32];
    if unsafe { SHA256(row.as_ptr(), row.len(), digest.as_mut_ptr()) }.is_null() {
        return Vec::new();
    }
    digest.to_vec()
}

fn v24_policy_bytes(args: &LaunchArgs, row: &[u8]) -> Vec<u8> {
    let digest = v24_digest(row);
    if digest.is_empty() { return Vec::new(); }
    let mut input = Vec::new();
    input.extend_from_slice(&(args.len() as u32).to_le_bytes());
    for arg in args {
        let Ok(size) = u32::try_from(arg.len()) else { return Vec::new() };
        input.extend_from_slice(&size.to_le_bytes());
        input.extend_from_slice(arg);
    }
    input.extend_from_slice(&digest);
    input.extend_from_slice(row);
    v24_row_policy::admit(&input)
}
"""


def blob(run, args, rev, path, label):
    data = run.command(label, "/usr/bin/git", "-C", args.checkout, "show", f"{rev}:{path}")
    require(not data.stderr and data.stdout, f"{label}: missing published source")
    return data.stdout


def load_authored_lowering(run, args, rows):
    source = blob(run, args, LOWER_REV, "tools/bootstrap/v24_full_lowerer_rewrite.py", "published-lowering-source")
    constants = {}
    for node in ast.parse(source.decode()).body:
        if isinstance(node, ast.Assign) and len(node.targets) == 1 and isinstance(node.targets[0], ast.Name):
            if node.targets[0].id in ("LOWER", "STD_VEC", "STD_EXTEND"):
                constants[node.targets[0].id] = ast.literal_eval(node.value)
    signature = prior.split_fields(rows[prior.FULL_LOWERER]["frame"])[-1].decode("ascii")
    lower = constants["LOWER"].replace("@SIGNATURE@", json.dumps(signature))
    lower = lower.replace("@VEC@", constants["STD_VEC"]).replace("@EXTEND@", constants["STD_EXTEND"])
    # Adapt the published standalone emitter's status returns to its linked
    # byte-vector interface. Its lexer, operand rules and output stay authored.
    lower = lower.replace("return 1;", 'return stdlib::to_vec(b"");')
    lowering = run.root / "authored-lower.body"
    lowering.write_text(
        "{\n    let used = slice::len(input);\n"
        "    if slice::len(links) != 192 { return stdlib::to_vec(b\"\"); }\n"
        "    let args = [&b\"\"[..], &b\"\"[..], &b\"\"[..], &links[..64], &links[64..128], &links[128..192]];\n"
        + lower + "\n    output\n}\n", encoding="ascii",
    )
    return lowering


def launcher_body(own, rows):
    old = dispatch.authored_dispatch(own).decode("ascii")
    old = closure.replace_once(old, 'b"project-v24-module" => 12,',
                               'b"project-v24-module" => 12,\n'
                               '        9 if &args[0][..] == b"project-v24-support" => 13,')
    old = closure.replace_once(old, "if mode == 12 && (", "if (mode == 12 || mode == 13) && (")
    old = closure.replace_once(old, "match mode { 12 => 125129,", "match mode { 12 | 13 => 125129,")
    marker = "    if mode == 12 {\n"
    support_route = """    if mode == 13 {
        let digest = v24_digest(bytes);
        let mut selector = &b""[..];
        let mut index: Usize = 0;
        while index < V24_SUPPORT_ROWS.len() {
            let row = V24_SUPPORT_ROWS[index];
            if &args[3][..] == row.0 && &args[4][..] == row.1 && &digest[..] == row.2
                && &args[5][..] == row.3 {
                selector = row.4;
                break;
            }
            index += 1;
        }
        if slice::len(selector) == 0 { return 1; }
        lower_authenticated_source(bytes, selector)
    } else """
    prefix = f'''    if mode == 12 && (&args[3][..] == b"{prior.ENTRY}" || &args[3][..] == b"{prior.FULL_LOWERER}") {{
        let admitted = v24_policy_bytes(&args, bytes);
        if slice::len(&admitted[..]) == 0 {{ return 1; }}
        if &args[3][..] == b"{prior.FULL_LOWERER}" {{
            let mut pins = stdlib::to_vec(&args[3][..]);
            stdlib::extend_from_slice(pins, &args[4][..]);
            stdlib::extend_from_slice(pins, &args[5][..]);
            v24_lower_full(&admitted[..], &pins[..])
        }} else {{
            let start = field_end(&admitted[..], 0);
            let end = field_end(&admitted[..], start);
            if end > slice::len(&admitted[..]) || end < start + 4 {{ return 1; }}
            lower_authenticated_source(&admitted[start + 4..end], b"(args: LaunchArgs) -> ExitStatus")
        }}
    }} else '''
    return closure.replace_once(old, marker, support_route + prefix.lstrip() + manifest_route(rows)
                                + marker.lstrip()).encode("ascii")


def manifest_route(rows):
    """Pin the exact verified frame envelope for the non-provider routes."""
    arms = []
    for impl, row in rows.items():
        if impl in (prior.ENTRY, prior.FULL_LOWERER, entry.FIELD_END):
            continue
        digest_bytes = "".join("\\x" + row["frame_sha256"][i:i + 2] for i in range(0, 64, 2))
        arms.append(f'            b"{impl}" => &args[4][..] == b"{row["pins"][1]}"'
                    f' && &args[5][..] == b"{row["pins"][2]}" && &digest[..] == b"{digest_bytes}",')
    signature_only = " || ".join(f'&args[3][..] == b"{impl}"' for impl in SIGNATURE_ONLY)
    return f'''if mode == 12 && &args[3][..] != b"{entry.FIELD_END}" {{
        let digest = v24_digest(bytes);
        let selected = match &args[3][..] {{
{chr(10).join(arms)}
            _ => false,
        }};
        if !selected {{ return 1; }}
        let mut offset: Usize = 0;
        let mut field: Usize = 0;
        let mut body = &b""[..];
        let mut signature = &b""[..];
        while field < 8 {{
            let end = field_end(bytes, offset);
            if end > used || end < offset + 4 {{ return 1; }}
            if field == 1 {{ body = &bytes[offset + 4..end]; }}
            if field == 7 {{ signature = &bytes[offset + 4..end]; }}
            offset = end;
            field += 1;
        }}
        if offset != used {{ return 1; }}
        let mut selector = stdlib::to_vec(b"");
        if !({signature_only}) {{
            stdlib::extend_from_slice(selector, &args[3][..]);
            stdlib::extend_from_slice(selector, b" ");
        }}
        stdlib::extend_from_slice(selector, signature);
        lower_authenticated_source(body, &selector[..])
    }} else '''


def verified_frontends(run, args):
    publication = args.frontend / "v24-front-end-regeneration.json"
    stage.pins_match(publication, args.frontend_sha256, "published same-pass frontend proof")
    proof = json.loads(publication.read_bytes())
    require(proof["kind"] == "adr016-v24-front-end-regeneration"
            and proof["runtime_host_sha256"] == EXPORTER_RUNTIME["libcrypto.so.3"],
            "unexpected frontend proof or host SHA primitive")
    sources = {
        "exporter": (EXPORTER_REV, "v24-spg-export-spg", EXPORTER_RUST),
        "admission": (POLICY_REV, "v24-row-policy-spg", POLICY_RUST),
        "gate": (FRONTEND_REV, "v24-front-end-route-gate-spg", GATE_RUST),
    }
    require({row["role"] for row in proof["policy_rows"]} == set(sources), "wrong published policy set")
    for row in proof["policy_rows"]:
        revision, package_name, _ = sources[row["role"]]
        source = blob(run, args, revision, f"tools/bootstrap/{package_name}/functions.json",
                      f'{row["role"]}-spg')
        require(any(entry.checksum(item["canonicalBody"].encode()) == row["body_sha256"]
                    for item in json.loads(source)), "frontend receipt does not match published authored source")
    runtime = []
    for name, pin in EXPORTER_RUNTIME.items():
        host = Path("/usr/lib/x86_64-linux-gnu") / name
        stage.pins_match(host, pin, "authored export dynamic runtime")
        runtime.append((str(host), f"/lib/x86_64-linux-gnu/{name}"))
    args.bwrap = executable(args.bwrap)
    stage.pins_match(args.bwrap, stage.BWRAP_SHA256, "export isolation")
    by_pass = {}
    for level in stage.OPT_LEVELS:
        records = proof["stages"][level]
        require([row["generation"] for row in records] == [1, 2], "wrong measured frontend passes")
        for record in records:
            generation = record["generation"]
            gate = record["input_gate_origin"]
            if generation == 1:
                require(gate["kind"] == "warmup", "missing declared first frontend warmup")
            else:
                prior_pass = records[0]
                require(gate["kind"] == "measured_public_producer" and gate["generation"] == 1
                        and gate["producer_elf_sha256"] == prior_pass["producer_elf_sha256"]
                        and record["linked_gate_rust_sha256"] == prior_pass["emitted_gate_rust_sha256"]
                        and record["wrong_gate_trust_refused"], "pass two did not link the measured pass-one gate")
            require(record["emitted_gate_rust_sha256"] == GATE_RUST, "unexpected measured frontend route gate")
            label = f"{level}-pass{generation}"
            linked = record["linked"]
            require(record["route_gate_omission_refused"]
                    and all(linked[name]["missing_module_link_refused"] for name in ("exporter", "admission")),
                    f"{label}: missing frontend omission evidence")
            stage.pins_match(executable(args.frontend / f"producer-{label}"), record["producer_elf_sha256"],
                             "measured frontend producer")
            exporter = executable(args.frontend / f"exporter-{label}")
            stage.pins_match(exporter, linked["exporter"]["elf_sha256"], "same-pass linked authored exporter")
            gate_module = args.frontend / label / "route-gate-definition.rs"
            stage.pins_match(gate_module, GATE_RUST, f"{label} measured route gate Rust")
            require((args.frontend / f"producer-{label}.rs").read_bytes().count(gate_module.read_bytes()) == 1,
                    f"{label}: full producer does not contain the expected frontend gate")
            exporter_module = args.frontend / label / "exporter-policy.rs"
            provider_module = args.frontend / label / "selected-row-provider.rs"
            for role, file in (("exporter", exporter_module), ("admission", provider_module)):
                pin = linked[role]["module_rust_sha256"]
                require(pin == sources[role][2], f"{label}: {role} differs from published authored Rust")
                stage.pins_match(file, pin, f"{label} {role} Rust")
            # Confirm the executable's published source consumes this exact
            # pass's emitted module, rather than another similarly named file.
            require((args.frontend / f"exporter-{label}.rs").read_bytes().count(exporter_module.read_bytes()) == 1,
                    f"{label}: exporter source does not contain its same-pass emitted policy")
            by_pass[level, generation] = (
                IsolatedTransport(args.bwrap, exporter, exporter, extra_runtime=runtime),
                provider_module.read_bytes(), record,
            )
    return by_pass, proof


def export_same_rows(args, transport, reference):
    functions, signatures = entry.inventory(args.bundle)
    return {impl: stage.export_row(transport, transport.reader, args.bundle, functions, signatures, impl, reference)
            for impl in reference}


def scanner_body(run, args, rows, oracle, exporter):
    functions, signatures = entry.inventory(args.bundle)
    base = stage.export_row(exporter, exporter.reader, args.bundle,
                            functions, signatures, stage.REWRITER, {stage.REWRITER: {
                                "frame_sha256": "f3fe209f3e79c20edfa22745e08af301403fda5a04f33933457d981eece3661b",
                                "frame_bytes": 3323,
                            }})
    indexed = {}
    for impl, row in rows.items():
        parts = prior.split_fields(row["frame"])
        body = run.root / f"{impl[:8]}.body"
        body.write_bytes(parts[1])
        signature = parts[-1].decode()
        indexed[impl] = {"body": body, "signature": signature, "selector": impl + " " + signature,
                         "role": "capacity" if signature.startswith("(length: I32") else "offset"}
    authored = entry.extend_rewriter(prior.split_fields(base["frame"])[1], indexed, functions, args.bundle)
    skip = (prior.ENTRY, prior.FULL_CHECKER, prior.LEGACY_LOWERER, prior.FULL_LOWERER)
    extended = closure.scanner_text(authored.decode("ascii"), oracle,
                                   {impl: row for impl, row in indexed.items() if impl not in skip}, functions)
    marker = "    let header = if links == "
    tagged = []
    for role, (_, signature, header) in SUPPORT_SIGNATURES.items():
        tagged.append(f'links == b{json.dumps(role + " " + signature)} {{\n'
                      f'        &b{json.dumps(header)}[..]\n    }} else if ')
    extended = closure.replace_once(extended, marker, "    let header = if " + "".join(tagged) + "links == ")
    path = run.root / "authored-scanner.body"
    path.write_text(extended, encoding="ascii")
    return path, indexed, base


def emit_source(transport, compiler, label, source, selector, symbol):
    result = transport.call(label, compiler, selector, stdin=source.read_bytes())
    stage.exact_module(result, symbol)
    return result


def support_manifest(scanner, lowering, launcher, rows, rewriter):
    inputs = {
        "scanner": (scanner, {"source": prior.SOURCE, "implementation": stage.REWRITER,
                              "frame_sha256": rewriter["frame_sha256"],
                              "abi_headers_oracle_sha256": prior.BASE_RUST}),
        "full-lexer": (lowering, {"lexer_source": LOWER_REV, "implementation": prior.FULL_LOWERER,
                                 "frame_sha256": rows[prior.FULL_LOWERER]["frame_sha256"]}),
        "package-launcher": (launcher, {"source": prior.SOURCE, "implementation": prior.ENTRY,
                                        "frame_sha256": rows[prior.ENTRY]["frame_sha256"],
                                        "ordered_package_frames_sha256": FRAME_SET_SHA256}),
    }
    return {role: {"path": path, "sha256": digest(path), "identity": identity,
                   "symbol": SUPPORT_SIGNATURES[role][0], "signature": SUPPORT_SIGNATURES[role][1],
                   "selector": role + " " + SUPPORT_SIGNATURES[role][1]}
            for role, (path, identity) in inputs.items()}


def support_descriptor(inputs):
    values = []
    for role, module in inputs.items():
        pin = module["sha256"]
        literal = "".join("\\x" + pin[index:index + 2] for index in range(0, 64, 2))
        values.append(f'    (b"{role}", b"{pin}", b"{literal}", '
                      f'b{json.dumps(module["signature"])}, b{json.dumps(module["selector"])}),')
    return ("\nconst V24_SUPPORT_ROWS: &[(&[u8], &[u8], &[u8], &[u8], &[u8])] = &[\n"
            + "\n".join(values) + "\n];\n").encode()


def emit_support(transport, compiler, inputs, count):
    result = {}
    deps = tuple(prior.DEPENDENCIES.values())
    for role, module in inputs.items():
        argv = (SUPPORT_OPERATION, prior.SNAPSHOT, prior.PACKAGE, role, module["sha256"], module["signature"], *deps)
        body = module["path"].read_bytes()
        out = transport.call(f"{count}-support-{role}", compiler, *argv, stdin=body)
        stage.exact_module(out, module["symbol"])
        result[role] = out
        negatives = {
            "wrong-body": (argv, body + b" "),
            "wrong-source-pin": ((*argv[:4], "0" * 64, *argv[5:]), body),
            "wrong-abi": ((*argv[:5], "(input: ByteSlice) -> ByteVec", *argv[6:]), body),
            "wrong-dependencies": ((*argv[:6], *reversed(deps)), body),
            "unknown-role": ((*argv[:3], "unsupported", *argv[4:]), body),
        }
        for name, (invalid, payload) in negatives.items():
            transport.call(f"{count}-support-{role}-{name}", compiler, *invalid, stdin=payload, status=1)
    return result


def join_compiler(host, rows, modules, support):
    require(set(support) == set(SUPPORT_SIGNATURES), "missing measured compiler support module")
    return stage.assemble(host, rows, modules) + b"".join(b"\n" + support[role] for role in SUPPORT_SIGNATURES)


def link(run, args, level, name, rust, *, crypto=False, omit=False):
    file = run.root / f"{name}-{level}.rs"
    file.write_bytes(rust)
    binary = file.with_suffix("")
    extra = ("-L", f"native={HOST_CRYPTO.parent}", "-l", "static=z", "-l", "static=zstd") if crypto else ()
    if omit:
        extra += ("--emit=metadata", "--error-format=short")
    executed = run.command(f"link-{name}-{level}", args.rustc, "--edition=2021", "--target", TARGET,
                           "-C", f"linker={args.linker}", "-C", f"opt-level={level[1:]}",
                           "-C", "overflow-checks=yes", *extra, file, "-o", binary, exit_status=int(omit))
    return binary, executed


def verify(args):
    run = Run(args.output.resolve(), args.output.resolve())
    stage.pins_match(args.baseline, BASELINE_RECEIPT, "prior complete package proof")
    baseline = json.loads(args.baseline.read_bytes())
    expected_package_rust = baseline["levels"]["O0"]["passes"][0]["emitted"]
    require(len(expected_package_rust) == 32, "incomplete package baseline")
    frontends, frontend_proof = verified_frontends(run, args)
    initial_exporter = frontends["O0", 1][0]
    rows, bindings, _ = package.prepare_inputs(args, run, exporter=initial_exporter)
    require(entry.checksum(b"".join(row["frame"] for row in rows.values())) == FRAME_SET_SHA256,
            "authored exporter did not reproduce the exact package manifest")
    for tool in ("rustc", "linker"):
        actual = executable(getattr(args, tool))
        stage.pins_match(actual, prior.PINS[tool], tool)
        setattr(args, tool, actual)
    stage.pins_match(HOST_CRYPTO, CRYPTO_PIN, "host SHA-256 archive")
    for dependency, pin in COMPRESSION_PINS.items():
        stage.pins_match(HOST_CRYPTO.with_name(f"lib{dependency}.a"), pin, "host crypto dependency")
    stage.pins_match(args.oracle, prior.BASE_RUST, "bound Stage 0 ABI oracle")
    policy_receipt = args.policy / "v24-row-policy.json"
    stage.pins_match(policy_receipt, args.policy_sha256, "published policy proof")
    proof = json.loads(policy_receipt.read_bytes())
    oracle = args.oracle.read_bytes()
    lowering = load_authored_lowering(run, args, rows)
    scanner_ll, indexed, rewriter_row = scanner_body(run, args, rows, oracle, initial_exporter)
    preparation_exports = initial_exporter.commands.copy()
    launcher = run.root / "package-entry.body"
    launcher.write_bytes(launcher_body(prior.split_fields(rows[prior.ENTRY]["frame"])[1], rows))
    support_inputs = support_manifest(scanner_ll, lowering, launcher, rows, rewriter_row)
    support_data = support_descriptor(support_inputs)
    spans = [closure.named_span(oracle, row["symbol"]) for row in rows.values()]
    main_span = closure.named_span(oracle, "main")
    for start, _, end in sorted([main_span, *spans], reverse=True):
        oracle = oracle[:start] + oracle[end:]
    host = (oracle + MAIN + BYTE_ABI + support_data + SHA_TRANSPORT
            + b"\nuse self::llmlang_source_" + entry.FIELD_END.encode() + b" as field_end;\n")

    results, parity = {}, None
    fixtures = entry.semantic_fixtures(run, args.checkout)
    for name, row, operation, pin in (
        ("legacy guard", rows[prior.GUARD], "project-projector", prior.GUARD_RUST),
        ("full rewriter", rewriter_row, "project-launcher-projector",
         "dfeb31d3c06ec53a7bb17f4077f4928ce874e23100d1f465f77513c104855f02"),
    ):
        path = run.root / f"{operation}-runtime.frame"
        path.write_bytes(row["frame"])
        argv = stage.projection(row, operation)
        fixtures[name] = (path, 0, argv, pin)
        short = run.root / f"{operation}-runtime-truncated.frame"
        short.write_bytes(row["frame"][:-1])
        fixtures[name + " truncated"] = (short, 1, argv, None)
    path, _, argv, _ = fixtures["full rewriter"]
    fixtures["wrong selected implementation"] = (path, 1, (argv[0], "0" * 64, *argv[2:]), None)
    require(len(fixtures) == 27, "unexpected runtime fixture count")
    argv_for = lambda row: stage.projection(row, stage.PACKAGE_OPERATION)
    for level in stage.OPT_LEVELS:
        rewriter = executable(args.policy / f"rewriter-{level}")
        stage.pins_match(rewriter, proof["levels"][level]["rewriter_elf_sha256"], "captured authored rewriter")
        prep = IsolatedTransport(args.bwrap, frontends[level, 1][0].reader, rewriter)
        scanner = emit_source(prep, rewriter, "regenerate-scanner", scanner_ll, entry.REWRITER_SIGNATURE,
                              "lower_authenticated_source")
        emitter, _ = link(run, args, level, "scanner", prior.REWRITER_WRAPPER + scanner)
        tools = IsolatedTransport(args.bwrap, frontends[level, 1][0].reader, emitter)
        support = {"scanner": scanner}
        for role in ("full-lexer", "package-launcher"):
            module = support_inputs[role]
            support[role] = emit_source(tools, emitter, f"prepare-{role}", module["path"],
                                        module["selector"], module["symbol"])
        # Prepare every active definition from authored emitters, using the
        # pinned oracle for ABI headers only. The two measured commands below
        # replace their emitted definitions in this prepared compiler.
        modules = {}
        for impl, row in rows.items():
            if impl == prior.FULL_LOWERER:
                continue
            selector = indexed[impl]["signature"] if impl in SIGNATURE_ONLY else indexed[impl]["selector"]
            modules[impl] = emit_source(tools, emitter, f"prepare-{impl[:8]}", indexed[impl]["body"],
                                        selector, row["symbol"])
        # This minimal launcher executes the freshly regenerated lexer on the
        # published full frame; no oracle Rust is passed to it.
        mini = BYTE_ABI + support["full-lexer"] + b"""
fn main() {
    use std::io::{Read, Write};
    let mut frame = Vec::new();
    std::io::stdin().take(125129).read_to_end(&mut frame).unwrap();
    let pins = std::env::args().nth(1).unwrap();
    std::io::stdout().write_all(&v24_lower_full(&frame, pins.as_bytes())).unwrap();
}
"""
        lower_elf, _ = link(run, args, level, "full-component", mini)
        full_tools = IsolatedTransport(args.bwrap, frontends[level, 1][0].reader, lower_elf)
        full = rows[prior.FULL_LOWERER]
        modules[prior.FULL_LOWERER] = full_tools.call("prepare-full-definition", lower_elf, "".join(full["pins"]),
                                                     stdin=full["frame"])
        require(entry.checksum(modules[prior.FULL_LOWERER]) == stage.NATIVE_RUST_SHA256,
                "live full-lowerer Rust differs from published result")
        prepared_support = support.copy()
        support_origin = {"kind": "archived-authored-preparation", "rewriter_elf_sha256": digest(rewriter),
                          "scanner_preparation_elf_sha256": digest(emitter)}
        active = join_compiler(host, rows, modules, support)
        _, omission = link(run, args, level, "omit-policy", active, crypto=True, omit=True)
        require(b"E0433" in omission.stderr and b"v24_row_policy" in omission.stderr, "policy omission did not fail closed")
        passes = []
        originals = modules.copy()
        for count in (1, 2):
            exporter, policy, origin = frontends[level, count]
            compiler, _ = link(run, args, level, f"measured-{count}", active + policy, crypto=True)
            isolated = IsolatedTransport(args.bwrap, exporter.reader, compiler)
            first_invocation = len(exporter.commands)
            selected = export_same_rows(args, exporter, rows)
            require(selected == rows, "live authored export differs from the authenticated manifest")
            emitted = {}
            for impl, row in selected.items():
                out = isolated.call(f"{count}-{impl[:8]}", compiler, *argv_for(row), stdin=row["frame"])
                stage.exact_module(out, row["symbol"])
                emitted[impl] = out
            require(all(emitted[impl] == originals[impl] for impl in rows if impl != entry.FIELD_END)
                    and entry.checksum(emitted[entry.FIELD_END]) == FIELD_RUST_SHA256,
                    "package projection differs from independently authored module outputs")
            emitted_hashes = {key: entry.checksum(value) for key, value in emitted.items()}
            require(emitted_hashes == expected_package_rust, "package Rust differs from the pinned 32-definition proof")
            package.negative_requests(isolated, compiler, rows)
            for impl, row in rows.items():
                if impl in (prior.ENTRY, prior.FULL_LOWERER, entry.FIELD_END):
                    continue
                fields = prior.split_fields(row["frame"])
                fields[1] += b" "
                argv = argv_for(row)
                isolated.call(f"{count}-{impl[:8]}-same-pins-changed-body", compiler, *argv,
                              stdin=entry.frame(fields), status=1)
                isolated.call(f"{count}-{impl[:8]}-wrong-signature", compiler,
                              *stage.bad_projection_signature(argv), stdin=row["frame"], status=1)
            fresh_support = emit_support(isolated, compiler, support_inputs, count)
            require(fresh_support == prepared_support, "measured support Rust differs from its prepared counterpart")
            linked = join_compiler(host, rows, emitted, fresh_support)
            passes.append({"compiler": native_artifact(compiler), "emitted": emitted_hashes,
                           "linked_rust_sha256": entry.checksum(linked + policy), "requests": isolated.commands,
                           "frontend_producer_elf_sha256": origin["producer_elf_sha256"],
                           "frontend_gate": {"input": origin["input_gate_origin"],
                                             "emitted_rust_sha256": origin["emitted_gate_rust_sha256"]},
                           "exporter": native_artifact(exporter.reader),
                           "exporter_policy_rust_sha256": origin["linked"]["exporter"]["module_rust_sha256"],
                           "selected_policy_rust_sha256": entry.checksum(policy),
                           "exported_inputs": exporter.commands[first_invocation:],
                           "input_support_origin": support_origin,
                           "emitted_support": {role: entry.checksum(raw) for role, raw in fresh_support.items()}})
            active = linked
            support_origin = {"kind": "measured-package-producer", "generation": count,
                              "producer_elf_sha256": digest(compiler)}
        witness_rust = active + policy
        witness, _ = link(run, args, level, "linked-witness", witness_rust, crypto=True)
        omitted = {}
        for impl in sorted(rows):
            symbol = rows[impl]["symbol"]
            incomplete = dispatch.one_definition(witness_rust, symbol, b"")
            _, absent = link(run, args, level, f"omit-{impl[:8]}", incomplete, crypto=True, omit=True)
            require(any(b"E0425" in line and symbol.encode() in line for line in absent.stderr.splitlines()),
                    f"{symbol}: emitted definition omission did not fail")
            omitted[impl] = symbol
        for role, module in support_inputs.items():
            symbol = module["symbol"]
            incomplete = dispatch.one_definition(witness_rust, symbol, b"")
            target, absent = link(run, args, level, f"omit-{role}", incomplete, crypto=True, omit=True)
            require(not target.exists() and any(b"E0425" in line and symbol.encode() in line
                        for line in absent.stderr.splitlines()), f"{role}: missing measured support was not required")
            omitted[role] = symbol
        isolated = IsolatedTransport(args.bwrap, frontends[level, 1][0].reader, witness)
        for name, (source, status, argv, pin) in fixtures.items():
            out = isolated.call(name, witness, *argv, stdin=source.read_bytes(), status=status)
            require(pin is None or entry.checksum(out) == pin, f"{name}: different projected Rust")
        runtime = [(test["name"], test["exit"], test["stdout_sha256"], test["stderr_sha256"])
                   for test in isolated.commands]
        current = witness_rust, tuple(item["linked_rust_sha256"] for item in passes), runtime
        if parity is None:
            parity = current
            require(len(set(current[1])) == 1, "limited measured passes emitted different assembled Rust")
        require(parity == current, "limited linked Rust differs across optimization levels")
        results[level] = {"policy_rust_sha256": entry.checksum(policy), "policy_omission": "E0433",
                          "passes": passes, "linked_witness": native_artifact(witness), "emitted_omissions": omitted,
                          "witness_support_origin": support_origin,
                          "runtime": isolated.commands, "preparation_calls": prep.commands + tools.commands + full_tools.commands}
    receipt = run.root / "v24-complete-package.json"
    receipt.write_text(json.dumps({
        "scope": "adr016-v24-complete-package-with-measured-support",
        "baseline_receipt_sha256": BASELINE_RECEIPT,
        "support_sources": {role: {key: value for key, value in module.items() if key != "path"}
                            for role, module in support_inputs.items()},
        "support_descriptor_sha256": entry.checksum(support_data),
        "abi_oracle_sha256": prior.BASE_RUST,
        "policy_revision": POLICY_REV, "policy_receipt_sha256": args.policy_sha256, "native_lowerer_revision": LOWER_REV,
                "source": prior.SOURCE, "snapshot": prior.SNAPSHOT, "bindings": bindings, "measured_modules": sorted(rows),
        "frontend": {"origin": "emitted-by-matching-published-measured-producer",
                     "revision": FRONTEND_REV, "proof_sha256": args.frontend_sha256,
                     "route_preparation": frontend_proof["gate_warmups"],
                     "policy_source": frontend_proof["policy_rows"],
                     "runtime_adapters": frontend_proof["runtime_adapters"], "exporter_runtime": EXPORTER_RUNTIME,
                     "preparation_exports": preparation_exports},
        "host_sha256_archive": CRYPTO_PIN, "host_sha256_dependencies": COMPRESSION_PINS, "frames_sha256": entry.checksum(b"".join(row["frame"] for row in rows.values())),
        "levels": results, "host_invocations": run.commands,
    }, indent=2, sort_keys=True) + "\n")
    return receipt


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "bundle", "frontend", "policy", "oracle", "output", "rustc", "linker", "baseline"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    parser.add_argument("--bwrap", type=Path, default=Path("/usr/bin/bwrap"))
    parser.add_argument("--policy-sha256", required=True)
    parser.add_argument("--frontend-sha256", required=True)
    try:
        print(verify(parser.parse_args()))
    except (BootstrapError, OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError) as error:
        print(error, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
