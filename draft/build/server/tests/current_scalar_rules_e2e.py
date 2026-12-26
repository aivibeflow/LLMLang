"""Finite rule proof and fresh compiler checks for the admitted v2 scalar grammar."""

import argparse
import json
import os
import subprocess
from pathlib import Path
from itertools import product
import current_scalar_composition_e2e as fixed
from current_verified_scalar_e2e import (
    EMIT,
    ERROR_ABI,
    apply,
    build,
    clean_git_package,
    create,
    digest,
    environment,
    public_function,
    publish,
    run,
    session,
    verify,
)

NAME = "scalar_choices"
# The externally first member calls a later definition. The signed result
# observes argument order even on the extrema. No signed subtraction.
FRESH = {"choose": ("I32", "left", "left"), "floor": ("U8", "left", "right"), "back": ("I32", "choose", None)}


def signature(ty):
    return f"(left: {ty}, right: {ty}) -> {ty}"


def publish_new(server, work):
    with session(server, work / "author") as client:
        ws = create(client, NAME)
        pins = {}
        for role, (ty, a, b) in FRESH.items():
            if b is None:
                source = f'{{ return call("{pins[a]}", "{required}", right, left); }}'
                predicates = ["result == right"]
            else:
                source = f"{{ if left < right {{ return {a}; }} return {b}; }}"
                predicates = [f"left >= right or result == {a}", f"left < right or result == {b}"]
            ops = [
                dict(
                    op="put_contract",
                    id="plain",
                    rules=[dict(kind="ensures", predicate=p) for p in predicates],
                ),
                *public_function(NAME, role, signature(ty), source),
            ]
            ws = apply(client, ws, role, ops)
            pins[role] = ws["identities"][role]
            if role == "choose":
                required = ws["identities"]["plain"]
        r = verify(client, ws)["report"]["report"]
        assert r["status"] == "VERIFIED" and len(r["checks"]) == 3
        assert r["calls"] == [
            dict(
                caller_impl_hash=pins["back"],
                callee_impl_hash=pins["choose"],
                required_contract_hash=required,
            )
        ]
        pub = publish(client, ws)
        return pins, pub["version_hash"], clean_git_package(work / "published", pub)


TYPES = {"U8": (8, 3), "U64": (64, 6), "I32": (32, 1)}
OPTIONS = ("left", "right", "sub")


def template(ty, key, yes, no, required=None):
    # Typed meta-variables. Call sites have one target and no other operands.
    t = ty.lower()
    header = f"pub fn llmlang_source_{key}(v_left:{t},v_right:{t},)->core::result::Result<{t},LlmlangError>"
    if no is None:
        assert required
        body = f'{{ return call("{yes}", "{required}", right, left); }}'
        emitted = f"return Ok(llmlang_source_{yes}(v_right,v_left)?);"
    else:

        def operand(code, a, b):
            if code == "sub":
                return (
                    f"({a} - {b})",
                    f"(((v_{a}).checked_sub(v_{b}).ok_or(LlmlangError::ArithmeticOverflow)?))",
                )
            assert code in OPTIONS[:2]
            return code, "v_" + code

        y, take = operand(yes, "right", "left")
        n, skip = operand(no, "left", "right")
        body = f"{{ if (left < right) {{ return {y}; }} return {n}; }}"
        emitted = f"if ((v_left<v_right)){{return Ok({take});}}return Ok({skip});"
    return body, (header + "{" + emitted + "}").encode()


