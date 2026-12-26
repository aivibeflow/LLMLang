"""Compare local C11 closure emission with the ordinary compiler's selected Rust."""
from collections import Counter
import ctypes as c
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

from check_c11_leaves import ROOT, PACKAGE, PUBLICATION, Span, WORD, digest, exercise

sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
import current_compiler_proofs_e2e as proofs
from bootstrap_callable_body_e2e import ERROR_ABI
from current_compiler_selfbuild import FIXTURE, COMPILER

ROLES = ("binary", "operator", "scan")
OPERANDS = ("call_operands", "quoted_pin", "operator", "scan")


def verify(server, work, expected):
    # Fresh File store and reopen. Reuse the maintained checks, including the
    # independent parser subject mutations and exact solver workload.
    tables, replies, _ = proofs.current_replay(server, work / "state", "file", expected)
    table = tables[COMPILER]
    facts = proofs.isolated(server, work, table, expected["rows"])
    facts["parser"] = proofs.parser_replay(server, work, "file", expected["rows"], table)
    return tables, replies, facts


def call_sites(value):
    # Compare the complete multiset of typed source calls independently of
    # the selected graph, which coalesces repeated uses of one provider.
    if isinstance(value, dict):
        if value.get("kind") == "direct_call":
            yield [value["reference"], value["signature"]]
        for v in value.values():
            yield from call_sites(v)
    elif isinstance(value, list):
        for v in value:
            yield from call_sites(v)


def typed_calls(sites):
    return Counter(json.dumps(site, sort_keys=True) for site in sites)


def check_graph(unit, members, table, ids, roles=ROLES):
    graph = unit["graph"]
    assert unit["root"] == ids[roles[0]] and set(graph) == {ids[k] for k in roles}
    for role in roles:
        pin = ids[role]
        node = graph[pin]
        row = table["functions"][pin]
        item = members[role]
        assert item["implementation_hash"] == pin and item["kind"] == "checked_parser_source"
        assert node["signature"] == row["functionSignatureHash"]
        assert node["body"] == row["bodyHash"] and node["contract"] == row["providedContractHash"]
        assert all(e["owner"] == COMPILER and e["binding"] is None and e["obligation"] for e in item["calls"])
        assert {(r["impl_hash"], r["required_contract_hash"]) for r, _ in node["calls"]} == {
            (e["callee_impl_hash"], e["required_contract_hash"]) for e in item["calls"]
        }
        assert typed_calls(node["calls"]) == typed_calls(call_sites(row["semanticBody"]))


def rust_reference(catalog, work, expected, ids, roles=ROLES):
    # Run the ordinary artifact, then use exactly the digest-checked member
    # bytes as in current_compiler_parser.native_parser.
    build = json.loads((catalog / "build.json").read_bytes())
    owned = subprocess.check_output([build["artifact"], catalog / "bundle"], timeout=90)
    fixture = json.loads(FIXTURE.read_bytes())
    assert proofs.digest(owned) == fixture["owned"] == expected["emitted"]
    parts = [ERROR_ABI]
    for role in roles:
        symbol = "llmlang_source_" + ids[role]
        start = owned.index(("pub fn " + symbol).encode())
        part = owned[start:owned.index(b"pub fn llmlang_source_", start + 1)]
        assert proofs.digest(part) == fixture["members"][COMPILER + "." + role]
        parts.append(part)
        if role == roles[0] or (roles == ROLES and role == "operator"):
            parts.append(f"use {symbol} as owned_{role};".encode())
    if roles == OPERANDS:
        from c11_operands import DRIVER
        parts.append(DRIVER)
    else:
        parts.append(b"""
fn main() {
    use std::io::{Read, Write};
    let mut frame = Vec::new();
    std::io::stdin().read_to_end(&mut frame).unwrap();
    let mut out = Vec::new();
    while !frame.is_empty() {
        let n = u16::from_le_bytes(frame[..2].try_into().unwrap()) as usize;
        let input = &frame[2..2+n];
        out.push(owned_operator(input, 0).unwrap());
        out.push(owned_binary(input).unwrap());
        frame.drain(..2+n);
    }
    std::io::stdout().write_all(&out).unwrap();
}
""")
    (work / "reference.rs").write_bytes(b"\n".join(parts))
    return digest(Path(build["artifact"]))


