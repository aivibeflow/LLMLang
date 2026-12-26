"""Compare exact MCP typed scalar bodies with the Rust ASTs of their emitted templates."""

from pathlib import Path
from itertools import product
import json
import os
import argparse
import subprocess
import current_scalar_symbolic_e2e as symbolic
from current_scalar_rules_e2e import (
    TYPES,
    OPTIONS,
    signature,
    template,
    fixed,
    session,
    apply,
    create,
    digest,
)
from unified_size_spelling_e2e import function
from unified_first_block_e2e import package_tables


def drafts(server, work):
    # Syntax subjects only. The server never emits, verifies or publishes these.
    shapes = list(product(TYPES, OPTIONS, OPTIONS))
    with session(server, work / "syntax") as c:
        ws = create(c, "scalar_syntax")
        ops = [dict(op="put_contract", id="plain", rules=[])]
        for i, (ty, y, n) in enumerate(shapes):
            body, _ = template(ty, "@", y, n)
            ops.append(function(f"leaf{i}", signature(ty), body))
        ws = apply(c, ws, "leaves", ops)
        keys = ws["identities"]
        ops = [dict(op="put_contract", id="plain", rules=[])]
        for i, (ty, y, n) in enumerate(shapes):
            body, _ = template(ty, "@", keys[f"leaf{i}"], None, keys["plain"])
            ops.append(function(f"call{i}", signature(ty), body))
        ws = apply(c, ws, "calls", ops)
        rows = c.call("inspect_spg", dict(workspace_id=ws["workspace_id"], mode="raw"))["tables"]["functions"]
        assert len(rows) == 54
        rust = []
        for i, (ty, y, n) in enumerate(shapes):
            p = keys[f"leaf{i}"]
            q = ws["identities"][f"call{i}"]
            for pin, a, b in [(p, y, n), (q, p, None)]:
                body, output = template(ty, pin, a, b, keys["plain"])
                assert rows[pin]["canonicalBody"] == body
                rust.append(output)
        return rows, b"".join(rust)


def parser(work, log):
    (syn,) = [
        Path(r["filenames"][0])
        for r in map(json.loads, log.read_text().splitlines())
        if r["reason"] == "compiler-artifact"
        and r["target"]["name"] == "syn"
        and "visit-mut" in r["features"]
    ]
    binary = work / "decoder"
    subprocess.run(
        [
            os.getenv("RUSTC", "rustc"),
            "--edition=2021",
            "--extern",
            "syn=" + str(syn),
            "-L",
            "dependency=" + str(syn.parent),
            fixed.FIX / "compiler_scalar_ast.rs",
            "-o",
            binary,
        ],
        check=True,
    )
    return binary


def lifted_outputs(work, rows, templates):
    # Invert every allowed rewrite on the real lifted entry, then compare
    # the entire named source span before using the symbolic result.
    import re

    claims = symbolic.lift(work)
    symbolic.generate(work)
    raw = (work / "lifted.rs").read_text().split("\nfn mutation0(")[0]
    prefix = "fn branch(args:&[Vec<Byte>])->i32 "
    assert raw.startswith(prefix) and raw.endswith(" 1 }")
    back = raw[len(prefix) : -4]
    back, n = re.subn(r'\(&const \{ crate::literal\(\*(b"(?:\\.|[^"\\])*")\) \}\)', r"\1", back)
    back, k = re.subn(r"match concrete\((name|token)\).as_slice\(\)", r"match \1", back)
    back, m = re.subn(r"\.plain\(\)", "", back)
    hex_check = "assert!(args[frame][digit].all(|v| matches!(v,b'0'..=b'9'|b'a'..=b'f')));"
    assert back.count(hex_check) == 1
    back = back.replace(
        hex_check, "match args [frame] [digit] { b'0' ..= b'9' | b'a' ..= b'f' => () , _ => return 1 , }"
    )
    assert digest(back.encode()) == fixed.BRANCH
    claims["rewrites"] = [n, k, m, 1]
    # Serialize the actual output of the lifted abstract machine for each
    # typed leaf and its caller. Keep variables separate from all literals.
    path = work / "abstract.rs"
    probe = path.read_text()
    marker = "assert_eq!(actual, expected);"
    assert probe.count(marker) == 1
    path.write_text(
        probe.replace(
            marker,
            marker + """
    if n==2 && target==0 {
        for b in actual { match b {
            Byte::Lit(x)=> print!("{x} "),
            Byte::Var(i)=> print!("{} ",256+i),
        }}
        println!();
    }""",
        )
    )
    symbolic.compile_probe(work)
    lines = subprocess.check_output([work / "abstract"], cwd=work, timeout=120).splitlines()
    assert len(lines) == 27
    pins = re.findall(rb"pub fn llmlang_source_([0-9a-f]{64})\(", templates)
    assert len(pins) == 54 and {p.decode() for p in pins} == set(rows)
    result = bytearray()
    for i, line in enumerate(lines):
        keys = pins[i * 2] + pins[i * 2 + 1]
        values = list(map(int, line.split()))
        # No contract digit may escape, even if its value equals a key.
        assert [v - 256 for v in values if v >= 256] == [*range(128), *range(64)]
        result.extend(v if v < 256 else keys[v - 256] for v in values)
    assert result == templates
    claims["symbolic_output"] = digest(b"\n".join(lines))
    return claims, bytes(result)


