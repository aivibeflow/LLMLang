"""Replay the bounded callable path on three freshly verified scalar publications."""

import argparse
import json
import os
from pathlib import Path
import re
import subprocess

from current_compiler_composition_e2e import ordered, solve, append_step
from current_compiler_widths_e2e import CURRENT, RECEIPT, archived_function_rows
from current_verified_scalar_e2e import ADAPTER, check, digest, PACKAGE, OTHER

FIX = Path(__file__).with_name("fixtures")
MAIN = "44a576484edf27d873af343bbecd606148f94f671c6a5f1b2936f7589ab6c233"
BRANCH = "79999071a38e2aaef5e4a7aa4f87d7f44a38c17fd01caca80219f676990f79a4"
SERVER = ADAPTER.parents[1]
PINS = {
    "verified_scalar.rs": "4aec809f0e134d00acb2fabae26a8a86980c0c546df118e95f43425c94995d68",
    "verified_scalar/adapter.rs": "2d59dac5e3a0ba5f614f3d8a92478b17f5ffb60d81d82b97ae2d4ce684c9763f",
    "verified_scalar/unit.rs": "ef0a9b6b008acb37d7d6d67a300abfe3475cf6f2f1f3e3639586f4fea98a191b",
    "verified_scalar/channel.rs": "f95bc6fb13cc0762a237f66a4b498b994efb6b50e8a83d2920ba088e425655d3",
    "bootstrap_callable_abi.rs": "f785d446dfe98ae1b76d5d8ffe70a7c5ca7bd7a268e3247ba872b0dfd53c2a66",
    "bootstrap_package_entry.rs": "e5c9afab6a130079464ae49a1dd0e39863ea7c5c545b1c19b21da86ab4248ba2",
}
# Independent fixture specification. "sub" denotes a checked difference.
UNITS = {
    PACKAGE: (
        "held",
        dict(
            byte_step=("U8", "left", "sub"),
            signed_high=("I32", "right", "left"),
            step_reverse=("U8", "byte_step", None),
            wide_gap=("U64", "sub", "sub"),
        ),
    ),
    OTHER: ("published-ordered_gap", dict(gap=("U64", "sub", "right"), reverse=("U64", "gap", None))),
    "replacement": (
        "replacement/published-ordered_gap",
        dict(gap=("U64", "sub", "left"), reverse=("U64", "gap", None)),
    ),
}


def field(x):
    if isinstance(x, str):
        x = x.encode()
    return len(x).to_bytes(2, "little") + x


def lexical(text, frame, stream):
    # Independent maximal words, literal hash atom and single punctuation.
    tokens = list(re.finditer(r'"[a-f0-9]{64}"|[a-zA-Z0-9_]+|[-():,;{}<>]', text))
    assert "".join(t.group() for t in tokens) == text.replace(" ", "")
    return [f"{frame}:{stream}:{t.start()}:{t.end()}:{t.group()}".encode() for t in tokens]


