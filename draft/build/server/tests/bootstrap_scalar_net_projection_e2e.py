"""Regenerate the launcher entry and the portable projector dependency group."""

import argparse
import io
import json
import os
from pathlib import Path
import runpy
import subprocess
import tarfile
import tempfile

from bootstrap_scalar_call_projection_e2e import corrupt_hash, field_spans
from bootstrap_scalar_e2e import PACKAGES, kernel, run_rust
from bootstrap_scalar_lsc_e2e import EXAMPLES
from bootstrap_scalar_own_frame_loop_e2e import emit
from bootstrap_scalar_own_guard_e2e import rows
from bootstrap_scalar_own_launch_e2e import compiler_inputs
from bootstrap_scalar_own_validator_e2e import observe_functions
from bootstrap_scalar_recursive_emitter_e2e import compile_rust, digest, pins
from bootstrap_scalar_recursive_entry_e2e import TRANSPORT, missing_entry_control, prepare_producer, runtime_source
from bootstrap_scalar_recursive_launcher_e2e import RUNTIME, extract_parent, first_generation
from bootstrap_scalar_recursive_validator_e2e import run_cases
from mcp_e2e import server, shutdown_suite_daemons


# Rust emitted from the unchanged rows at 59732e043ee8d20d2024aad8f5274ace8863fa15.
# The original general projector produced these bytes before the scanner moved.
PARENT_SCANNER_RUST_SHA256 = {
    "token": "3a62c60ea79550f28e1064c57cc26ae476c7b78557b7796c4fa83baa7bfac0e0",
    "quoted": "46b2bfd7ee429c08d66eb5cd4cfbafe30005360d4ee57b0ec44412fd7947a659",
    "read_i32": "a79dd04565f2a0c454512af03ce4cfc032252cddd90e82eeaf800c413b88660b",
    "operator": "5ad8d28fec4cce7eac100e5958e201afa3966dc6d250acef32eac5d5ab0867ad",
    "parse_helper": "544af434c27209b499cb3c75fd521880f1e8705afe4d86e9c856df8978563dee",
}
# These exact bytes come from the general projector at the v20 parent.
PARENT_PROJECTOR_COMMIT = "6c7230836efe64fe04c82072f04636be83942c6d"
PARENT_PROJECTOR_RUST_SHA256 = {
    "validator_emitter": "4e2fb4eeec7de757fde2d55320cef0247e450b16a9cd109f4da8d1180f52e8d7",
    "frame_emitter": "5c111f3e0cfb411ccdd25552d13460ac305df284e765d17daf05ecfb481ffc7d",
    "parse_guard": "3664c3519f32051a0a30e69fa27942c0ff53465c29f36a0dd5dccc56fb7b756b",
    "project_offset": "d7a59fbcb60f8cb20bf2cedd5527e98041594e52788fdd1f8a76cc134277d664",
    "project_read": "2819f2cea6e2a0a2c5f9c4d0845e157603193f57d85a218d25d6be7debde57ab",
    "link_helper": "521be79903676d770dc9e90726694faec047cfdcb81d0f6e7e349488522661ba",
    "name_source": "4f50174ad146fcbe36762582d824bc78d15964a2c2f46ca3699fc9d65d77fdb9",
    "launch_projector": "67b03107cc486b0e273db32e1b4150506d138b8d4a73e56d352225794da1049e",
    "project_call": "8e9541a4763d7bd939d17ccdd263fce40c754884b36412a79fe255a6666f8590",
    "parse_caller": "d38994b18dfb276fbd8afa63995b0c8b7048899e3afdfeb320b4b1a1a1f82d46",
}
ROW_PARENT_COMMIT = "77c234a5bfedbaeb95de3520bf6735f345b2eb0a"
ROW_RUST_SHA256 = "875a6d0e902857b3ee930c368c05bd8c5040c197b51f4b89a28d0fb5a0300123"
ARCHIVED_CHECKER = "f44536836c8f7fc68d4860771312e6db07f6774a4ddd5e5a5dcd391b0caefaae"
ARCHIVED_CHECKER_ROW_SHA256 = "eeda79af1c7a9ecccbe556d35cf92a91aa38849b0e2b4cf1172813d30882857e"
ARCHIVED_CHECKER_RUST_SHA256 = "71a2f0eabfc0188fc4481bea145a1fc80f4aa0cc788c20b3149f46691fbbc390"
PARENT_RUST_SHA256 = {
    **PARENT_SCANNER_RUST_SHA256, **PARENT_PROJECTOR_RUST_SHA256, "row_projector": ROW_RUST_SHA256,
}
PORTABLE = ("field_end", "emitter_projector", *PARENT_RUST_SHA256)
REGENERATED = ("command_main", *PORTABLE)