def source_tree(rows):
    # Total match on the admitted semantic AST. Check exact keys, slots,
    # empty else, type annotation, linkage, body spelling and return sites.
    def operand(v):
        if v["kind"] == "binding":
            i = v["id"]
            assert type(i) is int and i in (0, 1) and v == dict(kind="binding", id=i)
            return str(i)
        raise AssertionError(v)

    def expression(v):
        if v["kind"] == "binding":
            return "v" + operand(v)
        assert v == dict(kind="checked_arithmetic", operator="subtract", left=v["left"], right=v["right"])
        return "s" + operand(v["left"]) + operand(v["right"])

    def returned(s):
        assert s == dict(kind="return", value=s["value"])
        return s["value"]

    terms = {}
    for key, row in rows.items():
        assert row["implHash"] == key and not row["arch"] and not row["os"]
        ast = row["semanticBody"]
        b = ast["body"]
        t = b["result"]
        assert t.upper() in TYPES and t == t.lower()
        ty = dict(parameters=[t, t], result=t)
        stmts = b["statements"]
        assert ast == dict(encoding_version=1, body=dict(**ty, statements=stmts))
        if len(stmts) == 1:
            c = returned(stmts[0])
            a, d = c["arguments"]
            ref = c["reference"]
            p = ref["impl_hash"]
            required = rows[p]["providedContractHash"]
            assert row["scalarReferences"] == [dict(kind="direct", reference=ref, signature=ty)]
            assert rows[p]["functionSignatureHash"] == row["functionSignatureHash"]
            assert c == dict(
                kind="direct_call",
                arguments=[a, d],
                signature=ty,
                reference=dict(impl_hash=p, required_contract_hash=required),
            )
            term = (t, "call", p, operand(a) + operand(d))
            assert term[3] == "10"
            named = f'{{ return call("{p}", "{required}", right, left); }}'
        else:
            assert not row.get("scalarReferences")
            branch, tail = stmts
            cond = branch["condition"]
            (take,) = branch["then_branch"]
            assert branch == dict(kind="if", condition=cond, then_branch=[take], else_branch=[])
            assert cond == dict(kind="compare", operator="less", left=cond["left"], right=cond["right"])
            guard = operand(cond["left"]) + operand(cond["right"])
            y = expression(returned(take))
            n = expression(returned(tail))
            assert guard == "01" and y in ("v0", "v1", "s10") and n in ("v0", "v1", "s01")
            term = (t, "lt", guard, y, n)
            spell = dict(v0="left", v1="right", s10="(right - left)", s01="(left - right)")
            named = f"{{ if (left < right) {{ return {spell[y]}; }} return {spell[n]}; }}"
        assert row["canonicalBody"] == named
        terms[key] = term
    for term in terms.values():
        if term[1] == "call":
            assert terms[term[2]][:2] == (term[0], "lt")
    return terms


def decode(binary, data, *, negative=False):
    f = binary.with_suffix(".rs.input")
    f.write_bytes(data)
    r = subprocess.run([binary, f], capture_output=True, timeout=15)
    if negative:
        assert r.returncode != 0
        return
    assert r.returncode == 0, r.stderr
    rows = {}
    for line in r.stdout.decode().splitlines():
        key, *args = line.split()
        assert key not in rows
        rows[key] = tuple(args)
    return rows


