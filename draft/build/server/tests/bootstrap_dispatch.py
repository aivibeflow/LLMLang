"""Regenerate hosted compiler modules from the selected package closure."""

from dataclasses import dataclass
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import subprocess

from bootstrap_full_lowerer import byte_literal
from bootstrap_scalar_own_frame_loop_e2e import emit
from bootstrap_spg_framing_e2e import field_bytes, MAX_RAW
from bootstrap_u149_projector_gate_e2e import COMPILER, TARGET
from mcp_e2e import local, scope
from stage0_kernel_e2e import link_kernel
from v24_link_closure import named_span, LITERALS

DISPATCH = "bootstrap_closure_dispatch"
TYPE = {
    "Bool": "bool", "U8": "u8", "I32": "i32", "Usize": "Usize",
    "ByteSlice": "&[u8]", "&mut [U8]": "&mut [u8]", "ByteVec": "Vec<u8>",
    "LaunchArgs": "LaunchArgs", "ExitStatus": "ExitStatus",
}
SCOPES = (("", ""), ("x86_64", "linux"))
CALL = rb'call\s*\(\s*"([0-9a-f]{64})"\s*,\s*"([0-9a-f]{64})"\s*,\s*'
QUALIFIED = rb'([A-Za-z_]\w*(?:\s*::\s*[A-Za-z_]\w*)+)\s*\('
CALLS = re.compile(rb'(?<!\w)(?:' + CALL + rb'|' + QUALIFIED + rb')|' + LITERALS, re.S)
APPEND_TAIL = re.compile(rb'\s*([A-Za-z_]\w*)\s*,\s*')


def table(root, name):
    return json.loads((root / f"{name}.json").read_bytes())


def bindings(root):
    names = {row["interfaceHash"]: row["name"] for row in table(root, "interfaces")}
    rows = table(root, "bindings")
    selected = {}
    for scope_key in SCOPES:
        platform = {}
        for row in rows:
            if (row["arch"], row["os"]) == scope_key:
                name = names[row["interfaceHash"]]
                assert name not in platform
                platform[name] = row["implHash"]
        selected.update(platform)
    return selected


def native_symbol(implementation):
    return "llmlang_source_" + implementation


def input_variants(root):
    implementation = bindings(root)["stdlib.io.read"]
    function, = (row for row in table(root, "functions") if row["implHash"] == implementation)
    signature, = (row["functionSignatureContent"] for row in table(root, "function_signatures")
                  if row["functionSignatureHash"] == function["functionSignatureHash"])
    success, failure = json.loads(signature.rsplit(") -> ", 1)[1])["result"]
    enums = {row["constantHash"]: row["canonicalDeclaration"]["enumeration"]["variants"]
             for row in table(root, "constants") if "enumeration" in row["canonicalDeclaration"]}
    assert {"name": "Bytes", "payload": ["U64"]} in enums[success["constant_hash"]]
    assert {"name": "Eof"} in enums[success["constant_hash"]]
    assert {"name": "Interrupted"} in enums[failure["constant_hash"]]
    return f'Constant_{success["constant_hash"]}', f'Constant_{failure["constant_hash"]}'


@dataclass(frozen=True)
class Row:
    implementation: str
    contract: str
    signature: str
    source: bytes
    frame: bytes
    symbol: str
    parameters: tuple[tuple[str, str], ...]
    result: str
    exported: bool

    @classmethod
    def read(cls, stored, signature, selected):
        impl, contract, signature_pin = (
            stored[key] for key in ("implHash", "providedContractHash", "functionSignatureHash")
        )
        assert (stored["arch"], stored["os"]) in SCOPES
        source = stored["canonicalBody"].encode()
        inputs, result = signature[1:].rsplit(") -> ", 1)
        parameters = tuple((name, ty.strip('"')) for name, ty in
                           (binding.split(": ", 1) for binding in inputs.split(", ") if binding))
        frame = field_bytes([impl.encode(), source, contract.encode(), signature_pin.encode(),
                             stored["arch"].encode(), stored["os"].encode(), signature_pin.encode(),
                             signature.encode()])
        symbol = "llmlang_main" if impl == selected[f"{COMPILER}.main"] else native_symbol(impl)
        return cls(impl, contract, signature_pin, source, frame, symbol, parameters, result,
                   impl in selected.values() and symbol != "llmlang_main")

    @property
    def pins(self):
        return self.implementation, self.contract, self.signature

    @property
    def fallible_scalar(self):
        return self.result == "I32" and all(ty == "I32" for _, ty in self.parameters)

    def header(self, output):
        parameters = ", ".join(f"{name}: {TYPE[ty]}" for name, ty in self.parameters)
        visibility = "pub " if self.exported else ""
        return f"{visibility}fn {self.symbol}({parameters}) -> {output} ".encode()


