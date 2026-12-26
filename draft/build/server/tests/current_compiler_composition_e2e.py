"""Check a finite composition of the current project-helper and join paths."""

import argparse
import os
import re
from copy import deepcopy
import json
from pathlib import Path
import subprocess

import current_compiler_proofs_e2e as graph
import current_compiler_independent_e2e as held
from bootstrap_current_unified_boundary_e2e import source_frame
from current_compiler_selfbuild import digest
from current_compiler_trace import Trace, Buffer
from bootstrap_project_subcommands_e2e import CAPACITY_LSX
from unified_first_block_e2e import open_workspace, package_tables
from unified_cycle_e2e import verify

LEDGER = "11eeb5994d02da1e351c2a3d2c4c7067f0a5483f63040868ab525e3086738288"


def collect(server, work, backend, build):
    expected = json.loads(graph.FIXTURE.read_bytes())
    tables = {}
    with graph.compiler_session(server, work / "compiler", backend) as client:
        for name in (*graph.DEPENDENCIES, graph.COMPILER):
            path = graph.CURRENT if name == graph.COMPILER else graph.PROVIDERS / name
            pub = client.call("import_package", dict(path=str(path)))
            assert pub["version_hash"] == (
                expected["version"] if name == graph.COMPILER else graph.VERSIONS[name]
            )
            tables[name] = package_tables(client, name)
        reply = verify(client, open_workspace(client, graph.COMPILER))
    report = reply["report"]["report"]
    rows = expected["rows"]
    table = tables[graph.COMPILER]
    facts = dict(
        layout=graph.layout(report, rows),
        checks=graph.frame_checks(report, rows, table),
        parser=graph.parser_checks(report, rows, table),
    )
    evidence = graph.ledger(build, tables, reply, expected, facts)
    graph.check_solver_work(reply, True)
    assert digest(json.dumps(evidence, sort_keys=True).encode()) == LEDGER
    return table, evidence, transfer(tables, evidence)


def independent(server, work, backend):
    with graph.compiler_session(server, work / "author", backend) as client:
        ws = held.propose(client, held.SOURCE)
        query = held.proof(client, ws)
        pub = held.publish(client, ws)
        assert pub["imports"] == {}
        source = held.clean_git_package(work, pub)
    with graph.compiler_session(server, work / "reader", backend) as client:
        restored = client.call("import_package", dict(path=str(source)))
        assert restored["version_hash"] == pub["version_hash"] and restored["imports"] == {}
        assert held.proof(client, open_workspace(client, held.NAME)) == query
        receipt, keys, frame, canonical = held.inputs(package_tables(client, held.NAME), query)
    assert receipt == json.loads(held.EXPECTED.read_bytes())["input"]
    return receipt, keys, frame, canonical


def solve(queries):
    data = "".join(f"(reset)\n{q}\n(check-sat)\n" for q, _ in queries)
    answers = subprocess.run(
        [os.environ.get("Z3", "z3"), "-in"],
        input=data,
        text=True,
        capture_output=True,
        check=True,
        timeout=30,
    )
    assert not answers.stderr and answers.stdout.splitlines() == [v for _, v in queries], answers
    return digest(data.encode())


def append_step():
    q = (Path(__file__).with_name("fixtures") / "compiler_append_step.smt2").read_text()
    return solve(
        [
            (q, "unsat"),
            (q.replace("(+ used copied)", "(+ used width)"), "sat"),
            (q.replace("(chunk source) (previous i)", "(chunk (+ 1 source)) (previous i)"), "sat"),
            (q.replace("(<= used i)", "(< used i)"), "sat"),
        ]
    )


