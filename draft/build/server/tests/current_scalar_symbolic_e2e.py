"""Conditional independence of the pinned internal launcher on valid v2 identifiers."""

from pathlib import Path
import re
import argparse
import json
import os
import subprocess
import current_scalar_rules_e2e as rules
from current_scalar_rules_e2e import fixed, digest


def lift(work):
    original = fixed.archived_function_rows(fixed.CURRENT)[fixed.MAIN][-1].split(
        " if slice :: len (args) == 4"
    )[0]
    assert digest(original.encode()) == fixed.BRANCH
    for path, pin in fixed.PINS.items():
        assert digest((fixed.SERVER / path).read_bytes()) == pin
    # The only discriminant ranging over nonconstant bytes is the hex
    # membership test. Check the union, whose alternatives have one effect.
    digit = "match args [frame] [digit] { b'0' ..= b'9' | b'a' ..= b'f' => () , _ => return 1 , }"
    assert original.count(digit) == 1
    s = original.replace(digit, "assert!(args[frame][digit].all(|v| matches!(v,b'0'..=b'9'|b'a'..=b'f')));")
    s = re.sub(r"match (first|input \[at\]|(?:name|local|item|parameter) \[0\]) \{", r"match \1.plain() {", s)
    s = re.sub(r"match (name|token) \{", r"match concrete(\1).as_slice() {", s)
    s = re.sub(r"(authority \[[^\]]+\]) as USize", r"\1.plain() as USize", s)
    s = s.replace("abi as USize", "abi.plain() as USize").replace(
        "call_counts [ops - 1]]) as USize", "call_counts [ops - 1]]).plain() as USize"
    )
    # Byte patterns on concrete discriminants stay unchanged.
    s = re.sub(
        r"""b'(?:\\.|[^'\\])'|b"(?:\\.|[^"\\])*" """.strip(),
        lambda m: (
            m[0]
            if m[0][1] == "'" or s[m.end() :].startswith(" =>")
            else "(&const { crate::literal(*" + m[0] + ") })"
        ),
        s,
    )
    text = "fn branch(args:&[Vec<Byte>])->i32 " + s + " 1 }"
    assert digest(text.encode()) == "6740a8207584a44ffea90d119165cba25fb0e1602fb4ee94b390d774aef095fe"
    variants = [text]
    for i, (pattern, replacement) in enumerate(
        [
            (
                "let mut digit : USize = 0 ;",
                "if args[frame][0]==b'0' {return 1;} let mut digit : USize = 0 ;",
            ),
            (
                "let contract = body [at + 4] ;",
                "let contract = body [at + 4] ; if contract[1]==implementation[1]{return 1;}",
            ),
            ("pieces [used + 1] = & implementation [1 .. 65]", "pieces [used + 1] = & args [frame] [..]"),
        ]
    ):
        assert pattern in text
        variants.append(
            text.replace("fn branch(", "fn mutation" + str(i) + "(").replace(pattern, replacement, 1)
        )
    (work / "lifted.rs").write_text("\n".join(variants))
    (work / "abstract.rs").write_bytes((fixed.FIX / "compiler_symbolic_bytes.rs").read_bytes())
    for bad in ("args [1]", "args [frame + 4]", "args [frame - 1]"):
        try:
            local_frame(original.replace("args [frame]", bad, 1))
        except AssertionError:
            continue
        raise AssertionError(bad)
    return dict(lifted=digest(text.encode()), frame=local_frame(original))


def compile_probe(work):
    subprocess.run(
        [os.getenv("RUSTC", "rustc"), "--edition=2021", "-C", "overflow-checks=yes", "abstract.rs"],
        cwd=work,
        check=True,
    )


def generate(work):
    from itertools import product

    terms = []
    for ty, a, b in product(rules.TYPES, rules.OPTIONS, rules.OPTIONS):

        def form(x, y):
            body, out = rules.template(ty, "@", x, y, "$")
            tag = rules.TYPES[ty][1]
            return "Form{sig:%s,body:%s,out:%s,tag:%d}" % (
                json.dumps(rules.signature(ty)),
                json.dumps(body),
                json.dumps(out.decode()),
                tag,
            )

        terms.append("(" + form(a, b) + "," + form("#", None) + ")")
    (work / "cases.rs").write_text("fn main(){check(&[" + ",\n".join(terms) + "]);}")