def reference(work, label, result):
    directory, spec = UNITS[label]
    e = result["evidence"]
    package = e["package"]
    assert package == (PACKAGE if label == PACKAGE else OTHER)
    assert e["input_status"] == "VERIFIED" and e["compiler_status"] == "unchecked"
    assert e["target"] == "linux-x86_64"
    rows = archived_function_rows(work / directory / "checkout" / package)
    bindings = {b["impl_hash"]: b["interface_hash"] for b in e["bindings"].values()}
    (edge,) = [o for o in e["obligations"].values() if o["kind"] == "call_compatibility"]
    if label == PACKAGE:
        pins = {k: r["implementation"] for k, r in json.loads(RECEIPT.read_bytes())["members"].items()}
    else:
        pins = dict(gap=edge["callee_impl_hash"], reverse=edge["caller_impl_hash"])
    assert rows.keys() == bindings.keys() == set(pins.values())
    proof = digest(json.dumps(e, sort_keys=True, separators=(",", ":")).encode())
    head = b"".join(
        map(
            field,
            [package, e["compiler"], e["version"], e["snapshot"], proof, e["profile"], bytes([len(spec)])],
        )
    )
    parts = []
    tokens = []
    members = []
    for role, (width, yes, no) in sorted(spec.items()):
        p = pins[role]
        sig, bh, contract, arch, system, body = rows[p]
        assert not arch and not system
        signature = f"(left: {width}, right: {width}) -> {width}"
        ty = width.lower()
        header = (
            f"pub fn llmlang_source_{p}(v_left:{ty},v_right:{ty},)->core::result::Result<{ty},LlmlangError>"
        )
        auth = b"\1"
        if no is None:
            target = pins[yes]
            required = rows[target][2]
            assert edge["caller_impl_hash"] == p and edge["callee_impl_hash"] == target
            assert edge["caller_required_contract_hash"] == required and rows[target][0] == sig
            tag = {"U8": 3, "I32": 1, "U64": 6}[width]
            auth += (target + required).encode() + bytes([tag, 2, tag, tag]) + bytes(110)
            source = f'{{ return call("{target}", "{required}", right, left); }}'
            output = f"return Ok(llmlang_source_{target}(v_right,v_left)?);"
        else:

            def expr(side, a, b):
                if side != "sub":
                    return side, "v_" + side
                return (
                    f"({a} - {b})",
                    f"(((v_{a}).checked_sub(v_{b}).ok_or(LlmlangError::ArithmeticOverflow)?))",
                )

            y, ry = expr(yes, "right", "left")
            n, rn = expr(no, "left", "right")
            source = f"{{ if (left < right) {{ return {y}; }} return {n}; }}"
            output = f"if ((v_left<v_right)){{return Ok({ry});}}return Ok({rn});"
        assert source == body
        frame = 1 + 4 * len(parts)
        tokens.extend(lexical(signature, frame, 0) + lexical(body, frame, 1))
        parts.append((header + "{" + output + "}").encode())
        members.append(
            [
                package + "." + role,
                p,
                contract,
                bindings[p],
                sig,
                bh,
                signature,
                digest(body.encode()),
                body,
                auth,
            ]
        )

    def packet(ms):
        return head + b"".join(field(f) for row in ms for f in row)

    data = packet(members)
    assert digest(data) == result["unit_digest"]
    expected = b"".join(parts)
    assert expected == result["rust"].encode()
    bad = [packet(members[::-1]), packet(members[:-1]), data + b"!", head + packet(members)]
    (caller,) = [i for i, m in enumerate(members) if len(m[-1]) > 1]

    def change(i, k, value):
        ms = [r[:] for r in members]
        ms[i][k] = value
        if k == 8:
            ms[i][7] = digest(value.encode())
        bad.append(packet(ms))

    auth = members[caller][-1]
    for j in range(len(auth)):
        change(caller, 9, auth[:j] + bytes([auth[j] ^ 1]) + auth[j + 1 :])
    change(caller, 9, auth[:-1])
    change(caller, 9, auth + auth[1:])
    change(caller, 8, members[caller][8].replace("right, left", "left, right"))
    change(caller, 8, members[caller][8].replace('"', "", 1))
    change(caller, 6, "(left: I32, right: I32) -> I32")
    change(0, 8, members[0][8].replace("<", "<="))
    change(0, 1, members[1][1])
    return [data, expected, b"\0".join(tokens), b"".join(map(field, bad))], dict(
        packet=len(data),
        tickets=1,
        mutations=len(bad),
        tokens=len(tokens),
        members=ordered(parts, expected),
        unit=result["unit_digest"],
    )