def inventory(bundle):
    root = bundle / COMPILER
    selected = bindings(root)
    stdlib = bindings(bundle / "stdlib")
    variants = {
        f"Constant_{row['constantHash']}.{variant['name']}"
        for row in table(bundle / "stdlib", "constants")
        for variant in row["canonicalDeclaration"].get("enumeration", {}).get("variants", ())
    }
    signatures = {row["functionSignatureHash"]: row["functionSignatureContent"]
                  for row in table(root, "function_signatures")}
    functions = {row["implHash"]: row for row in table(root, "functions")}
    calls = {}
    for record in table(root, "verification_obligations"):
        if record["kind"] == "call_compatibility":
            calls.setdefault(record["callerImplHash"], set()).add(
                (record["calleeImplHash"], record["callerRequiredContractHash"]))
    reached = {}
    pending = set(selected.values())
    while pending:
        implementation = pending.pop()
        if implementation in reached:
            continue
        function = functions[implementation]
        reached[implementation] = Row.read(
            function, signatures[function["functionSignatureHash"]], selected,
        )
        pending.update(callee for callee, _ in calls.get(implementation, ()) if callee in functions)
    rules = {b"U8": (b"u8", 0), b"I64": (b"i64", 0), b"U64": (b"u64", 0)}
    for row in reached.values():
        for match in CALLS.finditer(row.source):
            callee, contract, qualified = match.groups()
            if callee is not None:
                target = reached[callee.decode()]
                assert (target.implementation, contract.decode()) in calls[row.implementation]
                assert target.contract == contract.decode() and target.symbol != "llmlang_main"
                rules[match[0]] = ((target.symbol + "(").encode(), 1)
            if qualified is None:
                continue
            name = re.sub(rb"\s*::\s*", b".", qualified).decode()
            if name in variants:
                continue
            if name == "slice.len":
                rules[match[0]] = (b"<[_]>::len(&(", 2)
                continue
            provider = stdlib.get(name) or selected[name]
            assert any(callee == provider for callee, _ in calls[row.implementation]), (row.implementation, name)
            if name == "stdlib.to_vec":
                rules[match[0]] = ((native_symbol(provider) + "(&(").encode(), 2)
            elif name == "stdlib.extend_from_slice":
                destination = APPEND_TAIL.match(row.source, match.end())
                assert destination is not None
                rules[row.source[match.start():destination.end()]] = (
                    (native_symbol(provider) + "(&mut (").encode() + destination[1] + b"), &(", 2,
                )
            else:
                rules[match[0]] = ((native_symbol(provider) + "(").encode(), 1)
    return reached, rules


