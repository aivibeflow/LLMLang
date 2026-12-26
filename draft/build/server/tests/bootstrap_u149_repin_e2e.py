"""Compare the bootstrap provider pins and exercise the source spelling gate."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile

from bootstrap_scalar_own_validator_e2e import observe_functions
from bootstrap_scalar_recursive_emitter_e2e import pins
from bootstrap_scalar_recursive_validator_e2e import VALIDATOR_PROJECTORS
from bootstrap_spg_framing_e2e import historical_package, make_byte_observer
from bootstrap_u149_projector_gate_e2e import (
    COMPILER, ENTRY, PACKAGES, STDLIB_ARCHIVE, TARGET, function_hash, invoke, obsolete_pin_closure,
)
from mcp_e2e import local, scope
from stage0_kernel_e2e import emit, link_kernel, prepare_bundle, reject
from unified_duplicates_e2e import session
from unified_stdlib_byte_sequence_e2e import clean_git_package


ARCHIVE_GIT = "c8298b23db9e15d996271d31e2bd8bbd71ef6526"


def archived_stdlib(table):
    path = f"draft/packages/stdlib/{table}.json"
    return json.loads(subprocess.check_output(
        ["git", "show", f"{ARCHIVE_GIT}:{path}"], cwd=PACKAGES.parent.parent,
    ))


def selected_interface(tables, name):
    interface, = (row for row in tables["interfaces"] if row["name"] == name)
    binding, = (row for row in tables["bindings"] if row["interfaceHash"] == interface["interfaceHash"])
    version, = (row for row in tables["versions"] if row["versionHash"] == binding["versionHash"])
    function, = (row for row in tables["functions"] if row["implHash"] == binding["implHash"])
    signature, = (row for row in tables["function_signatures"]
                  if row["functionSignatureHash"] == function["functionSignatureHash"])
    contracts = {interface["publicContractHash"], function["providedContractHash"]}
    return version, {
        "interface": interface, "binding_scope": [binding["arch"], binding["os"]],
        "function": function, "signature": signature,
        "contracts": {row["contractHash"]: row for row in tables["contracts"] if row["contractHash"] in contracts},
        "rules": {row["ruleHash"]: row for row in tables["contract_rules"] if row["contractHash"] in contracts},
    }


def compare_stdlib(client, imported, compiler, carriers):
    current = client.call("inspect_spg", {"snapshot_id": imported["snapshot_id"], "mode": "raw"})
    old_package = archived_stdlib("package")
    assert old_package["snapshot_id"] == STDLIB_ARCHIVE
    assert old_package["selection"]["version"] == "0.9.41"
    assert imported["version"] == "0.9.42"
    assert archived_stdlib("manifest")["dependencies"]["builtin"] == current["manifest"]["dependencies"]["builtin"]
    assert compiler["manifest"]["dependencies"]["stdlib"] == imported["version"]

    tables = ("interfaces", "bindings", "versions", "functions", "function_signatures", "contracts", "contract_rules")
    before = {table: archived_stdlib(table) for table in tables}
    after = {table: list(current["tables"][table].values()) for table in tables}
    names_by_interface = {row["interfaceHash"]: row["name"] for row in before["interfaces"]}
    names_by_impl = {row["implHash"]: names_by_interface[row["interfaceHash"]] for row in before["bindings"]}
    calls = [row for row in compiler["tables"]["verification_obligations"].values()
             if row["callerImplHash"] in carriers and row.get("calleeImplHash") in names_by_impl]
    assert len(calls) == 9 and {row["callerImplHash"] for row in calls} == set(carriers)
    names = {names_by_impl[row["calleeImplHash"]] for row in calls}
    assert names == {"stdlib.to_vec", "stdlib.extend_from_slice"}
    selected = {}
    for name in sorted(names):
        old_version, old = selected_interface(before, name)
        new_version, new = selected_interface(after, name)
        assert old_version["version"] == "0.9.41" and new_version["version"] == "0.9.42"
        assert old_version["versionHash"] != new_version["versionHash"]
        for field, original in old.items():
            assert new[field] == original, (name, field, original, new[field])
        assert new["binding_scope"] == ["", ""] and (new["function"]["arch"], new["function"]["os"]) == ("", "")
        selected[name] = new
    for row in calls:
        assert row["kind"] == "call_compatibility"
        callee = selected[names_by_impl[row["calleeImplHash"]]]
        assert row["callerRequiredContractHash"] == callee["interface"]["publicContractHash"]
    return {"selected": {name: record["function"]["implHash"] for name, record in selected.items()},
            "call_compatibility_obligations": len(calls)}


def apply(client, workspace, key, operations, *, succeeds=True):
    return client.call("apply_change_set", {
        **scope(workspace), "idempotency_key": key, "operations": operations,
    }, succeeds=succeeds)


def check_authoring(client, imports, graph):
    compiler = imports[COMPILER]
    implementation = VALIDATOR_PROJECTORS["row_projector"]
    row = graph["tables"]["functions"][implementation]
    signature = graph["tables"]["function_signatures"][row["functionSignatureHash"]]["functionSignatureContent"]
    body = row["canonicalBody"]
    declaration = {"op": "put_function", "id": "projector", "signature": signature,
                   "canonical_body": body, "arch": row["arch"], "os": row["os"],
                   "provided_contract": row["providedContractHash"]}
    historical = client.call("open_workspace", {"snapshot_id": compiler["snapshot_id"]})
    replay = apply(client, historical, "exact-projector", [declaration])
    assert replay["identities"]["projector"] == implementation
    links = body.replace(STDLIB_ARCHIVE, imports["stdlib"]["snapshot_id"])
    assert links != body and len(links) == len(body)
    metadata = apply(client, replay, "current-links", [{**declaration, "canonical_body": links}])
    assert metadata["identities"]["projector"] != implementation

    changed = links.replace("0 as Usize", "0 as USize", 1)
    assert links != changed and len(links) == len(changed)
    proposal = {**declaration, "canonical_body": changed}
    error = apply(client, metadata, "current-size-cast", [proposal], succeeds=False)
    assert error == {"code": "InvalidArguments", "message": "type is outside the LLMLang native source fragment"}
    assert client.call("inspect_workspace", {"workspace_id": metadata["workspace_id"]})["revision"] == metadata["revision"]

    unified = client.call("create_package", {"name": "u149_bootstrap_repin", "unified": True,
                                            "language_version": graph["manifest"]["language_version"]})
    plain = {"op": "put_contract", "id": "plain", "rules": []}
    unified_error = apply(client, unified, "current-projector-signature", [
        plain, {**proposal, "provided_contract": local("plain")},
    ], succeeds=False)
    assert unified_error == {"code": "InvalidArguments", "message": "the unified profile does not admit the ByteVec type"}
    assert client.call("inspect_workspace", {"workspace_id": unified["workspace_id"]})["revision"] == unified["revision"]

    byte_view_signature = "(input: ByteSlice, start: Usize, token: ByteSlice) -> Usize"
    signature_id, = (key for key, candidate in graph["tables"]["function_signatures"].items()
                     if candidate["functionSignatureContent"] == byte_view_signature)
    view_row, = (candidate for candidate in graph["tables"]["functions"].values()
                 if candidate["functionSignatureHash"] == signature_id)
    view = apply(client, unified, "current-byte-view-signature", [plain, {
        **declaration, "id": "byte_view", "signature": byte_view_signature.replace("Usize", "USize"),
        "canonical_body": view_row["canonicalBody"], "provided_contract": local("plain"),
    }])
    assert view["identities"]["byte_view"] != view_row["implHash"]
    assert client.call("verify_workspace", scope(view))["report"]["ok"]
    return {"historical_projector": implementation,
            "projector_with_current_metadata": metadata["identities"]["projector"],
            "cast_refusal": error["message"], "unified_refusal": unified_error["message"],
            "active_byte_view": view["identities"]["byte_view"]}


def rehearse_metadata_closure(client, imports, graph, closure, *, cold=None, full_lowerer=False,
                             dispatch_closure=False):
    functions = graph["tables"]["functions"]
    signatures = graph["tables"]["function_signatures"]
    references = {key: {item for item in closure if item in functions[key]["canonicalBody"]}
                  for key in closure}
    replacements = {STDLIB_ARCHIVE: imports["stdlib"]["snapshot_id"]}
    workspace = client.call("open_workspace", {"snapshot_id": imports[COMPILER]["snapshot_id"]})
    remaining = set(closure)
    regenerated = {}
    bodies = {}
    lowerer = None
    helper = None
    links = (imports["builtin"]["snapshot_id"], imports["stdlib"]["snapshot_id"])
    if full_lowerer:
        from bootstrap_full_lowerer import LAUNCHER, LOWERER, SIGNATURE, LowererSelection

        assert LAUNCHER in closure and cold is not None
    while remaining:
        ready = sorted(key for key in remaining if not references[key] & remaining)
        assert ready, remaining
        operations = []
        for key in ready:
            row = functions[key]
            body = row["canonicalBody"]
            for source, target in replacements.items():
                body = body.replace(source, target)
            assert body != row["canonicalBody"] and STDLIB_ARCHIVE not in body
            assert all(item not in body for item in references[key])
            signature = signatures[row["functionSignatureHash"]]["functionSignatureContent"]
            if full_lowerer and key == LAUNCHER:
                lowerer = LowererSelection.current(functions[LOWERER], bodies[LOWERER],
                                                   regenerated[LOWERER], links)
                workspace = apply(client, workspace, "full-lowerer-helper", [{
                    "op": "put_function", "id": "full_lowerer", "signature": SIGNATURE,
                    "canonical_body": lowerer.authored_body(), "provided_contract": row["providedContractHash"],
                }])
                helper = workspace["identities"]["full_lowerer"]
                body = lowerer.entry_body(body, helper)
            bodies[key] = body
            operations.append({"op": "put_function", "id": key, "signature": signature,
                               "canonical_body": body, "provided_contract": row["providedContractHash"],
                               "arch": row["arch"], "os": row["os"]})
        workspace = apply(client, workspace, f"metadata-{len(regenerated)}", operations)
        for key in ready:
            regenerated[key] = replacements[key] = workspace["identities"][key]
            assert regenerated[key] != key
        remaining.difference_update(ready)

    version = "26" if full_lowerer else "25"
    operations = [{"op": "set_version", "version": version, "expected_version": imports[COMPILER]["version"]}]
    for binding in graph["tables"]["bindings"].values():
        key = binding["implHash"]
        if key in regenerated:
            operations.append({"op": "bind", "interface": binding["interfaceHash"],
                               "expected_implementation": key, "implementation": regenerated[key],
                               "arch": binding["arch"], "os": binding["os"]})
    assert len(operations) == 2, operations
    renderer = None
    if dispatch_closure:
        from bootstrap_dispatch import RENDER_INTERFACE, RENDER_SIGNATURE, renderer_body

        contract = functions[LAUNCHER]["providedContractHash"]
        operations.extend([
            {"op": "put_function", "id": "closure_renderer", "signature": RENDER_SIGNATURE,
             "canonical_body": renderer_body(), "provided_contract": contract, "arch": "x86_64", "os": "linux"},
            {"op": "put_interface", "id": "renderer_api", "name": RENDER_INTERFACE,
             "public_contract": contract},
            {"op": "bind", "interface": local("renderer_api"), "implementation": local("closure_renderer"),
             "expected_implementation": None, "arch": "x86_64", "os": "linux"},
        ])
    workspace = apply(client, workspace, "metadata-bindings", operations)
    if dispatch_closure:
        renderer = (RENDER_INTERFACE, contract, workspace["identities"]["closure_renderer"])
    assert client.call("verify_workspace", scope(workspace))["report"]["ok"]
    published = client.call("commit_workspace", scope(workspace))
    from bootstrap_scalar_recursive_emitter_e2e import PROJECTOR

    obligations = client.call("inspect_spg", {"snapshot_id": published["snapshot_id"],
                                              "mode": "raw"})["tables"]["verification_obligations"]
    if full_lowerer:
        calls = [row for row in obligations.values()
                 if row["callerImplHash"] == regenerated[LAUNCHER] and row.get("calleeImplHash") == helper]
        assert len(calls) == 1 and calls[0]["callerRequiredContractHash"] == functions[LAUNCHER]["providedContractHash"]
    field_end = functions[PROJECTOR["field_end"]]
    for caller in (ENTRY, VALIDATOR_PROJECTORS["row_projector"]):
        calls = [row for row in obligations.values()
                 if row["callerImplHash"] == regenerated[caller]
                 and row.get("calleeImplHash") == field_end["implHash"]]
        assert len(calls) == 1, calls
        assert calls[0]["callerRequiredContractHash"] == field_end["providedContractHash"]
    observer = make_byte_observer(client, imports["bootstrap_spg_framing"])
    original = pins(functions[VALIDATOR_PROJECTORS["row_projector"]])
    updated = (regenerated[original[0]], *original[1:])
    selections = {"projector": updated}
    if cold is not None:
        offset_row, = (row for row in functions.values()
                       if signatures[row["functionSignatureHash"]]["functionSignatureContent"] == "(index: I32) -> I32")
        selections["offset"] = pins(offset_row)
    if full_lowerer:
        assert lowerer is not None
        selections["full_lowerer"] = lowerer.pins[:3]
        selections["current_entry"] = (regenerated[LAUNCHER], *pins(functions[LAUNCHER])[1:])
    frames = observe_functions(observer, Path(published["package_path"]), selections)
    frame = frames["projector"]
    if cold is None:
        built = client.call("build_package", {"snapshot_id": published["snapshot_id"],
                                             "target": TARGET, "optimize": False})
        artifact = built["artifact"]
    else:
        stage0, work, level = cold
        artifact, seed_rust, seed_inputs = restore_compiler(
            stage0, work, level, published, regenerated, links, renderer,
        )
    rust = invoke(artifact, updated + links, frame, 0)
    assert re.search(rb"\bfn project_row\(", rust)
    invoke(artifact, updated + (links[0], STDLIB_ARCHIVE), frame, 1)
    invoke(artifact, original + links, frame, 1)
    result = {"historical_spelling_rehearsal": published["snapshot_id"], "implementations": regenerated,
              "field_end": field_end["implHash"]}
    if cold is not None:
        from bootstrap_scalar_call_projection_e2e import field_spans
        from bootstrap_spg_framing_e2e import field_bytes

        spans = field_spans(frame)
        first, source, *_ = spans
        reordered = frame[first.stop:source.stop] + frame[:first.stop] + frame[source.stop:]
        values = [frame[span] for span in spans]
        assert values[4:6] == [b"", b""]
        wrong_platform = field_bytes([*values[:4], b"x86_64", b"linux", *values[6:]])
        for changed in (frame[:-1], b"\xff\xff\xff\xff" + frame[4:], reordered, wrong_platform, frame + b"\x00"):
            invoke(artifact, updated + links, changed, 1)
        offset_rust = execute_projector(artifact, work, level, selections["offset"], frames["offset"])
        if full_lowerer:
            result["full_lowerer"] = lowerer.execute(
                artifact, seed_rust, frames["full_lowerer"], (selections["current_entry"], frames["current_entry"]),
                (updated, frame, rust),
                work=work / "self-lowered", level=level,
            )
        if dispatch_closure:
            from bootstrap_dispatch import rebuild

            result["dispatch_closure"] = rebuild(
                work, level, artifact, seed_rust, observer, links,
                lowerer.implementation, updated[0],
            )
        proof_runs = json.loads((Path(published["package_path"]) / "verification_runs.json").read_bytes())
        subjects = sorted((row["obligationHash"], row["toolchainDigest"], row["status"]) for row in proof_runs)
        obligations = sorted((row["obligationHash"], row["status"]) for row in proof_runs)
        result.update(stage0_inputs=seed_inputs,
                      stage1_rust_sha256=hashlib.sha256(seed_rust).hexdigest(),
                      projector_rust_sha256=hashlib.sha256(rust).hexdigest(),
                      offset_rust_sha256=hashlib.sha256(offset_rust).hexdigest(),
                      proof_subjects_sha256=hashlib.sha256(json.dumps(subjects).encode()).hexdigest(),
                      proof_obligations_sha256=hashlib.sha256(json.dumps(obligations).encode()).hexdigest(),
                      proof_obligations=len(obligations))
    return result


def execute_projector(artifact, work, level, offset_pins, frame):
    from bootstrap_scalar_call_projection_e2e import field_spans
    from bootstrap_scalar_own_frame_loop_e2e import emit as project
    from bootstrap_spg_framing_e2e import field_bytes

    rust = project(artifact, "project-helper", offset_pins, frame)
    fields = [frame[span] for span in field_spans(frame)]
    assert fields[4:6] == [b"", b""]
    for changed in (frame[:-1], field_bytes([*fields[:4], b"x86_64", b"linux", *fields[6:]])):
        project(artifact, "project-helper", offset_pins, changed, status=1)
    implementation, contract, _signature = offset_pins
    symbol = f"pinned_{implementation}_{contract}"
    runner = rust + f"""