def instrument(work):
    for path, pin in PINS.items():
        assert digest((SERVER / path).read_bytes()) == pin
    source = archived_function_rows(CURRENT)[MAIN][-1]
    assert digest(source.encode()) == "7b51a8eab4d6db83a48d53dad0e94adf18317acc9cdd58f73d71a2ad6f850549"
    branch = source.split(" if slice :: len (args) == 4")[0]
    assert digest(branch.encode()) == BRANCH
    # Mutate the actual named branch, leaving the adapter and oracle intact.
    changes = [
        ('b").checked_sub("', 'b").checked_add("'),
        ('b").ok_or(LlmlangError::ArithmeticOverflow)?"', 'b").ok_or(LlmlangError::InvalidInput)?"'),
        ("frame += 4", "frame += 8"),
        ("byte += 1", "byte += 2"),
        (
            "& contract [1 .. 65] != & authority [ticket + 64 .. ticket + 128]",
            "& contract [1 .. 65] == & authority [ticket + 64 .. ticket + 128]",
        ),
        (
            "tokens [stream] [counts [stream]] = & input [start .. at]",
            "tokens [stream] [counts [stream]] = & input [start .. at - 1]",
        ),
    ]
    variants = []
    for i, (needle, bad) in enumerate(changes):
        assert branch.count(needle) == 1
        variants.append(f"fn mutant{i}(args:&[Vec<u8>])->i32 " + branch.replace(needle, bad) + " 1 }")
    variants.append(
        "const MUTANTS:[fn(&[Vec<u8>])->i32;6]=[mutant0,mutant1,mutant2,mutant3,mutant4,mutant5];"
    )
    (work / "mutants.rs").write_text("\n".join(variants))
    for marker, record in [
        (
            "tokens [stream] [counts [stream]] = & input [start .. at] ;",
            'tokens.push(format!("{frame}:{stream}:{start}:{at}:{}",std::str::from_utf8(tokens[stream][counts[stream]]).unwrap()).into_bytes())',
        ),
        ("let handled = explicit_match && at == expression_start ;", "tickets.push(ticket)"),
        ("let chunk = pieces [piece] ;", "chunks.push(chunk.to_vec())"),
    ]:
        assert branch.count(marker) == 1, marker
        branch = branch.replace(marker, marker + " STATE.with_borrow_mut(|s| s." + record + "); ")
    (work / "branch.rs").write_text("fn branch(args:&[Vec<u8>])->i32 " + branch + " 1 }")
    host = (SERVER / "verified_scalar.rs").read_text()
    checker = host[host.index("fn check_output(") :].split("\n}")[0] + "\n}"
    (work / "checker.rs").write_text(
        f'#[path={json.dumps(str(ADAPTER.with_name("unit.rs")))}] mod unit;\n' + checker
    )
    (work / "probe.rs").write_bytes((FIX / "compiler_scalar_probe.rs").read_bytes())


def replay(work, log):
    instrument(work)
    results = json.loads((work / "results.json").read_bytes())
    evidence = {}
    main = "fn main(){"
    for name in UNITS:
        inputs, evidence[name] = reference(work, name, results[name])
        main += "probe("
        for i, value in enumerate(inputs):
            path = work / f"{name}-{i}.bin"
            path.write_bytes(value)
            main += f'include_bytes!("{path.name}"),'
        main += ");"
    (work / "fixtures.rs").write_text(main + "}")
    deps = {
        r["target"]["name"]: Path(r["filenames"][0])
        for r in map(json.loads, log.read_text().splitlines())
        if r["reason"] == "compiler-artifact"
    }
    sha = deps["sha2"]
    subprocess.run(
        [
            os.getenv("RUSTC", "rustc"),
            "--edition=2021",
            "--target=x86_64-unknown-linux-gnu",
            "--extern",
            "sha2=" + str(sha),
            "-L",
            "dependency=" + str(sha.parent),
            "probe.rs",
        ],
        cwd=work,
        check=True,
    )
    lines = subprocess.check_output([work / "probe"], cwd=work, timeout=90).splitlines()
    for name, line in zip(UNITS, lines, strict=True):
        evidence[name]["pieces"] = ordered(
            [bytes.fromhex(s) for s in line.decode().split()], results[name]["rust"].encode()
        )
    evidence["proofs"] = dict(
        selection=[selection(n) for n in range(2, 5)],
        lowering=lowering(),
        release=release(),
        append=append_step(),
    )
    return evidence


def selection(n):
    # Equality abstraction: integers stand for whole fixed-length implementation,
    # contract and ABI fields. Positions are sorted by distinct public names.
    rows = range(n)
    program = ["(set-logic QF_LIA)"]
    for k in ["key", "required", "abi", "caller"] + [
        f"{field}{i}" for i in rows for field in ("p", "c", "a", "name")
    ]:
        program.append(f"(declare-const {k} Int)")
    program.append("(assert (distinct " + " ".join(f"p{i}" for i in rows) + "))")
    program.append("(assert (< " + " ".join(f"name{i}" for i in rows) + "))")
    program.append(f"(assert (and (<= 0 caller) (< caller {n})))")
    first = "-1"
    for i in reversed(rows):
        first = f"(ite (= key p{i}) {i} {first})"
    program.append(f"(define-fun first () Int {first})")
    for i in rows:
        program.append(f"""(define-fun valid{i} () Bool
            (and (distinct caller {i}) (= required c{i}) (= abi a{i})))""")

    def sum_cases(cases):
        return "(+ " + " ".join(f"(ite {case} 1 0)" for case in cases) + ")"

    matches = sum_cases(f"(and (= key p{i}) valid{i})" for i in rows)
    chosen = sum_cases(f"(and (= first {i}) valid{i})" for i in rows)
    # Unroll the successful launcher cursor. Every member must occur once,
    # in name order, at the offset for its four fields.
    frame = "1"
    violations = []
    for i in rows:
        violations.append(f"(distinct {frame} {1+i*4})")
        frame = f"(+ {frame} 4)"
    violations.append(f"(<= {frame} {4*n})")
    program.append(f"(assert (or (distinct {matches} {chosen}) (> {matches} 1) {' '.join(violations)}))")
    q = "\n".join(program)
    return solve(
        [
            (q, "unsat"),
            (q.replace("(+ 1 4)", "(+ 1 8)"), "sat"),
            (q.replace("(= key p0) 0", "(= key p0) -1"), "sat"),
            (q.replace("(= first 0) valid0", "(= first 0) true"), "sat"),
        ]
    )