# Mode 1 opens a direct or imported call. Mode 2 also forms the
# complete shared view expected by the byte intrinsics.
SCAN = r'''
    let mut output = stdlib::to_vec(header);
    let mut stack = [0_u8; 128];
    let mut depth: Usize = 0;
    let mut cursor: Usize = 0;
    let length = slice::len(source);
    while cursor < length {
        let start = cursor;
        let byte = source[cursor];
        if byte == b'/' && cursor + 1 < length && source[cursor + 1] == b'/' {
            while cursor < length && source[cursor] != 10 { cursor += 1; }
            stdlib::extend_from_slice(output, &source[start..cursor]);
            continue;
        }
        if byte == b'"' || byte == 39 {
            cursor += 1;
            while cursor < length && source[cursor] != byte {
                if source[cursor] == b'\\' { cursor += 1; }
                if cursor == length { return 1; }
                cursor += 1;
            }
            if cursor == length { return 1; }
            cursor += 1;
            stdlib::extend_from_slice(output, &source[start..cursor]);
            continue;
        }
        let word = (byte >= b'a' && byte <= b'z') || (byte >= b'A' && byte <= b'Z')
            || (byte >= b'0' && byte <= b'9') || byte == b'_';
        if word {
            cursor += 1;
            while cursor < length {
                let next = source[cursor];
                if !((next >= b'a' && next <= b'z') || (next >= b'A' && next <= b'Z')
                    || (next >= b'0' && next <= b'9') || next == b'_') { break; }
                cursor += 1;
            }
            let mut rule: Usize = 0;
            while rule < slice::len(&prefixes[..]) {
                let prefix = prefixes[rule];
                let width = slice::len(prefix);
                let mode = modes[rule];
                if width <= length - start && (mode != 0 || width == cursor - start)
                    && &source[start..start + width] == prefix {
                    if mode != 0 {
                        if depth == 128 { return 1; }
                        stack[depth] = mode;
                        depth += 1;
                    }
                    stdlib::extend_from_slice(output, replacements[rule]);
                    cursor = start + width;
                    break;
                }
                rule += 1;
            }
            if rule == slice::len(&prefixes[..]) {
                stdlib::extend_from_slice(output, &source[start..cursor]);
            }
            continue;
        }
        cursor += 1;
        if byte == b'(' {
            if depth == 128 { return 1; }
            stack[depth] = 1;
            depth += 1;
        } else if byte == b')' {
            if depth == 0 { return 1; }
            depth -= 1;
            if stack[depth] == 2 {
                stdlib::extend_from_slice(output, b")[..])");
                continue;
            }
        } else if byte == b',' && depth > 0 && stack[depth - 1] == 2 {
            let mut next = cursor;
            while next < length && (source[next] == 32 || source[next] == 9 || source[next] == 10 || source[next] == 13) {
                next += 1;
            }
            if next < length && source[next] == b')' {
                cursor = next;
                continue;
            }
        }
        stdlib::extend_from_slice(output, &source[start..cursor]);
    }
    if depth != 0 { return 1; }
    let mut stdout = match stdlib::io::stdout() { Ok(file) => file, Err(_) => return 2 };
    match stdlib::io::write_all(&mut stdout, &output[..]) { Ok(()) => 0, Err(_) => 2 }
}
'''


def shared_literal(value):
    return "&" + byte_literal(value) + "[..]"


def renderer_body(rows, rules, links, io):
    rows = [row for _, row in sorted(rows.items()) if not row.fallible_scalar]
    limit = max(len(row.frame) for row in rows) + 1
    assert limit <= MAX_RAW
    ordered_rules = sorted(rules.items(), key=lambda item: (-len(item[0]), item[0]))
    branches = []
    for row in rows:
        source_at = 8 + len(row.implementation)
        assert row.frame[source_at:source_at + len(row.source)] == row.source
        literals = [row.frame, row.contract.encode(), row.signature.encode(), row.header(TYPE[row.result])]
        values = [*(shared_literal(value) for value in literals),
                  str(source_at), str(source_at + len(row.source))]
        branches.append(f'        b"{row.implementation}" => ({", ".join(values)}),\n')
    prefixes = ", ".join(shared_literal(prefix) for prefix, _ in ordered_rules)
    replacements = ", ".join(shared_literal(value) for _, (value, _) in ordered_rules)
    modes = ", ".join(f"{mode}_u8" for _, (_, mode) in ordered_rules)
    transfer, error = io
    return (
        "{\n"
        f'    if slice::len(args) != 5 || &args[3][..] != b"{links[0]}" || &args[4][..] != b"{links[1]}" {{ return 1; }}\n'
        "    let (frame, contract, signature, header, start, end) = match &args[0][..] {\n"
        + "".join(branches)
        + "        _ => return 1,\n    };\n"
        "    if &args[1][..] != contract || &args[2][..] != signature { return 1; }\n"
        "    let size = slice::len(frame);\n"
        "    let mut stdin = match stdlib::io::stdin() { Ok(file) => file, Err(_) => return 2 };\n"
        f"    let mut buffer = [0_u8; {limit}];\n"
        "    let mut used: Usize = 0;\n"
        "    loop {\n"
        "        match stdlib::io::read(&mut stdin, &mut buffer[used..size + 1]) {\n"
        "            Ok(result) => match result {\n"
        f"                {transfer}::Bytes(count) => {{ used += count as Usize; if used > size {{ return 1; }} }},\n"
        f"                {transfer}::Eof => break,\n"
        "                _ => return 2,\n"
        "            },\n"
        f"            Err({error}::Interrupted) => continue,\n"
        "            Err(_) => return 2,\n"
        "        }\n"
        "    }\n"
        "    if used != size || &buffer[..used] != frame { return 1; }\n"
        "    let source = &buffer[start..end];\n"
        f"    let prefixes = [{prefixes}];\n"
        f"    let replacements = [{replacements}];\n"
        f"    let modes = [{modes}];\n"
        + SCAN
    )