def ordered(chunks, expected):
    # Instantiation of the pointwise chunk premise. Hex is a bijection
    # on bytes and commutes with concatenation, including zero bytes.
    at = 0
    for chunk in chunks:
        assert expected[at : at + len(chunk)] == chunk
        at += len(chunk)
    assert at == len(expected)

    def unequal(parts):
        operands = " ".join('"' + v.hex() + '"' for v in parts)
        return f'(assert (distinct (str.++ {operands}) "{expected.hex()}"))'

    i = next(i for i in range(len(chunks) - 1) if chunks[i] + chunks[i + 1] != chunks[i + 1] + chunks[i])
    swapped = [*chunks[:i], chunks[i + 1], chunks[i], *chunks[i + 2 :]]
    assert chunks[-1]
    return dict(
        bytes=at,
        requests=len(chunks),
        output=digest(expected),
        proof=solve(
            [
                (unequal(chunks), "unsat"),
                (unequal(swapped), "sat"),
                (unequal([*chunks[:-1], chunks[-1][:-1]]), "sat"),
            ]
        ),
    )


def symbol(keys):
    return f"pinned_{keys[0]}_{keys[1]}"


# Independent frame specifications. The stride guards reject negative and
# >255 indices. The two -1 fallbacks share one signed constant in LSR.
FRAMES = {
    "capacity": CAPACITY_LSX,
    "stride": bytes.fromhex(
        "4c535801 7000000000 6300000000 3c00010000 6202060000 63ffffffff 7204000000 63000000ff 3c06000000 62070b0000 63ffffffff 7209000000 6300000004 6300000005 2a000c0000 2b0b0d0000"
    ),
    "signed_read": bytes.fromhex("4c535202 7000000000 7001000000 63ffffffff 4700010200"),
    "submitted": held.GUARD,
    "stored": held.GUARD,
}


def span(links):
    offset, read = symbol(links[:2]), symbol(links[2:])
    return f"""pub fn scalar(input: &[u8], count: i32) -> Option<i32> {{
    if count < 1 || count > 256 {{ return Some(0); }}
    let mut index = 0_i32;
    let mut end = 4_i32;
    while index < count {{
        let Some(offset) = {offset}(index) else {{ return Some(0); }};
        if offset < 0 || offset > 1279 {{ return Some(0); }}
        let last = offset.checked_add(4)?;
        if {read}(input, last)? < 0 {{ return Some(0); }}
        end = last.checked_add(1)?;
        index = index.checked_add(1)?;
    }}
    if {read}(input, end)? >= 0 {{ return Some(0); }}
    Some(1)
}}
""".encode()


def invoke(trace, role, edge, *args):
    return trace.call(trace.edge(role, edge["reference"]), *args)


def selected(trace, role, *args):
    (call,) = [
        v for v in trace.bodies["main"]["local_calls"] if v["interface"] == graph.COMPILER + "." + role
    ]
    assert trace.roles[call["reference"]["impl_hash"]] == role
    return invoke(trace, "main", call, *args)


def preflight(mode, helper):
    # The output may have an arbitrary initialized prefix. The helper
    # requires the remaining span only. main instead starts with used=0.
    pre = helper["preflight"]
    fixed = pre["fixed_bytes"]
    rest = f"(- capacity used {fixed})"
    fits = [f"(<= {fixed} (- capacity used))"]
    for name in pre["subtract_in_order"]:
        assert name in ("implementation", "contract", "suffix")
        fits.append(f"(<= {name} {rest})")
        rest = f"(- {rest} {name})"
    requested = " ".join(str(len(v)) if type(v) == list else v for v in helper["writes"])
    needed = " ".join([str(mode["minimum"]), *mode["dynamic_lengths"]])
    q = f"""
(declare-const used Int)(declare-const capacity Int)
(declare-const implementation Int)(declare-const contract Int)(declare-const suffix Int)
(assert (<= 0 used capacity {mode["limit"]}))
(assert (and (= implementation 64) (= contract 64)
             (<= 1 suffix (- {helper["scratch"]["capacity"]} {len(helper["original_prefix"])}))))
(define-fun fits () Bool (and {" ".join(fits)}))
(define-fun written () Int (+ {requested}))
(define-fun reserve () Int (+ {needed}))
(assert (not (and (= fits (<= (+ used written) capacity))
                  (=> fits (= {rest} (- capacity used written)))
                  (<= written reserve {mode["limit"]}))))
"""
    return solve(
        [
            (q, "unsat"),
            (q.replace("(<= suffix ", "(< suffix "), "sat"),
            (q.replace(f"(+ {needed})", "(+ 11 implementation contract)"), "sat"),
        ]
    )