def portable_requests(observer, receipt):
    deps = tuple(receipt["dependencies"][name] for name in ("builtin", "stdlib"))
    identities = {
        name: tuple(receipt["source_rows"][name][key] for key in ("implementation", "contract", "signature"))
        for name in PORTABLE
    }
    observed = observe_functions(observer, PACKAGES / "bootstrap_scalar", identities)
    argv = {name: ("project-launcher-projector", *identities[name], *deps) for name in PORTABLE}
    emitter = observed["emitter_projector"]
    body = field_spans(emitter)[1]
    altered = emitter[body].replace(b"0123456789abcdef", b"0123456789abcde0", 1)
    assert altered != emitter[body]
    wrong_contract = list(argv["field_end"])
    wrong_contract[2] = corrupt_hash(wrong_contract[2].encode(), 0).decode()
    integer = observed["read_i32"]
    integer_body = field_spans(integer)[1]
    target_at = integer.index(identities["token"][0].encode(), integer_body.start, integer_body.stop)
    signature = field_spans(integer)[7]
    wrong_type = integer.index(b"Usize", signature.start, signature.stop)
    projector = observed["project_call"]
    projector_body = field_spans(projector)[1]
    target_at_projector = projector.index(
        identities["parse_caller"][0].encode(), projector_body.start, projector_body.stop,
    )
    wrong_links = (*argv["validator_emitter"][:-1], corrupt_hash(deps[-1].encode(), 0).decode())
    return [
        ("call-projector-wrong-target", argv["project_call"], corrupt_hash(projector, target_at_projector), 1),
        ("validator-projector-wrong-snapshot", wrong_links, observed["validator_emitter"], 1),
        ("frame-projector-truncated", argv["frame_emitter"], observed["frame_emitter"][:-1], 1),
        ("integer-reader-wrong-call-target", argv["read_i32"], corrupt_hash(integer, target_at), 1),
        ("integer-reader-wrong-signature", argv["read_i32"],
         integer[:wrong_type] + b"Isize" + integer[wrong_type + len(b"Usize"):], 1),
        ("helper-parser-truncated", argv["parse_helper"], observed["parse_helper"][:-1], 1),
        *[(name, argv[name], observed[name], 0) for name in PORTABLE],
        ("field-end-wrong-contract", wrong_contract, observed["field_end"], 1),
        ("emitter-projector-altered-source", argv["emitter_projector"],
         emitter[:body.start] + altered + emitter[body.stop:], 1),
    ]


def checker_requests(work, observer, receipt):
    archive = subprocess.check_output(
        ["git", "archive", ROW_PARENT_COMMIT, "draft/packages/bootstrap_scalar"],
        cwd=PACKAGES.parent.parent,
    )
    directory = work / "checker-parent"
    with tarfile.open(fileobj=io.BytesIO(archive), mode="r:") as source:
        source.extractall(directory, filter="data")
    previous_package = directory / "draft/packages/bootstrap_scalar"
    previous_rows = json.loads((previous_package / "functions.json").read_text())
    archived, = (row for row in previous_rows if row["implHash"] == ARCHIVED_CHECKER)
    archived_pins = pins(archived)
    historical = observe_functions(observer, previous_package, {"checker": archived_pins})["checker"]
    assert digest(historical) == ARCHIVED_CHECKER_ROW_SHA256
    assert len(historical) <= 16384
    links = tuple(receipt["dependencies"][name] for name in ("builtin", "stdlib"))
    old_argv = ("project-launcher-projector", *archived_pins, *links)
    call = field_spans(historical)[1]
    mutated = historical.index(b"if !supported", call.start, call.stop) + len(b"if ")
    altered = historical[:mutated] + b" " + historical[mutated + 1:]
    assert historical[mutated:mutated + 1] == b"!"
    receipt["archived_checker_reference"] = {
        "commit": ROW_PARENT_COMMIT, "implementation": ARCHIVED_CHECKER,
        "framed_row_sha256": digest(historical), "rust_sha256": ARCHIVED_CHECKER_RUST_SHA256,
    }
    return [
        ("archived-checker", old_argv, historical, 0),
        ("archived-checker-altered-body", old_argv, altered, 1),
    ]


def missing_symbol_control(work, name, source, level, symbol, archive=None):
    path = work / f"missing-{name}-O{level}.rs"
    path.write_bytes(source)
    output = path.with_suffix("")
    args = [
        os.environ.get("RUSTC", "rustc"), "--edition=2021", "--target", "x86_64-unknown-linux-gnu",
        "-C", f"opt-level={level}", "-C", "overflow-checks=yes",
    ]
    if archive is not None:
        args += ["--extern", f"llmlang_native={archive}"]
    proc = subprocess.run([*args, str(path), "-o", str(output)], cwd=work, capture_output=True, timeout=45)
    assert proc.returncode != 0 and b"E0425" in proc.stderr and symbol.encode() in proc.stderr, proc.stderr
    assert not output.exists()
    return {"exit_status": proc.returncode, "diagnostic": "E0425", "missing_symbol": symbol,
            "rust_sha256": digest(source)}