def build_renderer(client, imports, body, level):
    workspace = client.call("create_package", {"name": DISPATCH, "language_version": "2.5.8.1.1"})
    staged = client.call("apply_change_set", {
        **scope(workspace), "idempotency_key": "dispatch-closure",
        "operations": [
            {"op": "set_version", "version": "1", "expected_version": None},
            *({"op": "pin_dependency", "name": name, "version": imports[name]["version"], "expected_version": None}
              for name in ("builtin", "stdlib")),
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "put_function", "id": "main", "signature": "(args: LaunchArgs) -> ExitStatus",
             "canonical_body": body, "provided_contract": local("plain"), "arch": "x86_64", "os": "linux"},
            {"op": "put_interface", "id": "entry", "name": f"{DISPATCH}.main", "public_contract": local("plain")},
            {"op": "bind", "interface": local("entry"), "implementation": local("main"),
             "expected_implementation": None, "arch": "x86_64", "os": "linux"},
        ],
    })
    assert client.call("verify_workspace", scope(staged))["report"]["ok"]
    publication = client.call("commit_workspace", scope(staged))
    return Path(client.call("build_package", {"snapshot_id": publication["snapshot_id"], "target": TARGET,
                                              "optimize": level == 3})["artifact"])


def project_modules(compiler, renderer, rows, links):
    generated = {}
    for row in rows.values():
        if row.fallible_scalar:
            scalar = emit(compiler, "project-helper", row.pins, row.frame)
            args = ", ".join(name for name, _ in row.parameters)
            invoke = f'pinned_{row.implementation}_{row.contract}({args}).ok_or(LlmlangError::ArithmeticOverflow)'
            module = row.header("Result<I32, LlmlangError>") + b"{\n" + scalar + invoke.encode() + b"\n}"
        else:
            module = emit(renderer, row.pins[0], (*row.pins[1:], *links), row.frame)
        start, _, end = named_span(module, row.symbol)
        assert (start, end) == (0, len(module.rstrip())), row.symbol
        generated[row.symbol] = module.rstrip()
    return generated


def check_omissions(work, source, generated, level):
    """Remove each regenerated definition and require an exact name-resolution failure."""
    candidate = work / "missing.rs"
    artifact = work / "missing.rmeta"
    for symbol, module in generated.items():
        start, _, end = named_span(source, symbol)
        assert source[start:end] == module
        candidate.write_bytes(source[:start] + source[end:])
        result = subprocess.run([
            os.environ.get("RUSTC", "rustc"), "--edition=2021",
            "--target", "x86_64-unknown-linux-gnu", "-C", f"opt-level={level}",
            "--emit=metadata", "--error-format=json", "-o", artifact, candidate,
        ], capture_output=True, timeout=20)
        assert result.returncode == 1 and not artifact.exists(), symbol
        validators = [json.loads(line) for line in result.stderr.splitlines()]
        assert any(
            diagnostic.get("code", {}).get("code") in ("E0425", "E0432")
            and re.search(rf"\b{re.escape(symbol)}\b", diagnostic["message"])
            for diagnostic in validators if diagnostic.get("code") is not None
        ), (symbol, result.stderr)
    return len(generated)


