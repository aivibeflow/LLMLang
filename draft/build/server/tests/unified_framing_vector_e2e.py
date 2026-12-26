"""Restore two shipped framing callers with their exact generic vector providers."""

import argparse
import json
import os
import re
from pathlib import Path
import subprocess
import struct
from tempfile import TemporaryDirectory

from bootstrap_length_reference import header_hash
from bootstrap_order_reference import comparator_hash
from bootstrap_spg_framing_e2e import MAX_COMPRESSED, MAX_RAW, frames, historical_package
from mcp_e2e import DRAFT, local
from stage0_kernel_e2e import emit, prepare_bundle
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from unified_shared_byte_order_e2e import (
    COMPARE, FRAMING_CATALOG, FRAMING_MAIN, SEARCH, STATUS_UPDATE, probe_native, search_hash,
)
from unified_size_spelling_e2e import apply, binding, digest, public_function
from unified_stdlib_byte_sequence_e2e import BUILD, STDLIB_0942, clean_git_package, fixture, operations
from unified_stdlib_vector_e2e import CLONE, CLONE_RULE, CONTRACT, ORIGINAL, clone_operations, run_native_witness


FRAMING = "bootstrap_spg_framing"
PATH = "987d54e8780cd92bda863e5242f2c2f41a9ceb6a8b067a516002976794a8dc0c"
CONTENT = "2746b7f7ab91c46b0a6514a5f98111844ca5bfc2fe04259bfdbf20932e7291bc"
HEADER = "29f94a3a42a2441fc0587a5fc365f719cf00c968b373dfb19b6a7ac832d636e3"
DIGEST = "78367bcb07de8607bcadef57bb8f639ed3b250b47852aac2d0dffc3ccf9d8ee0"
HEX_DIGEST = "6a0fa31ef87dc43af8c98282f5bf61cbc9839223319c4bca5f3251a914a989b7"
CHECK_DIGEST = "1d23ce4385dd38b417f0e9eafba160795775a5b08b5d83d806a765d562a63ba7"
SHA = "b137446b62f21a9bb3cc3685db4ca68ac279238d0839abf611e5cf5e8ec929e9"
TRAP = "39c2bac38cc6a404e0448efeb1113004c3089fd70c1ea3a3e3e82f9fae774324"
RENDERER = "bcf4453a3eca6a08e1cc5c336988377bc51d65a74c604afac9c72e1bb15a6ae3"
PLAIN = {"op": "put_contract", "id": "plain", "rules": []}


def rows(package, table):
    return json.loads((historical_package(package) / f"{table}.json").read_bytes())


def source(package, pin):
    original, = (row for row in rows(package, "functions") if row["implHash"] == pin)
    signature, = (row["functionSignatureContent"] for row in rows(package, "function_signatures")
                  if row["functionSignatureHash"] == original["functionSignatureHash"])
    return original, signature, original["canonicalBody"]


def raw(client, package):
    return client.call("inspect_spg", {"package_name": package, "mode": "raw"})["tables"]["functions"]


def selected_trap(client):
    """Read the ordinary trap binding from the selected builtin publication."""
    tables = client.call("inspect_spg", {"package_name": "builtin", "mode": "raw"})["tables"]
    interface, = (pin for pin, row in tables["interfaces"].items() if row["name"] == "builtin.trap")
    pin, = (row["implHash"] for row in tables["bindings"].values()
            if row["interfaceHash"] == interface and not row["arch"] and not row["os"])
    return pin, tables["functions"][pin]


def vector_sources():
    """Recover the two original generic providers and their contract predicates."""
    return (
        ("to_vec", *fixture("to_vec", CLONE), CLONE_RULE),
        ("extend_from_slice", *fixture("extend_from_slice", ORIGINAL), CONTRACT),
    )