def fresh(server, frozen, work):
    env = environment(server, frozen)
    pins, version, path = publish_new(server, work)
    assert version == "27ae1c2c751287bbc23fe25212bb9e9ad18a0d800ce744a34f9035f90441f7c7"
    for stage in ("stage1", "stage2"):
        image = (frozen / stage).read_bytes()
        assert all(p.encode() not in image for p in pins.values())
    rows = fixed.archived_function_rows(path)
    assert set(rows) == set(pins.values())
    parts = []
    for role, (ty, a, b) in sorted(FRESH.items()):
        pin = pins[role]
        body, part = template(ty, pin, pins.get(a, a), b, rows[pins["choose"]][2])
        assert rows[pin][-1] == body
        parts.append(part)
    expected = b"".join(parts)
    base = None
    for backend in ("file", "sqlite"):
        for stage in ("stage1", "stage2"):
            with session(server, work / backend, backend, env=env) as c:
                if stage == "stage1":
                    assert c.call("import_package", dict(path=str(path)))["version_hash"] == version
                req = dict(
                    package_name=NAME, expected_version_hash=version, target="linux-x86_64", stage=stage
                )
                if base:
                    req["expected_unit_digest"] = base["unit_digest"]
                result = c.call(EMIT, req)
                assert result["rust"].encode() == expected and result["rust_sha256"] == digest(expected)
                assert result.pop("stage_sha256") == env["LLMLANG_VERIFIED_" + stage.upper() + "_SHA256"]
                stats = result.pop("cache_stats")["verdicts"]
                assert stats == ({"hits": 0, "misses": 3} if stage == "stage1" else {"hits": 3, "misses": 0})
                assert (
                    result["evidence"]["input_status"] == "VERIFIED"
                    and len(result["evidence"]["obligations"]) == 7
                )
                if base:
                    assert base == result
                base = result
                for name in ("expected_unit_digest", "expected_version_hash"):
                    assert "rust" not in c.call(EMIT, dict(req, **{name: "0" * 64}), succeeds=False)
    assert environment(server, frozen) == env
    driver = f"""
fn main(){{
    for x in [i32::MIN,-1,0,1,i32::MAX] {{
        for y in [i32::MIN,-1,0,1,i32::MAX] {{
            assert_eq!(llmlang_source_{pins['back']}(x,y),Ok(y));
            assert_eq!(llmlang_source_{pins['choose']}(x,y),Ok(x));
        }}
    }}
    for x in 0..=u8::MAX {{ for y in 0..=u8::MAX {{
        assert_eq!(llmlang_source_{pins['floor']}(x,y),Ok(x.min(y)));
    }} }}
}}
"""
    binary = build(work, "choices", ERROR_ABI + expected + driver.encode(), 0)
    assert run([binary], work) == b""
    return dict(version=version, unit=base["unit_digest"], pins=pins, output=fixed.ordered(parts, expected))


def specimen(ty, y, n, caller):
    # Two alpha-renamings include maximal pin aliasing with the contract
    # and 16 distinct hex digits repeated. Only implementations must differ.
    leaf, client, contract = (
        ("0" * 64, "f" * 64, "0" * 64) if caller == 0 else ("0123456789abcdef" * 4, "1" * 64, "f" * 64)
    )
    tag = TYPES[ty][1]
    authority = b"\1" + (leaf + contract).encode() + bytes([tag, 2, tag, tag]) + bytes(110)
    profile = "verified-scalar/v2/linux-x86_64/portable/import-free/ticket242"
    fields = [
        "local",
        "6efa9576f5f6ed87c30d1c502cf2dcfdd7236d65b305af57d66b31629b890704",
        leaf,
        client,
        contract,
        profile,
        b"\2",
    ]
    tokens = []
    parts = []
    cuts = 0
    for i in range(2):
        key = client if i == caller else leaf
        body, part = template(ty, key, leaf, None, contract) if i == caller else template(ty, key, y, n)
        sig = signature(ty)
        fields.extend(
            [
                "local." + str(i),
                key,
                contract,
                key,
                key,
                key,
                sig,
                digest(body.encode()),
                body,
                authority if i == caller else b"\1",
            ]
        )
        for stream, s in enumerate((sig, body)):
            tokens.extend(partition(s, 1 + 4 * i, stream))
            cuts += len(s)
        parts.append(part)
    return b"".join(map(fixed.field, fields)), b"".join(parts), b"\0".join(tokens), cuts


def partition(text, frame, stream):
    # An explicit partition including the scanner's skipped spaces.
    # The punctuation alternatives for -, < and > have single-byte
    # transitions only because these exact productions exclude =, <<, >>.
    at = 0
    result = []
    for item in fixed.lexical(text, frame, stream):
        _, _, start, end, token = item.decode().split(":", 4)
        start, end = int(start), int(end)
        assert at <= start < end <= len(text) <= 512 and text[at:start] == " " * (start - at)
        assert token == text[start:end]
        after = text[end : end + 1]
        if token.startswith('"'):
            assert len(token) == 66 and token[-1] == '"' and set(token[1:-1]) <= set("0123456789abcdef")
        elif token[0].isalpha():
            assert token in (*TYPES, "if", "left", "right", "call", "return")
            assert token.isalnum() and not after.isalnum() and after != "_"
        else:
            assert len(token) == 1 and token in "():,;{}-<>"
            if token in "-<>":
                assert after not in ("=", token)
        result.append(item)
        at = end
    assert at == len(text) and len(result) < 24576
    return result