def helper(trace, frame, keys, expected):
    (helper_edge,) = [
        v for v in trace.bodies["main"]["local_calls"] if v["interface"] == graph.COMPILER + ".project_helper"
    ]
    assert trace.edge("main", helper_edge["reference"]) == "project_helper"
    mode = trace.bodies["main"]["mode_three"]
    helper = trace.bodies["project_helper"]
    assert helper["statuses"] == dict(insufficient_capacity=2, malformed=1, success=0)
    assert helper["kind"] == "ordinary_project_helper" and mode["result"] == "consume_on_zero_status"
    assert selected(trace, "validator", frame, 255)
    assert invoke(trace, "project_helper", helper["validator"], frame, 255)
    assert mode["capacity_error"] == 2 and mode["malformed"] == 1
    assert helper["scratch"] == dict(capacity=164931, denial=2, render_error="forward")
    args = (frame, False, 255)
    buf = Buffer(helper["scratch"]["capacity"])
    status, payload = invoke(trace, "project_helper", helper["renderer"], *args, buf)
    assert status == "ok" and payload is buf
    renderer = ordered(buf.chunks, expected)
    renderer["preflight"] = preflight(mode, helper)
    prefix = bytes(helper["original_prefix"])
    assert prefix == b"pub fn scalar" and buf.startswith(prefix) and len(buf) > len(prefix)
    parts = dict(zip(("implementation", "contract"), map(str.encode, keys[:2])))
    parts["suffix"] = bytes(buf[len(prefix) :])
    chunks = [parts[x] if isinstance(x, str) else bytes(x) for x in helper["writes"]]
    pre = helper["preflight"]
    needed = mode["minimum"]
    for x in mode["dynamic_lengths"]:
        assert len(parts[x]) <= mode["limit"] - needed
        needed += len(parts[x])
    assert sum(map(len, [x for x in helper["writes"] if isinstance(x, list)])) == pre["fixed_bytes"]
    remaining = needed - pre["fixed_bytes"]
    for part in pre["subtract_in_order"]:
        assert remaining >= len(parts[part])
        remaining -= len(parts[part])
    assert remaining == needed - sum(map(len, chunks))
    out = Buffer(needed)
    for chunk in chunks:
        assert trace.package("project_helper", helper["append"]["reference"], [out, chunk])
    # Unique failure continuations of the compact helper envelope. Prefixes
    # are private. No assertion about rollback within a failed append.
    for index in range(len(chunks)):
        target = Buffer(needed, index)
        for chunk in chunks:
            if not target.append_bytes(chunk):
                break
        assert len(target.chunks) == index and out.startswith(target)
    return out, renderer


def failures(table, evidence, frame, renderer):
    # Inject false at each renderer request, with zero bytes copied in
    # that request. The SMT step separately allows an arbitrary subprefix.
    for fail in range(renderer["requests"]):
        trace = Trace(table, evidence)
        owner = Buffer(164931, fail)
        assert trace.call("render_reserved", frame, False, 255, owner) == ("err", 2)
        assert len(owner.chunks) == fail
        assert held.render(frame, False, 255).startswith(owner)
    owner = Buffer(164930)
    assert Trace(table, evidence).call("render_reserved", frame, False, 255, owner) == ("err", 2)
    assert not owner
    assert not selected(Trace(table, evidence), "validator", frame[:-1], 255)