def author_providers(client, *, builtin=None, stdlib_workspace=None):
    original, signature, body = source("builtin", TRAP)
    if builtin is None:
        builtin_workspace = apply(client, create(client, "builtin"), "shipped-trap", [
            PLAIN, *public_function("builtin", "trap", signature, body),
        ])
        builtin = publish(client, builtin_workspace)
    _, trap_record = selected_trap(client)
    for field in ("functionSignatureHash", "providedContractHash"):
        assert trap_record[field] == original[field], trap_record

    specs = vector_sources()
    (_, _, clone_signature, clone_body, _), (_, _, append_signature, append_body, _) = specs
    workspace = apply(client, stdlib_workspace or create(client, "stdlib"), "exact-trap-requirement", [
        {"op": "put_import", "library": "builtin", "type": "native_package", "version": builtin["version_hash"]},
        PLAIN, {"op": "put_interface", "id": "trap", "name": "builtin.trap",
                "signature": signature, "public_contract": local("plain")},
    ])
    staged = apply(client, workspace, "shipped-vectors", [
        *clone_operations(clone_signature, clone_body),
        *operations("extend_from_slice", append_signature, append_body, CONTRACT),
    ])
    checks = verify(client, staged)["report"]["report"]["sequence_checks"]
    assert len(checks) == 4 and {check["kind"] for check in checks} == {"body_conformance", "public_refinement"}
    stdlib = publish(client, staged)
    stored = raw(client, "stdlib")
    for name, original, _, body, _ in specs:
        row = stored[staged["identities"][name]]
        assert row["canonicalBody"] == body and row["canonicalTextVersion"] == 1, row
        for field in ("functionSignatureHash", "providedContractHash"):
            assert row[field] == original[field], row
    return builtin, stdlib, specs, staged["identities"]


def function(name, signature, body):
    operations = public_function(FRAMING, name, signature, body)
    for operation in (operations[0], operations[2]):
        operation.update(arch="x86_64", os="linux")
    return operations


def expected_ast(refs, operands):
    def call(index, args):
        parameters = ["Sequence<U8>"] if index == 0 else ["&mut Vector<U8>", "Sequence<U8>"]
        roles = ["shared"] if index == 0 else ["exclusive", "shared"]
        return {"kind": "package_call", "reference": refs[index], "signature": {
            "type_arguments": ["u8"], "parameters": parameters, "argument_roles": roles,
            "result": "Vector<U8>" if index == 0 else "Unit",
        }, "arguments": args}

    def value(operand):
        if isinstance(operand, int):
            return binding(operand)
        return {"kind": "byte_string", "length": len(operand), "bytes": list(operand)}

    statements = [{"kind": "let", "id": 2, "ty": "Vector<U8>", "initializer": call(0, [value(operands[0])])}]
    for operand in operands[1:]:
        statements.append({"kind": "discard", "value": call(1, [binding(2), value(operand)])})
    statements.append({"kind": "return", "value": binding(2)})
    return {"encoding_version": 1, "body": {
        "parameters": ["Sequence<U8>"] * 2, "result": "Vector<U8>", "statements": statements,
    }}


def check_framing_graph():
    functions = {row["implHash"]: row["canonicalBody"] for row in rows(FRAMING, "functions")}
    direct_io = {pin for pin, body in functions.items() if re.search(r"stdlib\s*::\s*io\s*::", body)}
    edges = {}
    for row in rows(FRAMING, "verification_obligations"):
        if "calleeImplHash" in row:
            edges.setdefault(row["callerImplHash"], set()).add(row["calleeImplHash"])
    assert {FRAMING_CATALOG, PATH} <= edges[FRAMING_MAIN]
    assert {HEADER, PATH, CONTENT, DIGEST, SEARCH, STATUS_UPDATE} <= edges[FRAMING_CATALOG]
    assert edges[SEARCH] == {COMPARE}
    assert edges[DIGEST] == {CONTENT, HEX_DIGEST}
    assert edges[HEX_DIGEST] == {CHECK_DIGEST}
    assert edges[CHECK_DIGEST] == {SHA}
    assert HEADER not in edges
    reached = set()
    pending = [FRAMING_MAIN]
    while pending:
        caller = pending.pop()
        if caller in reached:
            continue
        reached.add(caller)
        pending.extend(edges.get(caller, ()))
    assert reached & functions.keys() == functions.keys()
    assert len(reached) == 63 and len(direct_io) == 3
    for caller in sorted(reached & edges.keys()):
        print(f"{caller}: {', '.join(sorted(edges[caller]))}", flush=True)
    print("Direct I/O:", ", ".join(sorted(direct_io)), flush=True)