def release(lengths=(2, 4)):
    # Correspondence to the ordered strip_prefix checks, under a successful
    # parse, process collection and UTF-8 conversion. A mismatching byte is
    # observed by exactly one member test. Unconsumed suffixes also fail.
    cases = []
    for n in lengths:
        q = """(set-logic QF_LIA)
(declare-const mismatch Int)
(declare-const received Int)
(declare-const child_ok Bool)
(declare-const snapshot_ok Bool)
(assert (and (<= 0 mismatch) (<= 0 received)))
(declare-const end0 Int)
(assert (= end0 0))
"""
        guards = []
        for i in range(n):
            q += f"(declare-const end{i+1} Int) (assert (< end{i} end{i+1}))\n"
            guards.append(
                f"(and (<= end{i+1} received) (not (and (<= end{i} mismatch) (< mismatch end{i+1}))))"
            )
        # mismatch >= endN denotes no unequal byte within the expected range.
        q += f"""(define-fun accepted () Bool
        (and child_ok snapshot_ok {' '.join(guards)} (<= received end{n})))
        (assert (distinct accepted (and child_ok snapshot_ok (= received end{n}) (>= mismatch end{n}))))"""
        cases.extend(
            [
                (q, "unsat"),
                (q.replace("child_ok snapshot_ok", "snapshot_ok", 1), "sat"),
                (q.replace(guards[-1], "true"), "sat"),
                (q.replace(f"(<= received end{n})", "true"), "sat"),
            ]
        )
    return solve(cases)


def lowering():
    # Exact mathematical inputs to emitted checked_sub. The three fixture
    # versions use I32 only for max. No signed subtraction is assumed safe.
    checks = []
    for width in (8, 64):
        q = f"""(set-logic QF_LIA)
(declare-const x Int) (declare-const y Int)
(assert (and (<= 0 x) (< x {2**width}) (<= 0 y) (< y {2**width})))
(define-fun diff () Int (ite (< x y) (- y x) (- x y)))
(assert (or (< diff 0) (>= diff {2**width}) (distinct diff (abs (- x y)))))"""
        checks.extend([(q, "unsat"), (q.replace("(- y x)", "(- x y)"), "sat")])
    # Lift the renderer's return Ok(callee(right,left)?) over an arbitrary
    # checked outcome. A value is observable only on the Ok path.
    q = """(set-logic QF_UFLIA)
(declare-fun ok (Int Int) Bool)
(declare-fun value (Int Int) Int)
(declare-fun error (Int Int) Int)
(declare-const left Int) (declare-const right Int)
(define-fun x () Int right) (define-fun y () Int left)
(define-fun success () Bool (ok x y))
(define-fun payload () Int (ite success (value x y) (error x y)))
(assert (or (distinct success (ok right left))
    (distinct payload (ite (ok right left) (value right left) (error right left)))))"""
    return solve(
        checks
        + [
            (q, "unsat"),
            (q.replace("Int right)", "Int left)"), "sat"),
            (q.replace("(error x y)", "0"), "sat"),
        ]
    )


def main():
    if not __debug__:
        raise RuntimeError("enable assertions")
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ["server", "frozen", "cargo_log", "output"]:
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    work = args.output.resolve()
    work.mkdir(parents=True)
    check(args.server.resolve(strict=True), args.frozen.resolve(strict=True), work)
    evidence = replay(work, args.cargo_log.resolve(strict=True))
    (work / "composition.json").write_text(json.dumps(evidence, indent=2, sort_keys=True) + "\n")
    print(json.dumps(evidence, sort_keys=True))


if __name__ == "__main__":
    main()