fn main() {{
    for index in (-2..=257).chain([i32::MIN, i32::MAX]) {{
        let expected = if (0..=255).contains(&index) {{ 4 + 5 * index }} else {{ -1 }};
        assert_eq!({symbol}(index), Some(expected));
    }}
}}
""".encode()
    test = work / "offset"
    test.mkdir()
    subprocess.run([link_kernel(test, runner, level=level)], check=True, timeout=10)
    return rust


def restore_compiler(stage0, work, level, published, regenerated, links, renderer):
    from bootstrap_scalar_e2e import COMPILER_BINDINGS, COMPILER_CONTRACT

    work.mkdir()
    checkout = clean_git_package(work, {**published, "package_name": COMPILER})
    bundle = work / "bundle"
    index = prepare_bundle(bundle, checkout, packages=PACKAGES)
    assert index["package"]["snapshot_id"] == published["snapshot_id"]
    selected = {row["path"]: row["snapshot_id"] for row in index["dependencies"]}
    assert (selected["builtin"], selected["stdlib"]) == links
    bindings = [{"interface": interface, "required_contract": COMPILER_CONTRACT,
                 "implementation": regenerated.get(old, old)} for interface, old in COMPILER_BINDINGS.items()]
    if renderer is not None:
        interface, contract, implementation = renderer
        bindings.append(dict(interface=interface, required_contract=contract, implementation=implementation))
    if level == 3:
        bindings.reverse()
    selection = work / "binding-selection.json"
    selection.write_text(json.dumps({"entry_point": f"{COMPILER}.main", "bindings": bindings}), encoding="utf-8")
    # Hold the authenticated package bytes fixed and change each bundle
    # pin in turn, including the dependencies reached through stdlib.
    for position, dependency in enumerate(index["dependencies"]):
        stale = {**dependency, "snapshot_id": "0" * 64}
        dependencies = [*index["dependencies"]]
        dependencies[position] = stale
        reject(stage0, bundle, {**index, "dependencies": dependencies},
               b"bundle snapshot pin mismatch", "--binding-selection", selection)
    output = emit(stage0, bundle, index, "--binding-selection", selection)
    assert (output.returncode, output.stderr) == (0, b""), output.stderr
    # The enclosing result records the independently stamped compiler
    # snapshots. Compare the stable input identities and exact selections.
    inputs = {"profile": index["profile"], "dependency_snapshots": selected,
              "entry_point": f"{COMPILER}.main",
              "bindings": sorted(bindings, key=lambda binding: binding["interface"])}
    return link_kernel(work, output.stdout, level=level), output.stdout, inputs


def prove_table_bounds(graph):
    """Check the eight-slot invariant against the exact source and field reader."""
    functions = graph["tables"]["functions"]
    projector = functions[VALIDATOR_PROJECTORS["row_projector"]]
    signature = graph["tables"]["function_signatures"][projector["functionSignatureHash"]]
    source = projector["canonicalBody"]
    assert function_hash(signature["functionSignatureContent"], source.encode(),
                         projector["providedContractHash"]) == projector["implHash"]
    from bootstrap_scalar_recursive_emitter_e2e import PROJECTOR

    field_end = functions[PROJECTOR["field_end"]]
    field_signature = graph["tables"]["function_signatures"][field_end["functionSignatureHash"]]
    assert function_hash(field_signature["functionSignatureContent"], field_end["canonicalBody"].encode(),
                         field_end["providedContractHash"]) == field_end["implHash"]
    assert f'call("{field_end["implHash"]}", "{field_end["providedContractHash"]}", input, offset)' in source
    assert "while field < 8 {" in source and "if end > length {" in source
    assert source.index("offset += 4;") < source.index("starts[field] = offset;")
    assert source.index("ends[field] = end;") < source.index("offset = end;")
    assert "if count > length - start - 4 {" in field_end["canonicalBody"]
    assert "start + 4 + count" in field_end["canonicalBody"]

    prelude = """