def try_digest_closure(client, project):
    # Staging resolves local names in dependency order. The old caller
    # contains a literal historical pin which is absent from this package.
    changes = [PLAIN]
    _, sha_signature, sha_body = source(FRAMING, SHA)
    first = apply(client, project, "exact-digest-leaf", [
        PLAIN, *function("digest_sha", sha_signature, sha_body),
    ], succeeds=False)
    for name, implementation in (
        ("digest_sha", SHA), ("digest_bytes", CHECK_DIGEST),
        ("digest_hex", HEX_DIGEST), ("digest_material", DIGEST),
    ):
        _, signature, body = source(FRAMING, implementation)
        changes.extend(function(name, signature, body))
    error = apply(client, project, "complete-pure-digest-closure", changes, succeeds=False)
    assert error["code"] in ("InvalidArguments", "ValidationFailed", "UnsupportedProfile"), error
    status = client.call("inspect_workspace", {"workspace_id": project["workspace_id"]})
    assert status["revision"] == project["revision"], status
    assert first == {"code": "ValidationFailed", "message": "unsupported checked byte program syntax"}, first
    assert error == {"code": "ValidationFailed", "message": "missing byte program implementation"}, error
    print(f"Historical Usize digest {SHA} and its stale caller pin both refused", flush=True)


def header_cases():
    def expected(blob):
        if len(blob) != 40:
            return 0
        compressed, raw = struct.unpack_from("<II", blob)
        if not 1 <= compressed <= MAX_COMPRESSED or not 1 <= raw <= MAX_RAW:
            return 0
        # The returned value stores the raw and compressed fields in exactly
        # these byte lanes. Compare all eight bytes of that value.
        return int.from_bytes(blob[:8], "little")

    cases = [record[:40] for name in ("functions.dump", "function_signatures.dump")
             for record in frames((historical_package(FRAMING) / name).read_bytes())]
    count = len(cases)
    assert count > 1
    standard = bytes(range(32))
    lengths = (0, 1, 0x1234, 0x10000, MAX_RAW, MAX_COMPRESSED, MAX_COMPRESSED + 1, 0xFFFFFFFF)
    cases.extend(struct.pack("<II", a, b) + standard for a in lengths for b in lengths)
    valid = struct.pack("<II", 0x1234, 0x56789) + standard
    cases.extend(valid[:length] for length in range(40))
    cases.append(valid + b"\x00")
    return [(case, expected(case)) for case in cases], count