def query(src, dst, key, lose_error=False):
    """Two distinct recursive interpretations. Leaf width is fixed at the root."""
    ty = src[key][0]
    width = TYPES[ty.upper()][0]
    signed = ty == "i32"
    extension = "sign_extend" if signed else "zero_extend"
    less = "bvslt" if signed else "bvult"

    def lookup(env, code):
        return tuple(env[int(i)] for i in code)

    # Source uses mathematical differences. One additional bit suffices
    # since each evaluated path can subtract at most once.
    def source(k, env):
        t, op, *args = src[k]
        assert t == ty
        if op == "call":
            target, slots = args
            assert src[target][1] == "lt"
            return source(target, lookup(env, slots))

        def value(code):
            values = lookup(env, code[1:])
            if code[0] == "v":
                return f"(wide {values[0]})"
            a, b = values
            return f"(bvsub (wide {a}) (wide {b}))"

        cond, y, n = args
        a, b = lookup(env, cond)
        return f"(ite ({less} (wide {a}) (wide {b})) {value(y)} {value(n)})"

    # Rust uses a machine word and a failure flag. '?' on a direct call
    # forwards the only possible Err, before constructing the outer Ok.
    def target(k, env):
        t, op, *args = dst[k]
        assert t == ty
        if op == "call":
            callee, slots = args
            assert dst[callee][1] == "lt"
            result, error = target(callee, lookup(env, slots))
            return result, "false" if lose_error else error

        def value(code):
            values = lookup(env, code[1:])
            if code[0] == "v":
                return values[0], "false"
            a, b = values
            diff = f"(bvsub {a} {b})"
            overflow = (
                f"(and (distinct (sign {a}) (sign {b})) (distinct (sign {diff}) (sign {a})))"
                if signed
                else f"(bvult {a} {b})"
            )
            return diff, overflow

        cond, y, n = args
        a, b = lookup(env, cond)
        return tuple(f"(ite ({less} {a} {b}) {l} {r})" for l, r in zip(value(y), value(n), strict=True))

    args = ("left", "right")
    result, error = target(key, args)
    return f"""(set-logic QF_BV)
(declare-const left (_ BitVec {width}))
(declare-const right (_ BitVec {width}))
(define-fun wide ((x (_ BitVec {width}))) (_ BitVec {width+1}) ((_ {extension} 1) x))
(define-fun sign ((x (_ BitVec {width}))) (_ BitVec 1) ((_ extract {width-1} {width-1}) x))
(define-fun expected () (_ BitVec {width+1}) {source(key,args)})
(define-fun fits () Bool (= expected (wide ((_ extract {width-1} 0) expected))))
(define-fun failed () Bool {error})
(assert (or (= failed fits) (and fits (distinct expected (wide {result})))))"""


def shape(terms, k):
    t, op, *args = terms[k]
    if op == "call":
        return (t, op, shape(terms, args[0]), args[1])
    return terms[k]


def pair(rows, binary, output):
    src = source_tree(rows)
    dst = decode(binary, output)
    assert src == dst
    return src, dst