def cases(table, evidence, guard):
    def own(role):
        return source_frame(table, evidence["members"][role]["implementation"])

    links = (*own("stride")[0][:2], *own("signed_read")[0][:2])
    for role in ("capacity", "stride", "signed_read", "layout"):
        yield role, *own(role), links if role == "layout" else ()
    receipt, keys, submitted, stored = guard
    assert receipt == json.loads(held.EXPECTED.read_bytes())["input"]
    assert digest(submitted) == receipt["frame"] and digest(stored) == receipt["canonical_frame"]
    yield "submitted", keys, submitted, ()
    yield "stored", keys, stored, ()


def entry(table, evidence, command, keys, links, data):
    # The launcher has a compact envelope, not a statement tree. Extract
    # only the three concrete argument guards from its validated named
    # record. The same linked launcher receipt is fixed by LEDGER.
    launcher = table["functions"][evidence["members"]["main"]["implementation"]]
    src = launcher["canonicalBody"]
    guards = re.findall(r'(\d+) if & args \[0\] \[\.\.\] == b"([^"]+)" => (\d+)', src)
    (mode,) = [int(m) for n, c, m in guards if c == command and int(n) == 1 + len(keys) + len(links)]
    assert mode in (3, 5, 7)
    assert (
        "let limit : USize = match mode { 11 => 262145 , 9 | 10 => 16385 , 7 => 12289 , 6 | 8 => 8193 , _ => 1285 }"
        in src
    )
    assert len(data) < (12289 if mode == 7 else 1285)
    assert "let source_mode = match mode { 8 => 4_u8 , 7 => 3_u8 , 6 => 2_u8 , _ => 1_u8 }" in src
    tail = src[src.rindex("if mode == 5 { bootstrap_rust_compiller :: rewrite_prefix") :]
    assert "if mode == 3 { { if ! bootstrap_rust_compiller :: validator" in tail
    assert "let status = bootstrap_rust_compiller :: project_helper" in tail
    assert "if status != 0 { return status as I32 ; }" in tail
    assert (
        "match stdlib :: io :: write_all (& mut stdout , & output [..]) { Ok (()) => 0 , Err (_) => 2 , }"
        in tail
    )
    assert all(len(x) == 64 for x in (*keys, *links))
    assert len(links) * 64 <= launcher["semanticBody"]["body"]["links"]["storage"]
    return {3: 0, 5: 1, 7: 3}[mode]


def compose(table, evidence, case):
    role, keys, data, links = case
    trace = Trace(table, evidence)
    dispatch = trace.bodies["main"]
    assert dispatch["ordered_argument_dispatch"] == "stock_linux_command_guards"
    assert dispatch["send"]["before_stdout"] == "nonempty_projection" and dispatch["send"]["write_error"] == 2
    assert dispatch["links"] == dict(input_start=4, pin_bytes=64, storage=512, view="completed_prefix")
    source_mode = entry(
        table, evidence, "project-span-helper" if links else "project-helper", keys, links, data
    )

    def project(t, frame, ids=keys, ent=links):
        return selected(t, "row_projector", frame, *map(str.encode, ids), source_mode, "".join(ent).encode())

    actual = project(trace, data)
    expected = span(links) if links else FRAMES[role]
    assert actual == expected
    assert trace.windows[0][0] == 0 and len(trace.windows) == 8 and trace.windows[-1][1] == len(data)
    assert all(a[1] == b[0] for a, b in zip(trace.windows, trace.windows[1:]))

    def chunks(out):
        (result,) = [v for target, v in trace.vectors if target is out]
        return result

    record = dict(
        input=digest(data),
        keys=keys,
        links=links,
        windows=trace.windows,
        projection=ordered(chunks(actual), expected),
    )
    if links:
        result = selected(trace, "rewrite_prefix", actual, *map(str.encode, keys[:2]))
        requests = chunks(result)
        reference = expected
    else:
        reference = held.render(expected, False, 255)
        result, record["renderer"] = helper(trace, actual, keys, reference)
        requests = result.chunks
        failures(table, evidence, actual, record["renderer"])
    final = ("fn " + symbol(keys)).encode() + reference[len(b"pub fn scalar") :]
    record["published_bytes"] = ordered(requests, final)
    assert result == final
    if role in ("submitted", "stored"):
        assert digest(result) == json.loads(held.EXPECTED.read_bytes())["rust"]
    record["calls"] = dict(trace.calls)
    record["edges"] = {a + "->" + b: n for (a, b), n in trace.edges.items()}
    # Explicitly check refusal before any helper output. A body edit under
    # matching keys is instead a host receipt failure, not a frame guard.
    negatives = [(data[:-1], keys, links), (data + b"x", keys, links)]
    for i in range(3):
        negatives.append((data, keys[:i] + ("0" * 64,) + keys[i + 1 :], links))
    if links:
        negatives.append((data, keys, links[2:] + links[:2]))
    for frame, ids, ent in negatives:
        assert not project(Trace(table, evidence), frame, ids, ent)
    return record, final, negatives