def cases():
    for a in range(256):
        yield bytes([32, a])
        body = b"{return left" + bytes([a]) + b"right;}"
        yield body
        yield body + b"!"
    for op in b"+-*":
        body = b" \t{ return left " + bytes([op]) + b" right; }\n"
        for i in range(len(body) + 1):
            yield body[:i]
        for i in range(len(body)):
            for byte in (0, 9, 32, 95, 128, 255):
                yield body[:i] + bytes([byte]) + body[i + 1:]


def generate(emitter, work, ids, roles=ROLES):
    from concurrent.futures import ThreadPoolExecutor
    root = roles[0]
    roster = [ids[role] for role in roles]
    requests = [
        [ids[root], "--closure", *roster],
        [ids[root], "--closure", *reversed(roster)],
        [ids[root], "--closure", *roster[:-1], "0" * 64],
        [ids[root], "--closure", *roster, ids["field_end"]],
        [ids["field_end"]],
    ]

    if roles == OPERANDS:
        rows = json.loads(PUBLICATION.read_bytes())["rows"]
        # The next caller owns a vector result. Never substitute the scalar ABI.
        caller = rows["project_call"]["implementation"]
        requests.append([caller, "--closure", caller, rows["binary"]["implementation"],
                         ids["field_end"], *roster])

    def emit(args):
        return subprocess.run([emitter, PACKAGE, *args], capture_output=True, timeout=240)

    with ThreadPoolExecutor(max_workers=2) as pool:
        first, repeat, missing, extra, control, *unsupported = pool.map(emit, requests)
    if roles == OPERANDS:
        rejected, = unsupported
        assert rejected.returncode == 1 and not rejected.stdout and b"unsupported leaf type" in rejected.stderr
    for run in (first, repeat, control):
        run.check_returncode()
    assert first.stdout == repeat.stdout
    for run, message in ((missing, b"unselected implementation"), (extra, b"extra or duplicate implementation")):
        assert run.returncode == 1 and not run.stdout and message in run.stderr
    unit = json.loads(first.stdout)
    (work / (root + ".c")).write_text(unit.pop("source"))
    (work / "field_end.c").write_bytes(control.stdout)
    return unit


def compare(work, ids, roles, contract):
    gcc = Path(shutil.which("gcc")).resolve()
    rustc = os.environ.get("RUSTC", "rustc")
    commands, links = [], {}
    if roles == OPERANDS:
        import c11_operands
        samples = list(c11_operands.cases(ids, contract))
        frames = b"".join(map(c11_operands.encode, samples))
        size = sum(1 + sample[3] for sample in samples)
    else:
        samples = list(cases())
        frames = b"".join(len(x).to_bytes(2, "little") + x for x in samples)
        size = 2 * len(samples)
    (work / "inputs.bin").write_bytes(frames)
    baseline = None

    def run(*args, data=b""):
        commands.append(list(map(str, args)))
        return subprocess.check_output(args, cwd=work, input=data, timeout=90)

    for level in ("0", "3"):
        rust = "reference" + level
        run(rustc, "--edition=2021", "--error-format=short", "-C", "overflow-checks=yes", "-C", "opt-level=" + level,
            "reference.rs", "-o", rust)
        expected = run("./" + rust, data=frames)
        assert len(expected) == size and (baseline is None or expected == baseline)
        baseline = expected
        (work / (rust + ".bin")).write_bytes(expected)
        objects = []
        for name in (roles[0], "field_end"):
            obj = name + level + ".o"
            run(gcc, "-std=c11", "-pedantic-errors", "-Wall", "-Wextra", "-Werror",
                "-fPIC", "-O" + level, "-c", name + ".c", "-o", obj)
            objects.append(obj)
        image = "closure" + level + ".so"
        trace = run(gcc, "-shared", "-Wl,-Bsymbolic-functions,-z,defs,-t", *objects, "-o", image).decode().splitlines()
        assert [p for p in trace if p.endswith(".o") and not Path(p).is_absolute()] == objects
        links[image] = [(p, digest(work / p)) for p in trace]
        lib = c.CDLL(str(work / image))
        exercise(lib, ids)
        if roles == OPERANDS:
            actual = c11_operands.exercise(lib, ids, samples)
        else:
            op, binary = (getattr(lib, "ll_" + ids[k]) for k in ("operator", "binary"))
            byte = c.c_uint8()
            op.argtypes = [Span, WORD, c.POINTER(c.c_uint8)]
            binary.argtypes = [Span, c.POINTER(c.c_uint8)]
            op.restype = binary.restype = c.c_bool
            actual = bytearray()
            for data in samples:
                assert op(Span.of(data), 0, c.byref(byte))
                actual.append(byte.value)
                assert binary(Span.of(data), c.byref(byte))
                actual.append(byte.value)
        assert actual == expected
        (work / ("actual" + level + ".bin")).write_bytes(actual)
    return dict(commands=commands, links=links, gcc=digest(gcc), frames=len(samples))