# Only the assertions are handwritten. Every function they call is generated.
SCANNER_PROBE = br"""
fn main() {
    assert_eq!(token(b" \treturn!", 0, b"return"), 8);
    assert_eq!(token(b"returnx", 0, b"return"), 8);

    let hash = [b'a'; 64];
    let mut quoted_hash = [b'a'; 67];
    quoted_hash[0] = b' ';
    quoted_hash[1] = b'"';
    quoted_hash[66] = b'"';
    assert_eq!(quoted(&quoted_hash, 0, &hash), 67);
    assert_eq!(quoted(&quoted_hash[..66], 0, &hash), 67);
    assert_eq!(quoted(&quoted_hash, 0, &[b'b'; 64]), 68);

    let mut bytes = [0; 4];
    assert_eq!(read_i32(b" 2147483647_i32", 0, &mut bytes), 15);
    assert_eq!(bytes, [127, 255, 255, 255]);
    assert_eq!(read_i32(b"2147483648_i32", 0, &mut bytes), 15);
    assert_eq!(bytes, [127, 255, 255, 255]);
    assert_eq!(read_i32(b"0_i32", 0, &mut bytes[..3]), 6);

    assert_eq!(operator(b" *", 0), b'*');
    assert_eq!(operator(b" /", 0), 0);
    assert_eq!(parse_helper(b"{ return left + right; }"), b'+');
    assert_eq!(parse_helper(b"{ return left / right; }"), 0);
    assert_eq!(parse_helper(b"{ return left - right;"), 0);
}
"""


def run_scanner_probe(work, level, generation, replacements):
    source = work / f"scanner-probe-O{level}-{generation}.rs"
    binary = source.with_suffix("")
    source.write_bytes(b"\n".join([*(replacements[name] for name in PARENT_SCANNER_RUST_SHA256), SCANNER_PROBE]))
    compile_rust(source, binary, level)
    proc = subprocess.run([binary], cwd=work, capture_output=True, timeout=10)
    assert (proc.returncode, proc.stdout, proc.stderr) == (0, b"", b""), proc
    return {"assertions": 15, "assembled_rust_sha256": digest(source.read_bytes()),
            "executed_elf_sha256": digest(binary.read_bytes()), "exit_status": proc.returncode}


def run_archived_checker(work, level, generation, modules, entry_requests, expected):
    source = work / f"archived-checker-O{level}-{generation}.rs"
    binary = source.with_suffix("")
    source.write_bytes(b"\n".join([*modules, TRANSPORT]))
    compile_rust(source, binary, level)
    cases = [
        (name, argv, data, 1 if name == "row_projector" else status)
        for name, argv, data, status in entry_requests
        if name in ("canonical-entry", "entry-bad-snapshot", "row_projector")
    ]
    actual = run_cases(binary, cases, cwd=work)
    assert actual == {"canonical-entry": expected, "entry-bad-snapshot": b"", "row_projector": b""}
    return {
        "assembled_rust_sha256": digest(source.read_bytes()),
        "executed_elf_sha256": digest(binary.read_bytes()),
        "cases": {name: {"status": status, "stdout_sha256": digest(actual[name])}
                  for name, _argv, _data, status in cases},
    }



ACTIVE_CHECKER_IMPL = "8c5b6bfe701a47abbd951de209b61b23dcd9de829aed91eaf9b18c5a3cef137b"
ACTIVE_CHECKER_ROW = "active-checker"
REWRITER_IMPL = "184ee0382ceda231744b3f3fe8e0b4f7876466bf3461b099bec057ba1a61acb9"
REWRITER_ROW = "checker-rewriter"
ACTIVE_LOWERER_IMPL = "bf5eb11befeeb583b339ca9c595fd57ad7851eee13d046fe5b1aa778f38e2238"
ACTIVE_LOWERER_ROW = "active-lowerer"
ACTIVE_LOWERER_V22_SNAPSHOT = "a464fc9e37200ef96f923aac7ebcca3d9778d30bacacbb5e42c1401d321b37f8"
AUTHORED_INPUT_SCOPE = "adr016-v22-llmlang-authored-field-framing"
ACTIVE_LOWERER_FRAME_SHA256 = "a888813cc0dec9ab73940e1ffaa3ea9525ea73e1c52bddd1bd784b17e7adb59e"
ACTIVE_LOWERER_RUST_SHA256 = "8f2e3b70d032529ac2df2b4535dd0fc09a4f307fbb49789cfddcca2f420aae54"
HOST_LOWERER_EXACT = b"host-fixture-exact"
HOST_LOWERER_TRUNCATED = b"host-fixture-truncated"
HOST_LOWERER_CHANGED = b"host-fixture-changed"
AUTHENTICATED_SYMBOLS = {
    ACTIVE_CHECKER_ROW: "project_command_entry",
    REWRITER_ROW: "lower_authenticated_source",
    ACTIVE_LOWERER_ROW: "lower_command_entry",
}
ACTIVE_CHECKER_V22_RUST_SHA256 = "3aeacac8c5c26cb0cb929f354260fff5680b7e2b9a39d5af56c20e2b7783e1b5"
ACTIVE_CHECKER_REFERENCE = "fb587274bde200c462db2ff2cacdd25fd4098f7b"