def compare(stages, case, expected, negatives):
    _, keys, data, links = case
    command = (
        "project-emitter"
        if case[0] == "renderer_control"
        else "project-span-helper" if links else "project-helper"
    )
    observed = []
    for stage in stages:
        for wire, ids, ent in [(data, keys, links), *negatives]:
            p = subprocess.run(
                [stage, command, *ids, *ent], input=wire, capture_output=True, timeout=15, env={}
            )
            valid = (wire, ids, ent) == (data, keys, links)
            assert (p.returncode, p.stdout, p.stderr) == ((0, expected, b"") if valid else (1, b"", b"")), (
                case[0],
                stage,
                p.stderr,
            )

            if valid:
                observed.append(p.stdout)
    assert len(observed) == 2 and observed[0] == observed[1]
    return observed[-1]


def transfer(tables, evidence):
    def binding(pkg, name, pin):
        t = tables[pkg]
        (row,) = [
            r
            for r in t["bindings"].values()
            if t["interfaces"][r["interfaceHash"]]["name"] == name
            and (r["arch"], r["os"]) == ("x86_64", "linux")
        ]
        assert row["implHash"] == pin and row["versionHash"] == graph.VERSIONS[pkg]
        return t["functions"][pin]["semanticBody"]["body"]

    pin = "2c724c22bc2c1b0e48ad24d7bbf36fb94833b1d5138b0e61159c918540cf0e97"
    assert any(
        c["callee_impl_hash"] == pin and c["required_contract_hash"] == graph.EMPTY
        for c in evidence["members"]["main"]["calls"]
    )
    loop = binding("stdlib", "stdlib.io.write_all", pin)
    assert (
        loop["kind"] == "file_write_all"
        and loop["initial_transferred"] == 0
        and loop["length_parameter"] == 1
    )
    assert loop["guard"] == "transferred_lt_length"
    assert loop["operands"] == [
        dict(exclusive_file_parameter=0),
        dict(shared_suffix_parameter=1, start="transferred"),
    ]
    assert loop["branches"] == [
        "advance_by_count",
        "retry_interrupted",
        "return_cause_and_transferred",
        "complete",
    ]
    writer = "e32eed431d29857f2a603bb43421e1baabb931b4c11659e1b3b53b5214abbd52"
    assert loop["writer"]["reference"] == dict(impl_hash=writer, required_contract_hash=graph.EMPTY)
    stmt = tables["stdlib"]["functions"][writer]["semanticBody"]["body"]
    assert (
        stmt["kind"] == "file_write" and stmt["write"]["reference"]["qualified_interface"] == "syscalls.write"
    )
    assert stmt["exits"] == ["empty_request", "invalid_access", "errno", "write_zero", "bytes"]
    assert dict(values=[-4], variant="Interrupted") in stmt["errno"]
    syscall = "65e6369cadcce500030242b786c7380541fe5cc3064e6feb1703dd655ea2f97c"
    binding("syscalls", "syscalls.write", syscall)
    q = (Path(__file__).with_name("fixtures") / "compiler_transfer_step.smt2").read_text()
    return dict(
        loop=pin,
        writer=writer,
        syscall=syscall,
        proof=solve(
            [
                (q, "unsat"),
                (q.replace("Int transferred)", "Int 0)", 1), "sat"),
                (q.replace("count) transferred))", "count) (+ 1 transferred)))"), "sat"),
                (q.replace("aborted-at () Int transferred", "aborted-at () Int 0"), "sat"),
            ]
        ),
    )