(set-logic QF_LIA)
(declare-const length Int)
(declare-const offset Int)
(declare-const count Int)
(declare-const field Int)
(assert (<= 0 length 9223372036854775807))
(assert (<= 0 offset length))
(assert (<= 0 count 4294967295))
(assert (<= 0 field))
(define-fun header_ok () Bool (>= (- length offset) 4))
(define-fun payload () Int (+ offset 4))
(define-fun fits () Bool (and header_ok (<= count (- length payload))))
(define-fun end () Int (ite fits (+ payload count) (+ length 1)))
"""
    checks = (
        ("header-bytes", "header_ok", "(< (+ offset 3) length)", "unsat"),
        ("table-write", "(and (< field 8) (<= end length))",
         "(and (<= 0 field 7) (<= 0 payload end length) (<= (+ field 1) 8))", "unsat"),
        ("scan-byte", "(and (<= end length) (<= payload field) (< field end))",
         "(and (<= 0 field) (< field length))", "unsat"),
        ("accepted-truncation", "(not header_ok)", "(> end length)", "unsat"),
        ("accepted-unbounded-end", "(< field 8)", "(<= payload end length)", "sat"),
        ("stored-before-header", "(and (<= end length) (= field 0))", "(< offset payload)", "unsat"),
    )
    # Every continuing iteration writes one new ordered pair and advances
    # the offset to its upper bound. On normal exit all eight pairs were written.
    statements = ["(set-logic QF_LIA)", "(declare-const length Int)", "(assert (>= length 0))"]
    guarantees = []
    for index in range(8):
        statements.extend((f"(declare-const start{index} Int)", f"(declare-const end{index} Int)",
                           f"(assert (<= start{index} end{index} length))"))
        prior = "0" if index == 0 else f"end{index - 1}"
        statements.append(f"(assert (= start{index} (+ {prior} 4)))")
        guarantees.append(f"(<= 0 start{index} end{index} length)")
    queries = [(name, f"{prelude}(assert {premise})\n(assert (not {guarantee}))", expected)
               for name, premise, guarantee, expected in checks]
    queries.append(("eight-initialized-windows",
                    "\n".join(statements + [f"(assert (not (and {' '.join(guarantees)})))"]), "unsat"))
    return run_bound_queries(queries)


def prove_guard_array(graph):
    """Check the four writes against the selected caller and callee bodies."""
    functions = graph["tables"]["functions"]
    projector = functions[VALIDATOR_PROJECTORS["row_projector"]]
    caller = projector["canonicalBody"]
    selected, = re.finditer(
        r'call\("([0-9a-f]{64})", "([0-9a-f]{64})", body, &mut operands\[\.\.\]\)', caller,
    )
    guard = functions[selected[1]]
    assert guard["providedContractHash"] == selected[2]
    signature = graph["tables"]["function_signatures"][guard["functionSignatureHash"]]
    signature = signature["functionSignatureContent"]
    assert signature == '(input: ByteSlice, result: "&mut [U8]") -> Bool'
    source = guard["canonicalBody"]
    assert function_hash(signature.replace('"&mut [U8]"', "&mut [U8]"), source.encode(),
                         guard["providedContractHash"]) == guard["implHash"]
    assert caller.index("let mut operands = [0_u8; 4];") < selected.start()
    assert source.count("result[slot] = 0;") == source.count("result[slot] = 1;") == 2
    assert source.count("slot += 1;") == 2 and "let mut slot: Usize = 0;" in source
    assert re.findall(r"while slot < (\d+) \{", source) == ["2", "4"]
    assert "if slice::len(result) != 4 {\n        return false;\n    }" in source
    first = "(and (<= 0 slot) (< slot 2))"
    second = "(and (<= 2 slot) (< slot 4))"
    writes = f"(or {first} {second})"
    prelude = "(set-logic QF_LIA)\n(declare-const slot Int)\n(declare-const length Int)\n"
    checks = (
        ("in-bounds", f"(and (= length 4) {writes} (>= slot length))", "unsat"),
        ("all-four-slots", f"(and (<= 0 slot) (< slot 4) (not {writes}))", "unsat"),
        ("no-overlap-between-loops", f"(and {first} {second})", "unsat"),
        ("short-destination", f"(and (= length 3) {writes} (>= slot length))", "sat"),
        ("shifted-destination-index", f"(and (= length 4) {writes} (>= (+ slot 1) length))", "sat"),
    )
    return run_bound_queries([(name, f"{prelude}(assert {case})", expected)
                             for name, case, expected in checks])


def run_bound_queries(queries):
    observed = {}
    for name, query, expected in queries:
        solver = subprocess.run([os.environ.get("Z3", "z3"), "-in", "-smt2"],
                                input=query + "\n(check-sat)\n", text=True, capture_output=True,
                                check=True, timeout=10)
        observed[name] = solver.stdout.strip()
        assert observed[name] == expected, (name, solver.stdout, solver.stderr)
    return observed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--stage0", type=Path)
    parser.add_argument("--full-lowerer", action="store_true")
    parser.add_argument("--dispatch-closure", action="store_true")
    args = parser.parse_args()
    if args.full_lowerer and not args.stage0:
        parser.error("--full-lowerer requires --stage0")
    if args.dispatch_closure and not args.full_lowerer:
        parser.error("--dispatch-closure requires --full-lowerer")
    with tempfile.TemporaryDirectory(prefix="llmlang-u149-repin-") as root:
        observations = []
        for level in ((0, 3) if args.stage0 else (0,)):
            work = Path(root) / f"o{level}"
            work.mkdir()
            with session(args.server.resolve(strict=True), work / "state") as client:
                imports = {name: client.call("import_package", {"path": str(historical_package(name))})
                           for name in ("builtin", "syscalls", "darwin_io", "stdlib", COMPILER, "bootstrap_spg_framing")}
                graph = client.call("inspect_spg", {"snapshot_id": imports[COMPILER]["snapshot_id"], "mode": "raw"})
                carriers, closure = obsolete_pin_closure(graph["tables"]["functions"])
                interfaces = compare_stdlib(client, imports["stdlib"], graph, carriers)
                if args.full_lowerer:
                    from bootstrap_full_lowerer import rewrite

                    assert interfaces["selected"] == {
                        "stdlib.to_vec": rewrite.STD_VEC, "stdlib.extend_from_slice": rewrite.STD_EXTEND,
                    }
                if level == 0:
                    result = {"stdlib": interfaces, "authoring": check_authoring(client, imports, graph)}
                    if args.stage0:
                        result["bounds_proof"] = prove_table_bounds(graph)
                    if args.dispatch_closure:
                        result["guard_array_proof"] = prove_guard_array(graph)
                    print(json.dumps(result,
                                     sort_keys=True), flush=True)
                cold = (args.stage0.resolve(strict=True), work / "cold", level) if args.stage0 else None
                observations.append(rehearse_metadata_closure(
                    client, imports, graph, closure, cold=cold, full_lowerer=args.full_lowerer,
                    dispatch_closure=args.dispatch_closure,
                ))
        if args.stage0:
            # The historical snapshot also commits verification run IDs
            # and times. Keep both exact snapshots and compare the selected
            # implementations, proof subjects and emitted sources.
            snapshots = [result.pop("historical_spelling_rehearsal") for result in observations]
            assert observations[0] == observations[1], observations
            print(json.dumps({"historical_snapshots": dict(zip(("O0", "O3"), snapshots)),
                              **observations[0]}, sort_keys=True))
        else:
            print(json.dumps(observations[0], sort_keys=True))


if __name__ == "__main__":
    main()