def prove_forms(work, binary, rows, data):
    src, dst = pair(rows, binary, data)
    leaf = {
        (t.lower(), "lt", "01", a, b) for t, a, b in product(TYPES, ("v0", "v1", "s10"), ("v0", "v1", "s01"))
    }
    domain = leaf | {(l[0], "call", l, "10") for l in leaf}
    assert {shape(src, k) for k in src} == domain and len(src) == len(domain)
    queries = {shape(src, k): query(src, dst, k) for k in src}
    checks = [(q, "unsat") for q in queries.values()]
    for k in src:
        t = shape(src, k)
        if t[1] == "call" and t[0] == "i32" and any(code.startswith("s") for code in t[2][3:]):
            checks.append((query(src, dst, k, True), "sat"))
    # Parse a type-correct semantic defect and require a countermodel
    # for each changed root. Even a symmetric callee must keep its order.
    for old, new in [(b"v_left<v_right", b"v_right<v_left"), (b"v_right,v_left)?", b"v_left,v_right)?")]:
        changed = decode(binary, data.replace(old, new))
        assert changed != dst
        for key, term in src.items():
            leaf_form = shape(src, key)
            if term[1] == "call":
                leaf_form = leaf_form[2]
            if old.startswith(b"v_right"):
                if term[1] != "call" or leaf_form[3:] in (("v0", "v1"), ("v1", "v0"), ("s10", "s01")):
                    continue
            elif leaf_form[3] == leaf_form[4]:
                continue
            checks.append((query(src, changed, key), "sat"))
    # Reject unsupported Rust trees even when they parse as Rust.
    for old, new in [
        (b"checked_sub", b"wrapping_sub"),
        (b"ArithmeticOverflow", b"InvalidInput"),
        (b"v_left)?", b"v_left)"),
        (b"v_left<v_right", b"v_left<=v_right"),
        (b"return Ok(", b"return Err("),
        (b"v_left:u8", b"v_left:i8"),
    ]:
        assert old in data
        decode(binary, data.replace(old, new, 1), negative=True)
    from copy import deepcopy

    for change in ("pin", "contract", "order", "guard", "op", "width"):
        other = deepcopy(rows)
        changed = False
        for row in other.values():
            b = row["semanticBody"]["body"]
            first = b["statements"][0]
            if first["kind"] == "return":
                v = first["value"]
                if change == "pin":
                    v["reference"]["impl_hash"] = "0" * 64
                elif change == "contract":
                    v["reference"]["required_contract_hash"] = "0" * 64
                elif change == "order":
                    v["arguments"].reverse()
                elif change == "width":
                    v["signature"]["result"] = "i64"
                else:
                    continue
            elif change == "guard":
                first["condition"]["operator"] = "greater"
            elif change == "op" and b["statements"][1]["value"]["kind"] == "checked_arithmetic":
                b["statements"][1]["value"]["operator"] = "add"
            else:
                continue
            changed = True
            break
        assert changed
        try:
            source_tree(other)
        except (KeyError, AssertionError):
            pass
        else:
            raise AssertionError(change)
    # Keep the exact replayable obligations separate from MCP receipts.
    smt = "".join(f"(reset)\n{q}\n(check-sat)\n" for q, _ in checks)
    (work / "preservation.smt2").write_text(smt)
    report = dict(
        domain=len(domain),
        positive=len(queries),
        countermodels=len(checks) - len(queries),
        queries=fixed.solve(checks),
    )
    assert digest(smt.encode()) == report["queries"]
    return queries, report


def deployment(work, server, frozen, binary, queries):
    r = symbolic.rules
    env = r.environment(server, frozen)
    name = "ordered_extent"
    with session(server, work / "author") as c:
        ws = create(c, name)
        pins = {}
        for role in ("piece", "flip"):
            if role == "piece":
                body = "{ if left < right { return right; } return left - right; }"
                rules = ["left >= right or result == right", "left < right or result == left - right"]
            else:
                body = f'{{ return call("{pins["piece"]}", "{contract}", right, left); }}'
                rules = ["right >= left or result == left", "right < left or result == right - left"]
            ops = [
                dict(op="put_contract", id="plain", rules=[dict(kind="ensures", predicate=p) for p in rules]),
                *r.public_function(name, role, signature("U64"), body),
            ]
            ws = apply(c, ws, role, ops)
            pins[role] = ws["identities"][role]
            if role == "piece":
                contract = ws["identities"]["plain"]
        report = r.verify(c, ws)["report"]["report"]
        assert report["status"] == "VERIFIED" and len(report["checks"]) == 2
        pub = r.publish(c, ws)
        path = r.clean_git_package(work / "published", pub)
    version = pub["version_hash"]
    assert not pub["imports"]
    active = None
    rule_ids = {}
    for stage, backend in (("stage1", "file"), ("stage2", "sqlite")):
        image = (frozen / stage).read_bytes()
        assert all(k.encode() not in image for k in pins.values())
        with session(server, work / backend, backend, env=env) as c:
            assert c.call("import_package", dict(path=str(path)))["version_hash"] == version
            rows = package_tables(c, name)["functions"]
            assert rows.keys() == set(pins.values())
            request = dict(
                package_name=name, expected_version_hash=version, stage=stage, target="linux-x86_64"
            )
            if active:
                request["expected_unit_digest"] = active["unit_digest"]
            result = c.call(r.EMIT, request)
            assert result.pop("stage_sha256") == digest(image)
            assert result.pop("cache_stats")["verdicts"] == dict(hits=0, misses=2)
            evidence = result["evidence"]
            assert evidence["input_status"] == "VERIFIED" and evidence["compiler_status"] == "unchecked"
            assert {b["impl_hash"] for b in evidence["bindings"].values()} == set(pins.values())
            obs = list(evidence["obligations"].values())
            assert len(obs) == 5
            (edge,) = [o for o in obs if o["kind"] == "call_compatibility"]
            assert (
                edge["caller_impl_hash"],
                edge["callee_impl_hash"],
                edge["caller_required_contract_hash"],
            ) == (pins["flip"], pins["piece"], contract)
            for p in pins.values():
                (public,) = [
                    o for o in obs if o["kind"] == "public_refinement" and o["caller_impl_hash"] == p
                ]
                assert public["public_contract_hash"] == rows[p]["providedContractHash"]
            output = result["rust"].encode()
            assert (
                output
                == template("U64", pins["flip"], pins["piece"], None, contract)[1]
                + template("U64", pins["piece"], "right", "sub")[1]
            )
            src, dst = pair(rows, binary, output)
            assert list(dst) == [pins["flip"], pins["piece"]]
            for role, p in pins.items():
                q = query(src, dst, p)
                assert queries[shape(src, p)] == q
                rule_ids[role] = digest(q.encode())
            if active:
                assert active == result
            active = result
    assert env == r.environment(server, frozen)
    return dict(
        version=version,
        pins=pins,
        rules=rule_ids,
        output=digest(output),
        unit=result["unit_digest"],
        bytes=len(output),
        query=evidence["query"],
    )