def author(server, work, name, caller):
    entries = dict(metric=("U8", "right", "sub"), minimum=("U8", "left", "right"))
    if caller == "before":
        entries["ceiling"] = ("I32", "right", "left")
    entries[caller] = ("U8", "metric", None)
    pins = {}
    with rules.session(server, work / "author") as client:
        ws = rules.create(client, name)
        for role, (ty, y, n) in entries.items():
            if n is None:
                body = f'{{ return call("{pins[y]}", "{contract}", right, left); }}'
                preds = ["right >= left or result == left", "right < left or result == right - left"]
            else:
                no = "left - right" if n == "sub" else n
                body = f"{{ if left < right {{ return {y}; }} return {no}; }}"
                preds = [f"left >= right or result == {y}", f"left < right or result == {no}"]
            ops = [
                dict(op="put_contract", id="plain", rules=[dict(kind="ensures", predicate=p) for p in preds]),
                *rules.public_function(name, role, rules.signature(ty), body),
            ]
            ws = rules.apply(client, ws, role, ops)
            pins[role] = ws["identities"][role]
            if role == "metric":
                contract = ws["identities"]["plain"]
        report = rules.verify(client, ws)["report"]["report"]
        assert report["status"] == "VERIFIED" and len(report["checks"]) == len(entries)
        assert report["calls"] == [
            dict(
                caller_impl_hash=pins[caller],
                callee_impl_hash=pins["metric"],
                required_contract_hash=contract,
            )
        ]
        pub = rules.publish(client, ws)
        path = rules.clean_git_package(work / "published", pub)
    rows = fixed.archived_function_rows(path)
    assert set(rows) == set(pins.values())
    parts = []
    for role, (ty, y, n) in sorted(entries.items()):
        body, out = rules.template(ty, pins[role], pins.get(y, y), n, contract)
        assert rows[pins[role]][-1] == body
        parts.append(out)
    return pins, contract, path, pub["version_hash"], parts


def controls(client, request, state, pins):
    from bootstrap_spg_framing_e2e import frames, frame, literal, MAGIC, independent_decoder

    dump = state / "packages" / request["package_name"] / "@unified" / "bindings.dump"
    initial = dump.read_bytes()
    decode = independent_decoder()
    rows = [decode(MAGIC + b) for b in frames(initial)]
    a, b = pins["metric"].encode(), pins["minimum"].encode()
    assert all(b"".join(rows).count(p.encode()) == 1 for p in pins.values())

    # Exercise the live snapshot gate. No attempt to forge catalog/index
    # receipts. The symbolic selection checks below isolate the inner gates.
    def rewrite(pool):
        return MAGIC + b"".join(frame(literal(v), len(v), digest=bytes.fromhex(digest(v))) for v in pool)

    assert all(b"?" not in r for r in rows)
    edits = [initial[:-1], rewrite([v for v in rows if a not in v])]
    for x, y in ((b, a), (b, b), (b"0" * 64, b), (a[:-1], b)):
        edits.append(rewrite([r.replace(a, b"?").replace(b, y).replace(b"?", x) for r in rows]))
    assert len(set(edits + [initial])) == 7
    try:
        for data in edits:
            dump.write_bytes(data)
            error = client.call(rules.EMIT, request, succeeds=False)
            assert "rust" not in error
    finally:
        dump.write_bytes(initial)
    for key in ("expected_unit_digest", "expected_version_hash"):
        assert "rust" not in client.call(rules.EMIT, dict(request, **{key: "0" * 64}), succeeds=False)