def renderer_control(table, evidence):
    """Existing project-emitter comparison only. Historical bytes are inert."""
    path = Path(__file__).with_name("fixtures") / "bootstrap_rust_compiller"
    fn = (path / "functions.json").read_bytes()
    sig = (path / "function_signatures.json").read_bytes()
    assert digest(fn) == "78cd654d0a141cdd00654cd9d0d4e471d674324a789708e8042b443d9eb9c443"
    assert digest(sig) == "7fd605be8913a77cf64808e65e7f2ce9051455c5537cb7cff991073c4b852375"
    pin = "bcf4453a3eca6a08e1cc5c336988377bc51d65a74c604afac9c72e1bb15a6ae3"
    (row,) = [r for r in json.loads(fn) if r["implHash"] == pin]
    keys, wire = source_frame(
        {
            "functions": {pin: row},
            "function_signatures": {r["functionSignatureHash"]: r for r in json.loads(sig)},
        },
        pin,
    )
    links = tuple(graph.VERSIONS[n] for n in ("builtin", "stdlib"))
    src = row["canonicalBody"].encode()
    assert len(wire) < 12289
    source_mode = entry(table, evidence, "project-emitter", keys, links, wire)

    def emit(t, data, ids, refs):
        return selected(t, "row_projector", data, *map(str.encode, ids), source_mode, "".join(refs).encode())

    t = Trace(table, evidence)
    out = emit(t, wire, keys, links)
    # Independent token search over the complete input. Skip quoted tokens
    # atomically, then substitute only outside those spans.
    replace = {
        b"stdlib::extend_from_slice(output, ": b"output.extend_from_slice(",
        b"stdlib::to_vec(": b"bytes_to_vec(",
        b"slice::len(input)": b"input.len()",
        b"Usize": b"usize",
    }
    quoted = rb""""(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*' """
    pattern = quoted.rstrip() + b"|" + b"|".join(map(re.escape, replace))
    expected = b"fn bytes_to_vec(bytes: &[u8]) -> Vec<u8> { bytes.to_vec() }\npub fn emit(input: &[u8], helper: bool, callee_arity: u8) -> Vec<u8> "
    expected += re.sub(pattern, lambda m: replace.get(m[0], m[0]), src)
    assert out == expected
    (parts,) = [v for target, v in t.vectors if target is out]
    neg = [
        (wire, keys, links[::-1]),
        (wire[:-1], keys, links),
        (wire.replace(b"0123456789abcdef", b"0123456789abcde0", 1), keys, links),
    ]
    for args in neg:
        assert not emit(Trace(table, evidence), *args)
    return (
        ("renderer_control", keys, wire, links),
        dict(input=digest(wire), published_bytes=ordered(parts, expected)),
        expected,
        neg,
    )


def rejected(fn):
    try:
        fn()
    except AssertionError:
        return
    raise AssertionError("mutation survived")


def controls(table, evidence, guard):
    # The ledger and closed receipts must fail before any execution.
    for role, field in [
        ("scan", "query_digest"),
        ("validator", "linked_digest"),
        ("render_reserved", "linked_digest"),
        ("row_projector", "implementation"),
    ]:
        wrong = deepcopy(evidence)
        assert field in wrong["members"][role]
        wrong["members"][role][field] = "0" * 64
        rejected(lambda: validate(wrong))
    for field in ("version", "query", "signature", "contract"):
        wrong = dict(guard[0], **{field: "0" * 64})
        rejected(lambda: list(cases(table, evidence, (wrong, *guard[1:]))))
    # Independently falsify the composition after identity checks, in memory
    # only. Never send these synthetic ASTs or their products to a compiler.
    subject = next(cases(table, evidence, guard))
    for name, edit in [
        ("project_helper", lambda b: b["writes"].__setitem__(1, "contract")),
        (
            "row_projector",
            lambda b: b["statements"][21]["value"]["arguments"][1]["elements"][1]["index"].update(value="1"),
        ),
        ("render_reserved", lambda b: b["statements"][5]["initializer"]["bytes"].__setitem__(0, 49)),
    ]:
        pin = evidence["members"][name]["implementation"]
        row = deepcopy(table["functions"][pin])
        edit(row["semanticBody"]["body"])
        wrong = dict(table, functions={**table["functions"], pin: row})
        rejected(lambda: compose(wrong, evidence, subject))