def author_callers(client, provider, specs, pins, *, check_digest_boundary=True):
    project = create(client, FRAMING)
    slot = {"op": "put_import", "library": "stdlib", "type": "native_package", "version": provider["version_hash"]}
    missing = apply(client, project, "old-stdlib", [{**slot, "version": STDLIB_0942}], succeeds=False)
    assert missing["code"] == "MissingDependency", missing
    requirements = [slot]
    for name, _, signature, _, predicate in specs:
        requirements += [
            {"op": "put_contract", "id": name, "rules": [{"kind": "ensures", "predicate": predicate}]},
            {"op": "put_interface", "id": name + "_required", "name": f"stdlib.{name}",
             "signature": signature, "public_contract": local(name)},
        ]
    project = apply(client, project, "stdlib-exact-requirements", requirements)
    if check_digest_boundary:
        try_digest_closure(client, project)
    header, header_signature, header_body = source(FRAMING, HEADER)
    comparator, comparator_signature, comparator_body = source(FRAMING, COMPARE)
    search, search_signature, search_body = source(FRAMING, SEARCH)
    for label, candidate in (
        ("short-header-guard", header_body.replace("!= 40", "!= 7")),
        ("wrong-compressed-byte", header_body.replace("header[1]", "header[2]")),
        ("over-limit", header_body.replace("> 1052704", "> 1052705")),
    ):
        assert candidate != header_body
        error = apply(client, project, label, [PLAIN, *public_function(FRAMING, "header_fields", header_signature, candidate)],
                      succeeds=False)
        assert error["code"] in ("InvalidArguments", "ValidationFailed"), error
    original, signature, path = source(FRAMING, PATH)
    content, content_signature, material = source(FRAMING, CONTENT)
    for label, candidate in (
        ("wrong-element", path.replace("Vec<u8>", "Vec<u16>")),
        ("exclusive-source", path.replace("path, suffix", "path, &mut suffix[..]")),
        ("append-owner-alias", path.replace("path, suffix", "path, path")),
        ("wrong-return", path.replace("    path\n", "    suffix\n")),
    ):
        assert candidate != path
        error = apply(client, project, label, [PLAIN, *function("path_material", signature, candidate)], succeeds=False)
        assert error["code"] in ("InvalidArguments", "ValidationFailed"), error
    staged = apply(client, project, "shipped-framing-bodies", [
        PLAIN,
        *function("path_material", signature, path),
        *function("content_material", content_signature, material),
        *public_function(FRAMING, "header_fields", header_signature, header_body),
        *public_function(FRAMING, "compare", comparator_signature, comparator_body.replace(": Usize", ": USize")),
    ])
    initial = staged["identities"]
    comparator_pin = initial["compare"]
    search_body = search_body.replace(": Usize", ": USize")
    wrong = apply(client, staged, "historical-comparator", [PLAIN, *public_function(FRAMING, "find", search_signature, search_body)],
                  succeeds=False)
    assert wrong["code"] in ("InvalidArguments", "ValidationFailed"), wrong
    staged = apply(client, staged, "stock-search-exact-comparator", [
        PLAIN, *public_function(FRAMING, "find", search_signature, search_body.replace(COMPARE, comparator_pin)),
    ])
    implemented = {**initial, **staged["identities"]}
    checks = verify(client, staged)["dependency_upgrade"]["checks"]
    relevant = [check for check in checks if check["caller_impl_hash"] in {
        implemented["path_material"], implemented["content_material"],
    }]
    assert len(relevant) == 7, relevant
    for check in relevant:
        assert check["impl_hash"] == pins[check["qualified_interface"].split(".")[1]], check
        assert check["refinement_proof"] == "identical_sequence_contract", check
        proofs = check["implementation_proof"]["checks"]
        assert len(proofs) == 2 and {proof["kind"] for proof in proofs} == {
            "body_conformance", "public_refinement",
        }, check
        assert all(proof["status"] == "VERIFIED" and proof["implementation_hash"] == check["impl_hash"]
                   for proof in proofs), check
    published = publish(client, staged)
    stored = raw(client, FRAMING)
    expected = {}
    for name, original, local_name, operands in (
        ("path_material", original, "path", [0, 1]),
        ("content_material", content, "material", [b'llmlang-spg-content/v1\0{"content":', 1, b',"key":"', 0, b'"}']),
    ):
        pin = implemented[name]
        row = stored[pin]
        refs = row["packageReferences"]
        assert [ref["qualified_interface"] for ref in refs] == ["stdlib.to_vec", "stdlib.extend_from_slice"]
        assert row["canonicalTextVersion"] == 1 and f"let mut {local_name}: Vec<u8>" in row["canonicalBody"]
        for field in ("functionSignatureHash", "providedContractHash"):
            assert row[field] == original[field], row
        ast = expected_ast(refs, operands)
        assert row["semanticBody"] == ast, row
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", ast)
        expected[pin] = row
    for name, original, body_hash in (
        ("header_fields", header, header_hash()), ("compare", comparator, comparator_hash()),
        ("find", search, search_hash(comparator_pin)),
    ):
        pin = implemented[name]
        row = stored[pin]
        assert row["canonicalTextVersion"] == 1 and row["bodyHash"] == body_hash, row
        assert row["providedContractHash"] == original["providedContractHash"], row
        if name == "header_fields":
            assert row["functionSignatureHash"] == original["functionSignatureHash"], row
            assert all(name in row["canonicalBody"] for name in ("header", "compressed", "raw")), row
        expected[pin] = row
    return published, expected


def renderer_choice_ast(reference, then_bytes, else_bytes):
    """Build an independent AST oracle for the shared conditional and clone."""
    temporary = 2**31
    def arm(value):
        return [{"kind": "temp_let", "id": temporary, "ty": "Sequence<U8>", "initializer": {
            "kind": "byte_string", "bytes": list(value), "length": len(value),
        }}]
    return {"encoding_version": 1, "body": {
        "parameters": ["bool"], "result": "Vector<U8>", "statements": [
            {"kind": "if", "condition": binding(0),
             "then_branch": arm(then_bytes), "else_branch": arm(else_bytes)},
            {"kind": "let", "id": 1, "ty": "Sequence<U8>", "initializer": binding(temporary)},
            {"kind": "return", "value": {
                "kind": "package_call", "reference": reference,
                "signature": {"type_arguments": ["u8"], "parameters": ["Sequence<U8>"],
                              "argument_roles": ["shared"], "result": "Vector<U8>"},
                "arguments": [binding(1)],
            }},
        ],
    }}