def authenticated_requests(client, observer, prepared, receipt, host_fed_lowerer):
    # The LLMLang SPG observer verifies the saved row index and emits its
    # canonical fields. The linker gets these bytes and pins as input data.
    selected = rows(client, receipt["seed_snapshot"], "functions")
    keys = {ACTIVE_CHECKER_ROW: ACTIVE_CHECKER_IMPL, REWRITER_ROW: REWRITER_IMPL}
    if host_fed_lowerer:
        keys[ACTIVE_LOWERER_ROW] = ACTIVE_LOWERER_IMPL
    identities = {name: pins(selected[key]) for name, key in keys.items()}
    observed = observe_functions(observer, PACKAGES / "bootstrap_scalar", identities)
    links = tuple(receipt["dependencies"][name] for name in ("builtin", "stdlib"))
    requests = [(name, ("project-launcher-projector", *identities[name], *links), observed[name], 0)
                for name in keys]
    signatures = {}
    for name, _argv, framed, _status in requests:
        fields = field_spans(framed)
        assert len(fields) == 8
        if name == ACTIVE_LOWERER_ROW:
            assert len(framed) == 91675 and digest(framed) == ACTIVE_LOWERER_FRAME_SHA256
        else:
            assert len(framed) <= 16384
        signatures[name] = framed[fields[7]].decode("ascii")
    old = receipt["levels"]["O0"]["entry_producer_stage0_inputs"]["project_command_entry"]
    assert old["implementation"] == ACTIVE_CHECKER_IMPL and digest(observed[ACTIVE_CHECKER_ROW]) == old["canonical_row_sha256"]
    # Reference these exact retained v22 bytes, rather than merely comparing
    # to the two emitters built from this package.
    previous_digest = ACTIVE_CHECKER_V22_RUST_SHA256
    for level, initial in prepared.items():
        wanted = {name: emit(initial["seed"], argv[0], argv[1:], data)
                  for name, argv, data, _status in requests}
        assert wanted[ACTIVE_CHECKER_ROW] == initial["entry_producer"]["project_command_entry"]
        assert digest(wanted[ACTIVE_CHECKER_ROW]) == previous_digest
        if host_fed_lowerer:
            assert wanted[ACTIVE_LOWERER_ROW] == initial["entry_producer"]["lower_command_entry"]
            assert digest(wanted[ACTIVE_LOWERER_ROW]) == ACTIVE_LOWERER_RUST_SHA256
        initial["authenticated_rust"] = wanted
        receipt["levels"][f"O{level}"]["rewriter_stage0_reference"] = {
            "rust_sha256": digest(wanted[REWRITER_ROW]),
            "producer_elf_sha256": receipt["levels"][f"O{level}"]["stage0_seed_elf_sha256"],
        }
    receipt["authenticated_source_rows"] = {
        name: {"pins": argv[1:], "framed_row_sha256": digest(data), "framed_bytes": len(data)}
        for name, argv, data, _status in requests
    }
    receipt["authenticated_source_rows"][ACTIVE_CHECKER_ROW]["reference_commit"] = ACTIVE_CHECKER_REFERENCE
    name, argv, data, _status = requests[0]
    caller = field_spans(data)[1]
    altered = corrupt_hash(data, caller.start + 2)
    assert altered != data
    negatives = [
        ("active-checker-altered-row", argv, altered, 1),
        ("active-checker-wrong-dependency", (*argv[:-1], corrupt_hash(argv[-1].encode(), 0).decode()), data, 1),
    ]
    if host_fed_lowerer:
        lowerer_argv = requests[-1][1]
        negatives.extend([
            ("lowerer-truncated-fixture", lowerer_argv, HOST_LOWERER_TRUNCATED, 1),
            ("lowerer-altered-fixture", lowerer_argv, HOST_LOWERER_CHANGED, 1),
            ("lowerer-wrong-contract",
             (*lowerer_argv[:2], corrupt_hash(lowerer_argv[2].encode(), 0).decode(), *lowerer_argv[3:]),
             HOST_LOWERER_EXACT, 1),
            ("lowerer-wrong-dependency",
             (*lowerer_argv[:-1], corrupt_hash(lowerer_argv[-1].encode(), 0).decode()), HOST_LOWERER_EXACT, 1),
            ("lowerer-unknown-fixture", lowerer_argv, b"host-fixture-unknown", 1),
        ])
        # A real canonical compiler row with a different signature and an
        # identity outside this producer's supported source forms.
        unsupported, = (row for key, row in selected.items() if key.startswith("559689485448"))
        unsupported_pins = pins(unsupported)
        framed = observe_functions(observer, PACKAGES / "bootstrap_scalar",
                                   {"unsupported": unsupported_pins})["unsupported"]
        negatives.append(("unsupported-canonical-source",
                          ("project-launcher-projector", *unsupported_pins, *links), framed, 1))
    return requests, negatives, signatures


STARTUP_BYTE_HELPERS = b"""
fn projector_bytes(input: &[u8]) -> Vec<u8> { input.to_vec() }
fn projector_append(output: &mut Vec<u8>, input: &[u8]) { output.extend_from_slice(input); }
"""