def validate(evidence):
    assert digest(json.dumps(evidence, sort_keys=True).encode()) == LEDGER


def replay(table, evidence, guard, io):
    validate(evidence)
    controls(table, evidence, guard)
    traces = {}
    outputs = []
    for case in cases(table, evidence, guard):
        record, text, negative = compose(table, evidence, case)
        traces[case[0]] = record
        outputs.append((case, text, negative))
    case, record, text, negative = renderer_control(table, evidence)
    outputs.append((case, text, negative))
    return (
        dict(
            ledger=LEDGER,
            compiler=evidence["version"],
            input=guard[0],
            transfer=io,
            append=append_step(),
            traces=traces,
            renderer_control=record,
        ),
        outputs,
    )


def native(work, root, outputs):
    # Only the already selected five helper definitions are linked. The
    # historical control result never enters this translation unit.
    expected = json.loads(held.FIXTURE.read_bytes())
    assert json.loads((root / "selfbuild.json").read_bytes()) == expected
    assert digest((root / "owned.rs").read_bytes()) == expected["owned"]
    assert digest((root / "runtime.rs").read_bytes()) == expected["runtime"]
    assert digest((root.parent / "stage1.rs").read_bytes()) == expected["seed"]
    stages = [root / "stage1", root / "stage2"]
    names = {}
    for case, text, negatives in outputs:
        actual = compare(stages, case, text, negatives)
        role = case[0]
        if role in ("submitted", "renderer_control"):
            continue
        names[role] = symbol(case[1])
        (work / (role + ".rs")).write_bytes(actual)
    driver = Path(__file__).with_name("fixtures") / "compiler_composition_oracle.rs"
    body = driver.read_text()
    for role, name in names.items():
        body = body.replace("SELECTED_" + role, name)
    (work / "oracle.rs").write_text(body)
    subprocess.run(
        [
            os.environ.get("RUSTC", "rustc"),
            "--edition=2021",
            "--target=x86_64-unknown-linux-gnu",
            "-C",
            "overflow-checks=yes",
            "-C",
            "opt-level=0",
            "oracle.rs",
            "-o",
            "oracle",
        ],
        cwd=work,
        check=True,
        timeout=90,
    )
    assert held.run([work / "oracle"], work) == b""


def main():
    if not __debug__:
        raise RuntimeError("assertions required")
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("server", "selfbuild", "work"):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    server = args.server.resolve(strict=True)
    root = args.selfbuild.resolve(strict=True)
    work = args.work.resolve()
    work.mkdir()
    build = json.loads((root.parent / "build.json").read_bytes())
    results = []
    for backend in ("file", "sqlite"):
        path = work / backend
        path.mkdir()
        table, evidence, io = collect(server, path, backend, build)
        guard = independent(server, path, backend)
        results.append(replay(table, evidence, guard, io))
    assert results[0] == results[1]
    record, outputs = results[0]
    check_record(record)
    native(work, root, outputs)
    (work / "composition.json").write_text(json.dumps(record, sort_keys=True, indent=2) + "\n")


def check_record(record):
    assert (
        digest(json.dumps(record, sort_keys=True).encode())
        == "96d5aca80959b717b1d69e22985d60f78d71adf221850856f22869fdc5a5b264"
    )


if __name__ == "__main__":
    main()