def slot_form(part):
    # A free concatenation of literal bytes and two formal parameters.
    # No K or T occurs in a literal of this output grammar.
    return "".join(chr(b) if b in b"KT" else f"{b:02x}" for b in part)


def exercise(work, log):
    fixed.instrument(work)
    branch = (work / "branch.rs").read_text()
    marker = "let chunk = pieces [piece] ;"
    assert branch.count(marker) == 1
    observe = """if !chunk.is_empty() && OBSERVE.get() {
        if chunk.len()==64 {
        let first=args[frame].as_ptr()==chunk.as_ptr();
        let second=args[frame+2].as_ptr().wrapping_add(15)==chunk.as_ptr();
        assert!(first ^ second);
        print!("{}{}",if first { "K" } else { "T" },frame);
        } else {
            for b in chunk {print!("{b:02x}");}
        }
    }"""
    assert len('{ return call("') == 15
    (work / "branch.rs").write_text(branch.replace(marker, marker + observe))
    rust = (work / "probe.rs").read_text().split("fn probe(")[0]
    rust += (fixed.FIX / "compiler_scalar_rules.rs").read_text()
    rust += "fn main(){vocabulary();"
    cuts = 0
    equations = []
    for i, (ty, y, n, caller) in enumerate(product(TYPES, OPTIONS, OPTIONS, (0, 1))):
        packet, expected, lex, k = specimen(ty, y, n, caller)
        cuts += k
        leaf = slot_form(template(ty, "K", y, n)[1])
        call = slot_form(template(ty, "K", "T", None, "C")[1])

        def instantiate(term, frame):
            return term.replace("K", f"K{frame}").replace("T", f"T{frame}")

        equations.append(
            instantiate(call, 1) + instantiate(leaf, 5)
            if caller == 0
            else instantiate(leaf, 1) + instantiate(call, 5)
        )
        rust += "rule("
        for j, b in enumerate((packet, expected, lex)):
            path = work / f"rule-{i}-{j}"
            path.write_bytes(b)
            rust += f'include_bytes!("{path.name}"),'
        rust += str(caller) + ");\n"
    (work / "rules.rs").write_text(rust + "}")
    sha = next(
        Path(r["filenames"][0])
        for r in map(json.loads, log.read_text().splitlines())
        if r["reason"] == "compiler-artifact" and r["target"]["name"] == "sha2"
    )
    subprocess.run(
        [
            os.getenv("RUSTC", "rustc"),
            "--edition=2021",
            "--target=x86_64-unknown-linux-gnu",
            "--extern",
            "sha2=" + str(sha),
            "-L",
            "dependency=" + str(sha.parent),
            "rules.rs",
        ],
        cwd=work,
        check=True,
    )
    lines = subprocess.check_output([work / "rules"], cwd=work, timeout=90).decode().splitlines()
    assert lines == equations
    return dict(prefixes=cuts, templates=digest("\n".join(lines).encode()))