def rebuild(client, imports, work, level, current, seed, observer, links, lowerer, projector):
    from bootstrap_scalar_e2e import kernel, run_rust
    from bootstrap_scalar_own_launch_e2e import compiler_inputs
    from bootstrap_scalar_own_validator_e2e import observe_functions

    restored = work / "bundle"
    package = restored / COMPILER
    rows, rules = inventory(restored)
    pins = {impl: row.pins for impl, row in rows.items()}
    observed = observe_functions(observer, package, pins)
    assert all(observed[impl] == row.frame for impl, row in rows.items())
    bodies = {row.symbol: named_span(seed, row.symbol) for row in rows.values()}
    declarations = re.compile(rb'\bfn (llmlang_source_[0-9a-f]{64}|llmlang_main)\s*\(|' + LITERALS, re.S)
    package_symbols = {native_symbol(row["implHash"]) for row in table(package, "functions")}
    owned_in_seed = {match[1].decode() for match in declarations.finditer(seed)
                     if match[1] and (match[1] == b"llmlang_main" or match[1].decode() in package_symbols)}
    assert bodies.keys() == owned_in_seed
    renderer = build_renderer(client, imports, renderer_body(rows, rules, links, input_variants(restored / "stdlib")), level)
    generated = project_modules(current, renderer, rows, links)
    for row in rows.values():
        if not row.fallible_scalar:
            emit(renderer, row.pins[0], (*row.pins[1:], *links), row.frame[:-1], status=1)
    entry = next(row for row in rows.values() if row.symbol == "llmlang_main")
    for index, pin in enumerate((*entry.pins, *links)):
        changed = list((*entry.pins, *links))
        changed[index] = ("1" if pin[0] == "0" else "0") + pin[1:]
        emit(renderer, changed[0], tuple(changed[1:]), entry.frame, status=1)
    emit(renderer, entry.pins[0], (*entry.pins[1:], *links), entry.frame + b"\0", status=1)
    source_start = 8 + len(entry.implementation)
    changed_frame = (entry.frame[:source_start] + bytes([entry.frame[source_start] ^ 1])
                     + entry.frame[source_start + 1:])
    emit(renderer, entry.pins[0], (*entry.pins[1:], *links), changed_frame, status=1)

    # Replace the complete owned set. The surrounding seed source supplies
    # only the host runtime and exact dependency definitions.
    stage2_source = seed
    for (start, _, end), module in sorted(
        ((span, generated[symbol]) for symbol, span in bodies.items()), reverse=True,
    ):
        stage2_source = stage2_source[:start] + module + stage2_source[end:]
    out = work / "closure-stage2"
    out.mkdir()
    stage2 = link_kernel(out, stage2_source, level=level)
    omissions = check_omissions(out, stage2_source, generated, level)
    inputs = compiler_inputs()
    cases = {name: kernel(stage2, data, status=status) for name, (data, status) in inputs.items()}
    assert cases == {name: kernel(current, data, status=status) for name, (data, status) in inputs.items()}
    run_rust(out, cases["LSC module with exact local target"], b"assert_eq!(scalar(), Some(17));")
    compiler_row = rows[lowerer]
    full = emit(stage2, "project-launcher-projector", (*compiler_row.pins, *links), compiler_row.frame)
    assert full == emit(current, "project-launcher-projector", (*compiler_row.pins, *links), compiler_row.frame)
    projector_row = rows[projector]
    assert emit(stage2, "project-validator-projector", (*projector_row.pins, *links), projector_row.frame) == emit(
        current, "project-validator-projector", (*projector_row.pins, *links), projector_row.frame,
    )
    assert project_modules(stage2, renderer, rows, links) == generated
    return {"modules": len(generated), "reproduced_modules": len(generated),
            "verified_omissions": omissions,
            "scalar_self_projections": sum(row.fallible_scalar for row in rows.values()),
            "rust_sha256": sha256(stage2_source).hexdigest(), "runtime_cases": len(cases),
            "full_lowerer_self_projection_sha256": sha256(full).hexdigest()}