def exercise_renderer_choice(server, work):
    """Author and restore renderer byte-view choices with their exact clone."""
    compiler = "bootstrap_rust_compiller"
    _, _, body = source(compiler, RENDERER)
    choices = {}
    for name, then_bytes, else_bytes in (
        ("indentation", b"        ", b"    "),
        ("inner", b"            ", b"        "),
    ):
        line, = (line.strip() for line in body.splitlines() if line.strip().startswith(f"let {name} = "))
        choices[name] = (f"{{ {line} stdlib::to_vec({name}) }}", then_bytes, else_bytes)
    choices["binary"] = (
        r'{ let view = if in_block { &b"\x00\xff"[..] } else { &b""[..] }; stdlib::to_vec(view) }',
        bytes([0, 255]), b"",
    )
    signature = "(in_block: Bool) -> ByteVec"
    target = {**BUILD, "package_name": compiler}
    def operations_for(name, text):
        operations = public_function(compiler, name, signature, text)
        for operation in (operations[0], operations[2]):
            operation.update(arch="x86_64", os="linux")
        return operations

    with session(server, work / "author", "file") as client:
        builtin, provider, specs, pins = author_providers(client)
        _, _, clone_signature, _, predicate = specs[0]
        workspace = apply(client, create(client, compiler), "renderer-clone-import", [
            {"op": "put_import", "library": "stdlib", "type": "native_package", "version": provider["version_hash"]},
            PLAIN,
        ])
        text, _, _ = choices["indentation"]
        apply(client, workspace, "missing-clone-requirement", [
            PLAIN, *operations_for("wrong", text),
        ], succeeds=False)
        workspace = apply(client, workspace, "renderer-clone-requirement", [
            {"op": "put_contract", "id": "clone", "rules": [{"kind": "ensures", "predicate": predicate}]},
            {"op": "put_interface", "id": "clone_required", "name": "stdlib.to_vec",
             "signature": clone_signature, "public_contract": local("clone")},
        ])
        for label, wrong in (
            ("mutable-view", text.replace('&b"', '&mut b"', 1)),
            ("partial-view", text.replace("[..]", "[0..1]", 1)),
            ("changed-condition", text.replace("if in_block", "if !in_block")),
            ("changed-provider", text.replace("stdlib::to_vec", "stdlib::extend_from_slice")),
        ):
            assert text != wrong
            error = apply(client, workspace, label, [PLAIN, *operations_for("wrong", wrong)], succeeds=False)
            assert error["code"] in ("InvalidArguments", "ValidationFailed"), error
        wrong_target, *_ = public_function(compiler, "wrong", signature, text)
        error = apply(client, workspace, "missing-linux-target", [PLAIN, wrong_target], succeeds=False)
        assert "Linux x86-64 scope" in error["message"], error
        unsupported_contract = operations_for("wrong", text)[0]
        unsupported_contract["provided_contract"] = local("unexpected")
        apply(client, workspace, "unverified-choice-contract", [
            {"op": "put_contract", "id": "unexpected", "rules": [{"kind": "ensures", "predicate": False}]},
            unsupported_contract,
        ], succeeds=False)
        staged = apply(client, workspace, "renderer-choices", [
            PLAIN, *(operation for name, (text, _, _) in choices.items() for operation in operations_for(name, text)),
        ])
        identities = {name: staged["identities"][name] for name in choices}
        checks = verify(client, staged)["dependency_upgrade"]["checks"]
        relevant = [check for check in checks if check["caller_impl_hash"] in identities.values()]
        assert {check["caller_impl_hash"] for check in relevant} == set(identities.values()), relevant
        for check in relevant:
            assert check["qualified_interface"] == "stdlib.to_vec" and check["impl_hash"] == pins["to_vec"], check
            assert check["refinement_proof"] == "identical_sequence_contract", check
            proofs = check["implementation_proof"]["checks"]
            assert {proof["kind"] for proof in proofs} == {"body_conformance", "public_refinement"}, check
            assert all(proof["status"] == "VERIFIED" and proof["implementation_hash"] == pins["to_vec"]
                       for proof in proofs), check
        published = publish(client, staged)
        stored = raw(client, compiler)
        for name, (_, then_bytes, else_bytes) in choices.items():
            row = stored[identities[name]]
            reference, = row["packageReferences"]
            assert reference["qualified_interface"] == "stdlib.to_vec", row
            assert row["canonicalTextVersion"] == 1 and "if in_block" in row["canonicalBody"], row
            ast = renderer_choice_ast(reference, then_bytes, else_bytes)
            assert row["semanticBody"] == ast, row
            assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", ast), row
        inputs = {level: client.call("build_package", {**target, "optimize": bool(level),
                 "expected_version_hash": published["version_hash"]})["build_inputs"] for level in (0, 3)}
    packages = [(package, clean_git_package(work / package["package_name"], package))
                for package in (builtin, provider, published)]
    for backend in ("file", "sqlite"):
        with session(server, work / f"choice-cold-{backend}", backend) as client:
            assert client.call("inspect_spg", {})["packages"] == []
            absent = client.call("import_package", {"path": str(packages[-1][1])}, succeeds=False)
            assert absent["code"] == "MissingDependency", absent
            for package, path in packages:
                restored = client.call("import_package", {"path": str(path)})
                assert all(restored[key] == package[key] for key in ("version_hash", "imports")), restored
            assert raw(client, compiler) == stored
            for level, receipt in inputs.items():
                built = client.call("build_package", {**target, "optimize": bool(level),
                                    "expected_build_inputs": receipt})
                assert built["build_inputs"] == receipt
                checks = []
                for name, (_, then_bytes, else_bytes) in choices.items():
                    symbol = built["exports"][f"{compiler}.{name}"]
                    for condition, expected in (("true", then_bytes), ("false", else_bytes)):
                        checks.append(f"""
    let mut first = llmlang_native::{symbol}({condition}).unwrap();
    assert_eq!(first.as_slice(), &{list(expected)});
    first.fill(47);
    first.push(47);
    assert_eq!(llmlang_native::{symbol}({condition}).unwrap().as_slice(), &{list(expected)});
    assert_eq!(first, vec![47; {len(expected) + 1}]);
""")
                run_native_witness(work, built, level, f"{backend}_renderer_choices",
                                   "fn main() {" + "".join(checks) + "}")
                print(f"{backend} O{level}: 6 renderer choices and 6 independent owned replays", flush=True)
    print("Renderer choices publication", published["version_hash"], "clone", pins["to_vec"])