def fingerprint(value):
    return digest(json.dumps(value, sort_keys=True, separators=(",", ":")).encode())


def evidence(claims, domain, publication, rows, templates):
    # Pin the actual replay and arithmetic definitions as reviewed premises.
    # Stable rule IDs alone must not silently transport the correspondence
    # across a different implementation of those definitions.
    root = fixed.SERVER.parent
    links = [
        "library/semantic_identity.rs",
        "library/named_function_text.rs",
        "library/named_function_text/ordinary_scalar.rs",
        "library/canonical_ast.rs",
        "server/scalar_backend.rs",
        "server/scalar_replay.rs",
    ]
    return dict(
        profile="verified-scalar/v2/linux-x86_64/portable/import-free/ticket242",
        compiler=fixed.MAIN,
        scope="conditional-result-and-error-equivalence",
        source={link: digest((root / link).read_bytes()) for link in links},
        typed_rows=fingerprint(rows),
        typed_terms=fingerprint(source_tree(rows)),
        syntax_only=digest(templates),
        domain=domain,
        claims=claims,
        publication={k: v for k, v in publication.items() if k != "unit"},
    )


def main():
    if not __debug__:
        raise RuntimeError("enable assertions")
    cli = argparse.ArgumentParser(description=__doc__)
    for key in ("server", "frozen", "cargo_log", "output"):
        cli.add_argument(key, type=Path)
    args = cli.parse_args()
    work = args.output.resolve()
    work.mkdir(parents=True)
    server = args.server.resolve(strict=True)
    frozen = args.frozen.resolve(strict=True)
    symbolic.rules.environment(server, frozen)
    binary = parser(work, args.cargo_log.resolve(strict=True))
    rows, expected = drafts(server, work)
    claims, data = lifted_outputs(work, rows, expected)
    queries, domain = prove_forms(work, binary, rows, data)
    claims.update(
        selection=[symbolic.roster(n) for n in (2, 3, 4)],
        bounds=symbolic.bounds(),
        release=fixed.release((2, 3, 4)),
        scanner=symbolic.rules.scanner(),
    )
    print(claims, domain, flush=True)
    publication = deployment(work, server, frozen, binary, queries)
    print(publication, flush=True)
    receipt = evidence(claims, domain, publication, rows, data)
    assert receipt == json.loads((fixed.FIX / "compiler_scalar_semantics.json").read_bytes())
    receipt.update(
        invocation=publication["unit"], installation=json.loads((frozen / "frozen.json").read_bytes())
    )
    (work / "semantics.json").write_text(json.dumps(receipt, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