def selected_edge(inputs, tables, pin, call):
    candidates = [(key, row) for key, row in tables[COMPILER]["verification_obligations"].items()
                  if row["kind"] == "call_compatibility" and row["callerImplHash"] == pin
                  and row["calleeImplHash"] == call["callee_impl_hash"]
                  and row["callerRequiredContractHash"] == call["required_contract_hash"]]
    (key, stored), = candidates
    assert key == stored["obligationHash"] == proofs.call_id(inputs, pin, call, tables, stored)
    return dict(call, obligation=key)


def operand_path(build, tables, rows):
    inputs = build["build_inputs"]
    graph = proofs.call_graph(build["bootstrap_package_entry"]["members"], inputs["bindings"])
    path = []
    for caller, callee in (("main", "project_call"), ("project_call", "call_operands")):
        pin = rows[caller]["implementation"]
        target = rows[callee]
        call, = (r for r in graph[COMPILER + "." + caller] if r["owner"] == COMPILER
                 and r["callee_impl_hash"] == target["implementation"])
        assert call["required_contract_hash"] == target["contract"]
        path.append(dict(selected_edge(inputs, tables, pin, call), caller=pin))
    return path


def parser_subjects(build, expected, evidence, ids):
    tables, replies, facts = evidence
    table = tables[COMPILER]
    inputs = build["build_inputs"]
    entry = build["bootstrap_package_entry"]
    assert build["target"] == "linux-x86_64" and build["version_hash"] == expected["version"]
    assert build["imports"] == expected["imports"] and inputs["generated_source_sha256"] == expected["seed"]
    wire = proofs.archived_function_rows(PACKAGE)
    proofs.check_link_selection(inputs, entry["bundle"], tables)
    proofs.check_source_identities(table, inputs, wire)
    proofs.check_members(table, wire, entry["members"])
    graph = proofs.call_graph(entry["members"], inputs["bindings"])
    for index, reply in enumerate(replies):
        assert reply["publication_projection"]["version_hash"] == expected["version"]
        report = reply["report"]["report"]
        assert reply["report"]["ok"] and report["status"] == "PARTIALLY_VERIFIED"
        assert proofs.parser_checks(report, expected["rows"], table) == facts["parser"]
        checks = [r for r in report["sequence_checks"] if r["kind"] == "checked_parser_source"]
        assert all(r["solver_check"] == (index == 0) for r in checks)
    assert len(replies) == 2
    members = {}
    for role, pin in ids.items():
        item = facts["parser"][role]
        calls = graph[COMPILER + "." + role]
        assert {(r["callee_impl_hash"], r["required_contract_hash"]) for r in calls} == {
            (r["callee_impl_hash"], r["required_contract_hash"]) for r in item["providers"]
        }
        edges = [selected_edge(inputs, tables, pin, call) for call in calls]
        members[role] = dict(item, calls=edges)
    return members