def arithmetic():
    # Compare the translated checked operator (wrapped machine result and
    # overflow flags) with subtraction widened by one bit before narrowing.
    queries = []
    for ty, y, n in product(TYPES, OPTIONS, OPTIONS):
        w = TYPES[ty][0]
        signed = ty == "I32"
        ext = "sign_extend" if signed else "zero_extend"
        cmp = "bvslt" if signed else "bvult"
        bit = f"(_ extract {w-1} {w-1})"
        q = f"""(set-logic QF_BV)
(declare-const l (_ BitVec {w})) (declare-const r (_ BitVec {w}))
(define-fun sign ((x (_ BitVec {w}))) (_ BitVec 1) ({bit} x))
(define-fun wide ((x (_ BitVec {w}))) (_ BitVec {w+1}) ((_ {ext} 1) x))
(define-fun choose () Bool ({cmp} l r))
(define-fun spec () Bool ({cmp} (wide l) (wide r)))
"""

        def expr(code, a, b):
            if code != "sub":
                x = code[0]
                return x, "false", f"(wide {x})"
            value = f"(bvsub {a} {b})"
            bad = (
                f"(and (distinct (sign {a}) (sign {b})) (distinct (sign {value}) (sign {a})))"
                if signed
                else f"(bvult {a} {b})"
            )
            return value, bad, f"(bvsub (wide {a}) (wide {b}))"

        take = expr(y, "r", "l")
        skip = expr(n, "l", "r")
        value, bad, target = [
            f"(ite {guard} {a} {b})"
            for guard, a, b in zip(("choose", "choose", "spec"), take, skip, strict=True)
        ]
        q += f"""(define-fun actual () (_ BitVec {w}) {value})
(define-fun failed () Bool {bad})
(define-fun goal () (_ BitVec {w+1}) {target})
(define-fun narrowed () (_ BitVec {w}) ((_ extract {w-1} 0) goal))
(assert (or (distinct failed (distinct goal (wide narrowed)))
            (and (not failed) (distinct actual narrowed))))"""
        queries.append((q, "unsat"))
        if "sub" in (y, n):
            queries.append((q.replace("(bvsub ", "(bvadd ", 1), "sat"))
            if signed:
                queries.append((q.replace(f"Bool {bad})", "Bool false)"), "sat"))
    return fixed.solve(queries)


def scanner():
    # One step within an admitted token or a skipped space. Offset is the
    # cursor relative to its start. Only a quote's interior is nonliteral.
    q = """(set-logic QF_LIA)
(declare-const start Int) (declare-const extent Int)
(declare-const at Int) (declare-const n Int) (declare-const count Int)
(declare-const byte Int) (declare-const kind Int)
(assert (and (<= 0 start at) (< at (+ start extent)) (<= (+ start extent) n 512)
             (<= 0 count start) (<= 0 kind 3)))
(define-fun offset () Int (- at start))
(define-fun quoted () Bool (= kind 3))
(define-fun word () Bool (= kind 2))
(define-fun hex () Bool (or (<= 48 byte 57) (<= 97 byte 102)))
(define-fun alnum () Bool (or (<= 48 byte 57) (<= 65 byte 90) (<= 97 byte 122)))
(assert (ite quoted
  (and (= extent 66) (ite (or (= offset 0) (= offset 65)) (= byte 34) hex))
  (ite word alnum (= extent 1))))
(define-fun next () Int (+ at 1))
(define-fun stop () Bool (= next (+ start extent)))
(define-fun emitted () Int (ite (and stop (distinct kind 0)) (+ count 1) count))
(assert (or (not (< at next)) (> next (+ start extent)) (> next n)
  (distinct (- n next) (- (- n at) 1))
  (and quoted (> offset 0)
       (or (= byte 92) (< byte 32) (> byte 126) (distinct (= byte 34) stop)))
  (and word (not (or (<= 65 byte 90) (<= 97 byte 122) (<= 48 byte 57) (= byte 95))))
  (and stop (or (> emitted next) (>= emitted 24576) (distinct next (+ start extent))))))"""
    return fixed.solve(
        [
            (q, "unsat"),
            (q.replace("(+ at 1)", "at"), "sat"),
            (q.replace("(+ at 1)", "(+ at 2)"), "sat"),
            (q.replace("(<= 97 byte 102)", "(<= 92 byte 102)"), "sat"),
        ]
    )


def main():
    if not __debug__:
        raise RuntimeError("enable assertions")
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("server", "frozen", "cargo_log", "output"):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    work = args.output.resolve()
    work.mkdir(parents=True)
    proof = dict(
        arithmetic=arithmetic(),
        scanner=scanner(),
        call=fixed.lowering(),
        order=[fixed.selection(n) for n in (2, 3, 4)],
        release=fixed.release((2, 3, 4)),
    )
    cuts = exercise(work, args.cargo_log.resolve(strict=True))
    publication = fresh(args.server.resolve(strict=True), args.frozen.resolve(strict=True), work)
    report = json.dumps(dict(proof=proof, rules=cuts, publication=publication), sort_keys=True, indent=2)
    (work / "proof.json").write_text(report + "\n")
    print(report)


if __name__ == "__main__":
    main()