def authenticated_transport(work, requests, signatures):
    # The host admits only the exact bytes returned by the indexed SPG
    # reader for these two pins. It moves the body to the LLMLang rewriter.
    cases = []
    invocations = []
    for name, argv, data, status in requests:
        file = f"{name}.frame"
        (work / file).write_bytes(data)
        span = field_spans(data)[1]
        params = " && ".join(f"args[{i}] == b{json.dumps(pin)}" for i, pin in enumerate(argv[2:], 2))
        selector = ""
        stdin = data
        if name == ACTIVE_LOWERER_ROW:
            # Test fixture selector only. The real frame never traverses
            # the portable stdin transport in this experiment.
            (work / "lowerer-truncated.frame").write_bytes(data[:-1])
            (work / "lowerer-altered.frame").write_bytes(corrupt_hash(data, span.start + 2))
            selector = """
        let input: &[u8] = match input {
            b"host-fixture-exact" => include_bytes!("active-lowerer.frame"),
            b"host-fixture-truncated" => include_bytes!("lowerer-truncated.frame"),
            b"host-fixture-changed" => include_bytes!("lowerer-altered.frame"),
            _ => return Some(Vec::new()),
        };
"""
            stdin = HOST_LOWERER_EXACT
        invocations.append((name, argv, stdin, status))
        cases.append(f"""
    if args[1] == b{json.dumps(argv[1])} {{{selector}
        return Some(if {params} && input == include_bytes!("{file}") {{
            lower_authenticated_source(&input[{span.start}..{span.stop}], b{json.dumps(signatures[name])})
        }} else {{ Vec::new() }});
    }}""")
    handoff = ("\nfn pinned_projection(args: &[Vec<u8>], input: &[u8]) -> Option<Vec<u8>> {"
               + "".join(cases) + "\n    None\n}\n").encode()
    original = b"project_command_entry(&input, &args[1], &args[2], &args[3], &args[4..].concat())"
    assert TRANSPORT.count(original) == 1
    startup = handoff + TRANSPORT.replace(original, b"pinned_projection(&args, &input).unwrap_or_default()")
    measured = handoff + TRANSPORT.replace(
        original, b"pinned_projection(&args, &input).unwrap_or_else(|| " + original + b")",
    )
    return startup, measured, invocations


def warm_up_checker(work, level, stage0_rewriter, startup_transport, auth_requests, expected):
    source = work / f"checker-warmup-O{level}.rs"
    source.write_bytes(b"\n".join([stage0_rewriter, STARTUP_BYTE_HELPERS, startup_transport]))
    binary = source.with_suffix("")
    compile_rust(source, binary, level)
    regenerated = run_cases(binary, auth_requests, cwd=work)
    assert regenerated == expected
    warmup_hash = digest(binary.read_bytes())
    result = {"elf_sha256": warmup_hash, "assembled_rust_sha256": digest(source.read_bytes()),
              "outputs": {name: {"rust_sha256": digest(data), "producer_elf_sha256": warmup_hash}
                          for name, data in regenerated.items()}}
    source.unlink()
    binary.unlink()
    return regenerated, result


def admit_lowerer_with_reader(work, level, requested, carrier):
    path, expected_digest = carrier
    data = path.read_bytes()
    assert digest(data) == expected_digest
    proof = json.loads(data)
    assert proof["scope"] == AUTHORED_INPUT_SCOPE
    assert proof["maximum_bytes"] == 91675 and proof["overflow_probe_bytes"] == 91676
    name, argv, row, status = requested
    assert name == ACTIVE_LOWERER_ROW and digest(row) == ACTIVE_LOWERER_FRAME_SHA256
    invocation = ("observe-fields", ACTIVE_LOWERER_V22_SNAPSHOT, "bootstrap_scalar", *argv[1:])
    assert list(invocation) == proof["invocation"]
    assert proof["ordered_dependency_snapshots"] == list(argv[-2:])
    level_proof = proof["levels"][f"O{level}"]
    pin = level_proof["authored"]
    artifact = Path(pin["path"])
    if not artifact.exists():
        artifact = path.with_name(artifact.name)
    elf = artifact.read_bytes()
    assert elf.startswith(bytes((0x7F,)) + b"ELF") and digest(elf) == pin["sha256"]
    response = subprocess.run(
        [artifact.resolve(), *invocation], input=row, cwd=work, capture_output=True, timeout=30,
    )
    assert (response.returncode, response.stderr, response.stdout) == (0, b"", row)
    assert digest(response.stdout) == level_proof["stdout_sha256"]
    return (name, argv, response.stdout, status), {
        "origin": "llmlang_authored_transport", "receipt_sha256": expected_digest,
        "authored_snapshot": proof["authored_snapshot"], "executed_elf_sha256": pin["sha256"],
        "invocation": invocation, "row_sha256": digest(response.stdout),
    }