def qualify(emitter, server, catalog, work, expected, evidence, unit, ids, roles=ROLES):
    tables, replies, facts = evidence
    build = json.loads((catalog / "build.json").read_bytes())
    members = parser_subjects(build, expected, evidence, ids)
    check_graph(unit, members, tables[COMPILER], ids, roles)
    artifact = rust_reference(catalog, work, expected, ids, roles)
    result = compare(work, ids, roles, unit["graph"][ids[roles[0]]]["contract"])
    if roles == OPERANDS:
        result["operand_checker"] = digest(Path(__file__).with_name("c11_operands.py"))
        result["selected_path"] = operand_path(build, tables, expected["rows"])
        fixture = json.loads(FIXTURE.read_bytes())
        result["member_sources"] = {role: fixture["members"][COMPILER + "." + role] for role in roles}
        bundle = catalog / "bundle"
        result["bundle"] = {str(p.relative_to(bundle)): digest(p) for p in sorted(bundle.rglob("*")) if p.is_file()}
    result.update(
        compiler=artifact, emitter=digest(emitter), server=digest(server),
        rustc=subprocess.check_output([os.environ.get("RUSTC", "rustc"), "-V"], text=True).strip(),
        target=build["target"], solver=subprocess.check_output([os.environ.get("Z3", "z3"), "--version"], text=True).strip(),
        generator_roster=[ids[k] for k in roles],
        checker=digest(Path(__file__)), leaf_checker=digest(Path(__file__).with_name("check_c11_leaves.py")),
        source=digest(ROOT / "draft/build/library/examples/bootstrap_c11_leaf.rs"),
        publication=digest(PUBLICATION), build=digest(catalog / "build.json"),
        seed=expected["seed"], owned=expected["emitted"], version=expected["version"],
        graph=unit, subjects=members,
        native_status=build["verification_status"], cache=[r["cache_stats"]["verdicts"] for r in replies],
        expected_launcher=expected["launcher"],
        actual_launcher=proofs.digest(json.dumps(build["ordinary_compiler_launcher"][
            expected["rows"]["main"]["implementation"]], sort_keys=True).encode()),
        package={p.name: digest(p) for p in sorted(PACKAGE.iterdir()) if p.is_file()},
        files={p.name: digest(p) for p in sorted(work.iterdir()) if p.is_file() and p.suffix != ".json"},
    )
    # A local differential is useful even when the wider catalog gates fail.
    # Preserve it separately. Only a complete matching ledger yields a receipt.
    diagnostic = dict(result, qualified=False)
    (work / "diagnostic.json").write_text(json.dumps(diagnostic, indent=2, sort_keys=True) + "\n")
    actual = json.loads((catalog / "publication.json").read_bytes())
    if actual != expected:
        changed = sorted(k for k in actual.keys() | expected.keys() if actual.get(k) != expected.get(k))
        raise ValueError(f"catalog mismatch in {changed}, diagnostic only")

    ledger = proofs.save(work, build, tables, replies, expected, facts)
    for role, item in members.items():
        assert ledger["members"][role]["query_digest"] == item["query_digest"]
    result.update(qualified=True, proofs=digest(work / "proofs.json"))
    (work / "receipt.json").write_text(json.dumps(result, indent=2, sort_keys=True) + "\n")


def main(emitter, server, catalog, work, roles=ROLES):
    from concurrent.futures import ThreadPoolExecutor
    if not __debug__:
        raise RuntimeError("assertions required")
    work.mkdir()
    expected = json.loads(PUBLICATION.read_bytes())
    ids = {k: expected["rows"][k]["implementation"] for k in (*roles, "field_end")}
    with ThreadPoolExecutor(1) as pool:
        generation = pool.submit(generate, emitter, work, ids, roles)
        evidence = verify(server, work, expected)
        qualify(emitter, server, catalog, work, expected, evidence, generation.result(), ids, roles)


if __name__ == "__main__":
    operands = sys.argv[1:2] == ["--operands"]
    args = sys.argv[2:] if operands else sys.argv[1:]
    main(*(Path(arg).resolve() for arg in args), roles=OPERANDS if operands else ROLES)