def historical_sources(stage0, work, *, record_pins=None, wrappers=""):
    bundle = work / "bundle"
    index = prepare_bundle(bundle, historical_package(FRAMING))
    entry = next(row for row in rows(FRAMING, "interfaces") if row["name"] == f"{FRAMING}.main")
    pin, = (row["implHash"] for row in rows(FRAMING, "bindings") if row["interfaceHash"] == entry["interfaceHash"])
    selection = work / "selection.json"
    selection.write_text(json.dumps({"entry_point": entry["name"], "bindings": [{
        "interface": entry["name"], "implementation": pin, "required_contract": entry["publicContractHash"],
    }]}))
    generated = emit(stage0, bundle, index, "--binding-selection", selection)
    assert generated.returncode == 0, generated.stderr.decode()
    path = work / "archive.rs"
    if record_pins:
        for key, name, arguments, operands in (
            ("b287", "constant", "a: &[u8], b: &[u8], c: bool", "a,b,c"),
            ("b8c5", "rule", "a: &[u8]", "a"),
            ("dcba", "structure", "a: &[u8], b: bool", "a,b"),
            ("fec6", "declaration", "a: &[u8], b: &[u8]", "a,b"),
        ):
            wrappers += f"pub fn {name}({arguments})->Vec<u8>{{llmlang_source_{record_pins[key]}({operands})}}\n"
    path.write_bytes(generated.stdout + wrappers.encode() + f"""
pub fn header_fields(input: &[u8]) -> u64 {{ llmlang_source_{HEADER}(input) }}
pub fn path_material(a: &[u8], b: &[u8]) -> Vec<u8> {{ llmlang_source_{PATH}(a, b) }}
pub fn content_material(a: &[u8], b: &[u8]) -> Vec<u8> {{ llmlang_source_{CONTENT}(a, b) }}
""".encode())
    artifacts = {}
    for level in ((0,) if wrappers else (0, 3)):
        library = work / f"libllmlang_archived_o{level}.rlib"
        compiled = subprocess.run([
            os.environ.get("RUSTC", "rustc"), "--edition=2021", "--crate-name", "llmlang_archived",
            "--crate-type", "rlib", "-C", f"opt-level={level}", str(path), "-o", str(library),
        ], capture_output=True, timeout=90)
        assert compiled.returncode == 0, compiled.stderr.decode()
        artifacts[level] = library
    return artifacts