def measure(work, prepared, entry_requests, requests, receipt, authenticated, carrier):
    isolated = work / "seed-free"
    isolated.mkdir()
    auth_requests, auth_negatives, signatures = authenticated
    targets = {name for name, _argv, _data, _status in auth_requests}
    host_fed_lowerer = ACTIVE_LOWERER_ROW in targets
    if carrier:
        receipt["lowerer_input_mode"] = "authored_carrier_stdout_then_linked_fixture"
    else:
        receipt["lowerer_input_mode"] = "host_fed_authenticated_fixture" if host_fed_lowerer else "stage0_reference"
    receipt["portable_transport_max_bytes"] = 16384
    for initial in prepared.values():
        initial["seed"].unlink()
    assert all(not initial["seed"].exists() for initial in prepared.values())

    for level, initial in prepared.items():
        label = f"O{level}"
        proof = receipt["levels"][label]
        level_requests = auth_requests
        if carrier:
            lowerer, = (request for request in auth_requests if request[0] == ACTIVE_LOWERER_ROW)
            admitted, input_proof = admit_lowerer_with_reader(isolated, level, lowerer, carrier)
            proof["authored_lowerer_carrier"] = input_proof
            level_requests = [admitted if request[0] == ACTIVE_LOWERER_ROW else request for request in auth_requests]
        startup_transport, measured_transport, warmup_requests = authenticated_transport(
            isolated, level_requests, signatures,
        )
        producer_requests = [*entry_requests, *warmup_requests, *auth_negatives]
        stage0 = proof["stage0_compiler_owned_outputs"]
        expected = {}
        for name in REGENERATED:
            discarded = isolated / f"discarded-{label}-{name}.rs"
            discarded.write_bytes(initial["source_modules"].pop(name))
            expected[name] = digest(discarded.read_bytes())
            assert expected[name] == stage0[name]["rust_sha256"]
            discarded.unlink()
        assert all(expected[name] == prior for name, prior in PARENT_RUST_SHA256.items()), expected
        assert not initial["source_modules"]

        shared = initial["entry_producer"].pop("field_end")
        assert digest(shared) == expected["field_end"]
        producer_bootstrap = initial["entry_producer"]
        assert set(producer_bootstrap) == {"project_command_entry", "lower_command_entry"}
        prior_auth = initial.pop("authenticated_rust")
        assert producer_bootstrap.pop("project_command_entry") == prior_auth[ACTIVE_CHECKER_ROW]
        active_rust, warmup = warm_up_checker(
            isolated, level, prior_auth[REWRITER_ROW], startup_transport, warmup_requests, prior_auth,
        )
        active_producer = warmup["elf_sha256"]
        warmup["compiler_owned_inputs"] = {
            REWRITER_ROW: {**proof["rewriter_stage0_reference"], "origin": "stage0_warmup"},
        }
        if host_fed_lowerer:
            assert producer_bootstrap.pop("lower_command_entry") == prior_auth[ACTIVE_LOWERER_ROW]
        prior_auth.clear()
        assert producer_bootstrap.keys().isdisjoint(AUTHENTICATED_SYMBOLS[name] for name in targets)
        expected_auth = {name: warmup["outputs"][name]["rust_sha256"] for name in targets}
        projected = initial["baseline"]
        passes = []
        producer_dependencies = proof["entry_producer_stage0_inputs"]
        field_producer = proof["stage0_seed_elf_sha256"]
        runtime_producer = field_producer
        controls = {}
        for generation in (1, 2):
            producer_modules = {
                **producer_bootstrap,
                "field_end": shared,
                **{AUTHENTICATED_SYMBOLS[name]: data for name, data in active_rust.items()},
            }
            if generation == 2:
                for symbol in (AUTHENTICATED_SYMBOLS[name] for name in sorted(targets)):
                    omitted = [data for name, data in producer_modules.items() if name != symbol]
                    controls[f"producer_without_{symbol}"] = missing_symbol_control(
                        isolated, f"producer-{symbol}", b"\n".join([*omitted, measured_transport]),
                        level, symbol,
                    )
                controls["producer_without_field_end"] = missing_symbol_control(
                    isolated, "producer-field-end", b"\n".join([*(data for name, data in producer_modules.items()
                                                             if name != "field_end"), measured_transport]),
                    level, "field_end",
                )

            producer_source = isolated / f"producer-{label}-{generation}.rs"
            producer_source.write_bytes(b"\n".join([*producer_modules.values(), measured_transport]))
            producer = producer_source.with_suffix("")
            compile_rust(producer_source, producer, level)
            producer_elf = producer.read_bytes()
            assert producer_elf.startswith(bytes((0x7F,)) + b"ELF")
            producer_hash = digest(producer_elf)
            produced = run_cases(producer, producer_requests, cwd=isolated)
            assert {name: digest(produced[name]) for name in targets} == expected_auth
            for name in REGENERATED:
                case = "canonical-entry" if name == "command_main" else name
                assert digest(produced[case]) == expected[name], (label, name)
            assert digest(produced["archived-checker"]) == ARCHIVED_CHECKER_RUST_SHA256
            replacements = {"command_main": produced["canonical-entry"],
                            **{name: produced[name] for name in PORTABLE}}
            assert all(not (isolated / f"discarded-{label}-{name}.rs").exists() for name in REGENERATED)

            if generation == 1:
                without_main = isolated / f"missing-main-{label}.rs"
                without_main.write_bytes(runtime_source({
                    **initial["source_modules"], **{name: replacements[name] for name in PORTABLE},
                }, projected))
                controls["launcher_without_entry"] = missing_entry_control(
                    isolated, without_main, without_main.with_suffix(""), initial["archive"], level,
                )
                symbols = {name: name for name in PARENT_RUST_SHA256}
                symbols.update({"emitter_projector": "lower_emitter",
                                "validator_emitter": "validator_emit", "frame_emitter": "frame_emit",
                                "row_projector": "project_row"})
                for name, symbol in symbols.items():
                    remaining = {key: data for key, data in replacements.items() if key != name}
                    controls[f"launcher_without_{name}"] = missing_symbol_control(
                        isolated, f"launcher-{name}",
                        runtime_source({**initial["source_modules"], **remaining}, projected),
                        level, symbol, archive=initial["archive"],
                    )

            source = isolated / f"compiler-{label}-{generation}.rs"
            source.write_bytes(runtime_source({**initial["source_modules"], **replacements}, projected))
            binary = source.with_suffix("")
            compile_rust(source, binary, level, archive=initial["archive"])
            inputs = {
                **{name: {**stage0[name], "origin": "stage0"} for name in initial["source_modules"]},
                **{name: {"origin": f"producer_pass_{generation}", "rust_sha256": digest(replacements[name]),
                          "producer_elf_sha256": producer_hash} for name in REGENERATED},
                **{name: {"origin": "stage0" if generation == 1 else "launcher_pass_1",
                          "rust_sha256": digest(projected[name]), "producer_elf_sha256": runtime_producer}
                   for name in RUNTIME},
            }
            projected = run_cases(binary, requests, cwd=isolated)
            assert projected == initial["baseline"]
            for name, (data, status) in compiler_inputs().items():
                assert kernel(binary, data, status=status) == initial["frames"][name], name
            run_rust(isolated, kernel(binary, projected["call"]), EXAMPLES)
            elf = binary.read_bytes()
            assert elf.startswith(bytes((0x7F,)) + b"ELF")
            runtime_producer = digest(elf)
            passes.append({
                "generation": generation,
                "producer": {
                    "executed_elf_sha256": producer_hash,
                    "assembled_rust_sha256": digest(producer_source.read_bytes()),
                    "compiler_owned_inputs": {
                        **{name: producer_dependencies[name] for name in producer_bootstrap},
                        **{AUTHENTICATED_SYMBOLS[row]: {"origin": "portable_warmup" if generation == 1 else "producer_pass_1",
                                  "producer_elf_sha256": active_producer,
                                  "rust_sha256": digest(active_rust[row])}
                           for row in sorted(targets)},
                        "field_end": {"origin": "stage0_warmup" if generation == 1 else "producer_pass_1",
                                      "rust_sha256": digest(shared), "producer_elf_sha256": field_producer},
                    },
                    "outputs": {name: {"rust_sha256": digest(data), "producer_elf_sha256": producer_hash}
                                for name, data in {**replacements, **{row: produced[row]
                                                                     for row in sorted(targets)}}.items()},
                    "archived_checker_rust_sha256": digest(produced["archived-checker"]),
                    "cases": {name: {"status": status, "argv": argv, "stdin_sha256": digest(data),
                                      "stdout_sha256": digest(produced[name])}
                              for name, argv, data, status in producer_requests},
                },
                "scanner_probe": run_scanner_probe(isolated, level, generation, replacements),
                "launcher": {
                    "executed_elf_sha256": runtime_producer,
                    "assembled_rust_sha256": digest(source.read_bytes()),
                    "compiler_owned_inputs": inputs,
                    "runtime_outputs": {name: {"rust_sha256": digest(projected[name]),
                                               "producer_elf_sha256": runtime_producer} for name in RUNTIME},
                    "matched_projections": len(requests),
                    "matched_compiler_frames": len(initial["frames"]),
                },
            })
            passes[-1]["archived_checker_probe"] = {
                **run_archived_checker(
                    isolated, level, generation,
                    (produced["archived-checker"], producer_modules["lower_command_entry"], shared),
                    entry_requests, produced["canonical-entry"],
                ),
                "archived_checker": {"origin": f"producer_pass_{generation}",
                                     "producer_elf_sha256": producer_hash,
                                     "rust_sha256": ARCHIVED_CHECKER_RUST_SHA256},
                "lower_command_entry": passes[-1]["producer"]["compiler_owned_inputs"]["lower_command_entry"],
                "field_end": passes[-1]["producer"]["compiler_owned_inputs"]["field_end"],
            }
            active_rust = {name: produced[name] for name in targets}
            active_producer = producer_hash
            shared = replacements["field_end"]
            field_producer = producer_hash
            producer.unlink()
            producer_source.unlink()
            binary.unlink()

        proof.update({
            "native_seed_executables_removed": len(prepared),
            "discarded_stage0_launcher_rust": expected,
            "negative_link_controls": controls,
            "stage0_only_compiler_modules": {
                "before": {"launcher": 0, "producer_only": 1 if host_fed_lowerer else 2,
                           "total": 1 if host_fed_lowerer else 2},
                "after": {"launcher": len(initial["source_modules"]), "producer_only": len(producer_bootstrap),
                          "total": len(initial["source_modules"]) + len(producer_bootstrap)},
            },
            "host_producer_transport_sha256": digest(measured_transport),
            "host_warmup_transport_sha256": digest(startup_transport + STARTUP_BYTE_HELPERS),
            "checker_warmup": warmup,
            "passes": passes,
        })
        mode = "host-fed fixture" if host_fed_lowerer else "portable checker"
        counts = f"{1 if host_fed_lowerer else 2}→{len(producer_bootstrap)}"
        print(f"{label} ({mode}): {counts} Stage 0-only compiler modules, "
              f"{len(controls)} missing-module controls, "
              f"{len(producer_requests)} producer cases and {len(requests)} launcher projections per pass, "
              f"{len(initial['frames'])} compiler frames matched", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("reader_checkout", type=Path)
    parser.add_argument("--receipt", type=Path, help="write the verified execution receipt as JSON")
    parser.add_argument("--host-fed-lowerer", action="store_true",
                        help="link the exact lowerer SPG row as a host-fed test fixture")
    parser.add_argument("--authored-lowerer-input-receipt", type=Path,
                        help="reader lane receipt for the exact lowerer row")
    parser.add_argument("--authored-lowerer-input-receipt-sha256",
                        help="expected digest of the reader lane receipt")
    args = parser.parse_args()
    carrier = None
    if args.authored_lowerer_input_receipt or args.authored_lowerer_input_receipt_sha256:
        if not (args.host_fed_lowerer and args.authored_lowerer_input_receipt
                and args.authored_lowerer_input_receipt_sha256):
            parser.error("the authored reader requires --host-fed-lowerer and both receipt arguments")
        carrier = (args.authored_lowerer_input_receipt.resolve(), args.authored_lowerer_input_receipt_sha256)
    reader = args.reader_checkout.resolve()
    observer_factory = runpy.run_path(
        str(reader / "draft/build/server/tests/bootstrap_spg_framing_e2e.py")
    )["make_byte_observer"]

    with tempfile.TemporaryDirectory() as directory:
        work = Path(directory)
        parent = extract_parent(work)
        try:
            with server(args.server.resolve(), work / "state") as client:
                packages = {
                    name: client.call("import_package", {"path": str(PACKAGES / name)})
                    for name in ("builtin", "syscalls", "stdlib", "bootstrap_scalar")
                }
                prior = client.call("import_package", {"path": str(parent)})
                provider = client.call("import_package", {"path": str(PACKAGES / "bootstrap_scalar_stdio")})
                reader_snapshot = client.call("import_package", {
                    "path": str(reader / "draft/packages/bootstrap_spg_framing"),
                })
                observer = observer_factory(client, reader_snapshot)
                prepared, requests, receipt = first_generation(
                    client, observer, packages, provider, parent, prior["snapshot_id"],
                )
                entry_requests = prepare_producer(
                    client, observer, packages, parent, prior["snapshot_id"], prepared, receipt,
                )
                portable = portable_requests(observer, receipt)
                entry_requests += portable + checker_requests(work, observer, receipt)
                authenticated = authenticated_requests(client, observer, prepared, receipt, args.host_fed_lowerer)
                validator_projectors = {
                    "token", "quoted", "read_i32", "validator_emitter", "frame_emitter",
                    "parse_guard", "project_offset", "project_read", "link_helper", "name_source",
                }
                validator_requests = [
                    (name, ("project-validator-projector", *argv[1:]), framed,
                     0 if name in validator_projectors else 1)
                    for name, argv, framed, _status in portable if name in PARENT_RUST_SHA256 and name != "row_projector"
                ]
                assert len(validator_requests) == len(PARENT_RUST_SHA256) - 1
                for level, initial in prepared.items():
                    legacy = run_cases(initial["seed"], validator_requests)
                    assert legacy == {
                        name: initial["source_modules"][name] if name in validator_projectors else b""
                        for name in PARENT_RUST_SHA256 if name != "row_projector"
                    }
                    receipt["levels"][f"O{level}"]["validator_projector_compatibility"] = {
                        name: {"argv": argv, "stdin_sha256": digest(framed), "status": status,
                               "stdout_sha256": digest(legacy[name])}
                        for name, argv, framed, status in validator_requests
                    }
                receipt["prior_projector_outputs"] = {
                    "commit": PARENT_PROJECTOR_COMMIT, "rust_sha256": PARENT_PROJECTOR_RUST_SHA256,
                }
                receipt["reader_snapshot"] = reader_snapshot["snapshot_id"]
                receipt["rustc_version"] = subprocess.check_output(
                    [os.environ.get("RUSTC", "rustc"), "--version"], text=True,
                ).strip()
        finally:
            shutdown_suite_daemons()
        measure(work, prepared, entry_requests, requests, receipt, authenticated, carrier)
    if args.receipt is not None:
        args.receipt.write_text(json.dumps(receipt, indent=2, sort_keys=True) + "\n")
    print("bootstrap_scalar_net_projection_e2e: passed")


if __name__ == "__main__":
    main()