def real(server, frozen, root, caller):
    name = "axis_" + caller
    work = root / name
    work.mkdir()
    env = rules.environment(server, frozen)
    pins, contract, path, version, parts = author(server, work, name, caller)
    expected = b"".join(parts)
    for stage in ("stage1", "stage2"):
        image = (frozen / stage).read_bytes()
        assert all(p.encode() not in image for p in pins.values())
    base = None
    for backend in ("file", "sqlite"):
        state = work / backend
        for stage in ("stage1", "stage2"):
            with rules.session(server, state, backend, env=env) as c:
                if stage == "stage1":
                    assert c.call("import_package", dict(path=str(path)))["version_hash"] == version
                req = dict(
                    package_name=name, expected_version_hash=version, target="linux-x86_64", stage=stage
                )
                if base:
                    req["expected_unit_digest"] = base["unit_digest"]
                r = c.call(rules.EMIT, req)
                assert r["rust"].encode() == expected and r["rust_sha256"] == digest(expected)
                assert r.pop("stage_sha256") == env["LLMLANG_VERIFIED_" + stage.upper() + "_SHA256"]
                stats = r.pop("cache_stats")["verdicts"]
                assert (
                    stats == dict(hits=0, misses=len(pins))
                    if stage == "stage1"
                    else stats == dict(hits=len(pins), misses=0)
                )
                e = r["evidence"]
                assert e["input_status"] == "VERIFIED" and e["version"] == version
                assert len(e["obligations"]) == 2 * len(pins) + 1
                assert {v["impl_hash"] for v in e["bindings"].values()} == set(pins.values())
                (edge,) = [v for v in e["obligations"].values() if v["kind"] == "call_compatibility"]
                assert (
                    edge["caller_impl_hash"],
                    edge["callee_impl_hash"],
                    edge["caller_required_contract_hash"],
                ) == (pins[caller], pins["metric"], contract)
                if base:
                    assert r == base
                base = r
                req["expected_unit_digest"] = r["unit_digest"]
                controls(c, req, state, pins)
                assert c.call(rules.EMIT, req)["rust"].encode() == expected
    assert rules.environment(server, frozen) == env
    extra = ""
    if "ceiling" in pins:
        extra = f"for a in [i32::MIN,0,i32::MAX] {{ for b in [i32::MIN,0,i32::MAX] {{ assert_eq!(llmlang_source_{pins['ceiling']}(a,b),Ok(a.max(b))); }} }}"
    driver = f"""
fn main(){{
 let metric=|x:u8,y:u8| x.checked_sub(y).unwrap_or(y);
 for x in 0..=u8::MAX {{ for y in 0..=u8::MAX {{
 assert_eq!(llmlang_source_{pins['metric']}(x,y),Ok(metric(x,y)));
 assert_eq!(llmlang_source_{pins['minimum']}(x,y),Ok(x.min(y)));
 assert_eq!(llmlang_source_{pins[caller]}(x,y),Ok(metric(y,x)));
 }} }}
 {extra}
}}
"""
    exe = rules.build(work, "oracle", rules.ERROR_ABI + expected + driver.encode(), 0)
    assert rules.run([exe], work) == b""
    return dict(pins=pins, version=version, unit=base["unit_digest"], output=fixed.ordered(parts, expected))


def local_frame(source):
    # Free variables available at the top of the loop in the exact pinned
    # text. Exclude all reads of prior state and nonlocal frames during
    # piece construction. Reject any syntactically different reference.
    prefix, suffix = source.split("= None ; loop {", 1)
    body, tail = suffix.split("let allocation : Option", 1)
    assert re.findall(r"let (?:mut )?(\w+)", prefix) == [
        "hosted_callable_implementation",
        "fields",
        "frames",
        "frame",
        "assembled",
    ]
    assert source.count("hosted_callable_implementation") == 1
    reads = []

    def local(m):
        reads.append(int(m[1] or 0))
        return "LOCAL"

    masked = re.sub(r"\bargs \[frame(?: \+ ([123]))?\]", local, body)
    assert reads == [0, 0, 3, 3, 3, 1, 2, 0, 0]
    assert not re.search(r"\b(args|fields|frames|frame|assembled)\b", masked)
    assert "args" not in tail and "frame += 4 ; if frame <= fields" in tail
    assert source.count("write_all") == 1 and tail.index("continue ;") < tail.index("write_all")
    return digest(body.encode())


def roster(n):
    # Each integer denotes equality on the whole immutable field. The source
    # edge (want, need) is fixed before transmission. A new valid digest
    # cannot substitute for that source edge in this relation.
    indices = range(n)
    q = ["(set-logic QF_LIA)"]
    fields = ["caller", "want", "need", "key", "required", "tag", "current", "version", "live", "snapshot"]
    for i in indices:
        fields.extend(f"{name}{i}" for name in ["pin", "contract", "public", "abi", "label", "version"])
    q.extend(f"(declare-const {f} Int)" for f in fields)

    def at(field, idx):
        value = "-1"
        for i in reversed(indices):
            value = f"(ite (= {idx} {i}) {field}{i} {value})"
        return value

    def define(k, v):
        q.append(f"(define-fun {k} () Bool {v})")

    q.append(f"(assert (and (<= 0 caller) (< caller {n})))")
    pos = "-1"
    for i in reversed(indices):
        pos = f"(ite (= key pin{i}) {i} {pos})"
    q.append(f"(define-fun chosen () Int {pos})")
    unique = "(distinct " + " ".join(f"pin{i}" for i in indices) + ")"
    ordered = "(< " + " ".join(f"label{i}" for i in indices) + ")"
    selection = " ".join(f"(= public{i} contract{i}) (= version{i} version)" for i in indices)
    define("active", f"(and {unique} {ordered} {selection} (= version current) (= snapshot live))")
    define(
        "wire",
        f"""(and (= key want) (= required need)
    (<= 0 chosen) (distinct chosen caller)
    (= required {at("contract","chosen")})
    (= tag {at("abi","chosen")}) (= tag {at("abi","caller")}))""",
    )
    # Independently describe a valid unique selected leaf, including the
    # public contract the caller is entitled to use.
    matches = []
    for i in indices:
        matches.append(f"""(ite (and (= want pin{i}) (distinct {i} caller)
            (= need public{i}) (= tag abi{i}) (= abi{i} {at("abi","caller")})) 1 0)""")
    distinct = " ".join(
        f"(distinct pin{i} pin{j}) (< label{i} label{j})" for i in indices for j in indices if i < j
    )
    define(
        "spec",
        f"""(and {distinct} {selection} (= version current) (= live snapshot)
        (= key want) (= need required) (= 1 (+ {' '.join(matches)})))""",
    )
    q.append("(assert (distinct (and active wire) spec))")
    text = "\n".join(q)
    gates = [
        unique,
        ordered,
        "(= version current)",
        "(= snapshot live)",
        "(= key want)",
        "(= required need)",
        "(= public0 contract0)",
        "(= version0 version)",
        f'(= tag {at("abi","caller")})',
        f'(= required {at("contract","chosen")})',
        "(distinct chosen caller)",
    ]
    return fixed.solve([(text, "unsat")] + [(text.replace(g, "true", 1), "sat") for g in gates])