def exercise(server, stage0, work):
    check_framing_graph()
    cases, archived_frames = header_cases()
    case_table = ",\n".join(f"(&{list(data)}, {expected}u64)" for data, expected in cases)
    compiler = DRAFT / "packages" / "bootstrap_rust_compiller" / "function_signatures.json"
    catalog = "".join(sorted({row["functionSignatureHash"] for row in json.loads(compiler.read_bytes())}))
    historical = historical_sources(stage0, work)
    target = {**BUILD, "package_name": FRAMING}
    with session(server, work / "author", "file") as client:
        trap, stdlib, specs, pins = author_providers(client)
        framing, expected = author_callers(client, stdlib, specs, pins)
        inputs = {level: client.call("build_package", {**target, "optimize": bool(level),
                 "expected_version_hash": framing["version_hash"]})["build_inputs"] for level in (0, 3)}
    packages = [(package, clean_git_package(work / package["package_name"], package))
                for package in (trap, stdlib, framing)]
    for backend in ("file", "sqlite"):
        with session(server, work / f"cold-{backend}", backend) as client:
            assert client.call("inspect_spg", {})["packages"] == []
            absent = client.call("import_package", {"path": str(packages[-1][1])}, succeeds=False)
            assert absent["code"] == "MissingDependency", absent
            for package, path in packages:
                restored = client.call("import_package", {"path": str(path)})
                assert restored["version_hash"] == package["version_hash"]
            assert raw(client, FRAMING) == expected
            for level, receipt in inputs.items():
                built = client.call("build_package", {**target, "optimize": bool(level), "expected_build_inputs": receipt})
                assert built["build_inputs"] == receipt
                path, content = (built["exports"][f"{FRAMING}.{name}_material"] for name in ("path", "content"))
                header = built["exports"][f"{FRAMING}.header_fields"]
                probe_native(work, built, level, f"{backend}-framing-search", catalog)
                run_native_witness(work, built, level, "framing-vector-concat", f"""
extern crate llmlang_historical as archived;
fn main() {{
    let frames: &[(&[u8], u64)] = &[{case_table}];
    for (input, expected) in frames {{
        assert_eq!(archived::header_fields(input), *expected);
        assert_eq!(llmlang_native::{header}(input).unwrap(), *expected);
    }}
    for byte in 0..=255u8 {{
        let data = [byte, 0, 255u8.wrapping_sub(byte), b'"', 0x5c];
        for (first, second) in [(&data[..], &data[..0]), (&data[..0], &data[..]),
                                (&data[..2], &data[2..]), (&data[..0], &data[..0])] {{
            let path = [first, second].concat();
            let content = [b"llmlang-spg-content/v1\\0{{\\"content\\":".as_slice(),
                            second, b",\\"key\\":\\"", first, b"\\"}}"].concat();
            assert_eq!(archived::path_material(first, second), path);
            assert_eq!(archived::content_material(first, second), content);
            assert_eq!(llmlang_native::{path}(first, second).unwrap(), path);
            assert_eq!(llmlang_native::{content}(first, second).unwrap(), content);
        }}
    }}
}}
""", historical=historical[level])
                print(f"{backend} O{level}: {len(cases)} header cases ({archived_frames} shipped frames), "
                      "1024 independent cases per vector caller and the exact search closure", flush=True)
    for pin, row in expected.items():
        print(f"{pin} BodyHash {row['bodyHash']}")
    print("Framing publication", framing["version_hash"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("stage0", type=Path, nargs="?")
    parser.add_argument("--renderer-choice-only", action="store_true")
    args = parser.parse_args()
    if not args.renderer_choice_only and args.stage0 is None:
        parser.error("stage0 is required for the historical framing replay")
    with TemporaryDirectory(prefix="llmlang-framing-vector-") as directory:
        if args.renderer_choice_only:
            exercise_renderer_choice(args.server.resolve(strict=True), Path(directory))
        else:
            exercise(args.server.resolve(strict=True), args.stage0.resolve(strict=True), Path(directory))