def bounds():
    # Layout has one definition hole per member and exactly one further
    # target hole in a call. The two symbols have different start offsets.
    from itertools import product

    sizes = []
    for ty in rules.TYPES:
        for y, n in [*product(rules.OPTIONS, repeat=2), ("#", None)]:
            body, out = rules.template(ty, "@", y, n, "$")
            parts = re.split(b"[@#]", out)
            assert len(parts) == (3 if n is None else 2)
            assert out.count(b"@") == 1 and out.count(b"#") == int(n is None)
            sizes.append(sum(map(len, parts)) + 64 * (len(parts) - 1))
    limit = max(sizes)
    q = f"""(set-logic QF_LIA)
(declare-const n Int) (declare-const i Int)
(declare-const used Int) (declare-const size Int)
(declare-const begin Int) (declare-const digit Int)
(assert (and (<= 2 n 4) (<= 0 i) (< i n) (<= 0 used (* i {limit}))
  (<= 64 size {limit}) (<= 0 begin (- size 64)) (<= 0 digit 63)))
(define-fun frame () Int (+ 1 (* i 4)))
(define-fun end () Int (+ used size))
(define-fun offset () Int (+ used begin digit))
(assert (or (> (+ frame 3) (* n 4)) (distinct (<= (+ frame 4) (* n 4)) (< (+ i 1) n))
  (< offset used) (>= offset end) (> end (* (+ 1 i) {limit})) (> end 65536)
  (> size 393216) (> end (* n 393216)) (> (* n 393216) 18446744073709551615)))"""
    return dict(
        max_member=limit,
        query=fixed.solve(
            [
                (q, "unsat"),
                (q.replace("frame 4", "frame 3"), "sat"),
                (q.replace("begin digit", "begin digit 1"), "sat"),
                (q.replace("used size", "used size 1"), "sat"),
            ]
        ),
    )


def main():
    if not __debug__:
        raise RuntimeError("enable assertions")
    from concurrent.futures import ThreadPoolExecutor

    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("server", "frozen", "output"):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    work = args.output.resolve()
    work.mkdir(parents=True)
    server = args.server.resolve(strict=True)
    frozen = args.frozen.resolve(strict=True)
    claims = lift(work)
    generate(work)
    compile_probe(work)
    subprocess.run([work / "abstract"], cwd=work, check=True, timeout=120)
    claims.update(
        runs=540,
        bounds=bounds(),
        selection=[roster(n) for n in (2, 3, 4)],
        release=fixed.release((2, 3, 4)),
        scanner=rules.scanner(),
    )
    print(json.dumps(claims), flush=True)
    with ThreadPoolExecutor(2) as pool:
        first, second = pool.map(lambda caller: real(server, frozen, work, caller), ["before", "reverse"])
    assert first["version"] == "f5e40cef4fba749a714f223c7b7fa4e6ed026f338a758ebece2daebace288a95"
    assert second["version"] == "83247178a2b4b0cad8c78ba8da2178a40ad5fb237cee6bebcd7f4bbca9c97034"
    for a, b in (("metric", "metric"), ("minimum", "minimum"), ("before", "reverse")):
        assert first["pins"][a] == second["pins"][b]
    assert first["unit"] != second["unit"]
    report = dict(claims=claims, before=first, reverse=second)
    (work / "evidence.json").write_text(json.dumps(report, sort_keys=True, indent=2) + "\n")
    print(json.dumps(report))


if __name__ == "__main__":
    main()
