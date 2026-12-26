"""Exact typed pure calls in immutable qualified constructors over HTTP MCP."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from unified_projected_calls import (
    TARGET, apply, clean_git_package, create, digest, provider, public_function,
    publish, rule, run_native_witness, scope, session,
)
from unified_parent_record import declaration, invariant
from unified_invariant_constructor import field

WIDTHS = ["I8", "I16", "I32", "U8", "U16", "U32", "U64"]
A = "child.left.amount"
B = "child.right.amount"
UNARY = "(x: I64) -> I64"
TEST = "(x: I64) -> Bool"
DIV = "(x: I64, y: I64) -> I64"


def layout(owner, widths):
    part = declaration(owner, "positive", "amount")
    part[1]["fields"].append(dict(name="ready", type="Bool"))
    part[0]["state_signature"]["roles"][0]["shape"]["fields"].append(dict(path=["ready"], type="Bool"))
    part[0]["rules"].append(dict(kind="invariant", check_boundary="write", predicate=field("ready")))
    for ty in widths:
        part[1]["fields"].append(dict(name="f"+ty.lower(), type=ty))
    pair = declaration(owner, "pair", "total", [("left", "positive"), ("right", "positive")])
    pair[0] = invariant("pairrules", ["left", "amount"], "le")
    pair[0]["rules"][0]["predicate"]["right"]["value"] = 5
    pair[1]["copy_policy"] = part[1]["copy_policy"] = "copyable"
    return [dict(op="put_contract", id="plain", rules=[]), *part, *pair]


def leaf(owner, key, sig, expr, post, pre=None):
    return [rule(key+"rule", post, pre),
            *provider(owner, key, sig, "{ return "+expr+"; }", key+"rule")]


def setup(c, owner, widths):
    ops = layout(owner, widths)
    ops += leaf(owner, "square", UNARY, "x * x", "result == x * x", "x >= 0 and x <= 5")
    ops += leaf(owner, "divide", DIV, "x / y", "result == quotient(x, y)", "x >= 0 and y > 0")
    ops += leaf(owner, "positiveq", TEST, "x > 0i64", "result == (x > 0)")
    ops += leaf(owner, "valid", TEST, "x >= 0i64", "result == (x >= 0)")
    ops += leaf(owner, "both", "(x: Bool, y: Bool) -> Bool", "x && y", "result == (x and y)")
    if widths:
        ops += leaf(owner, "parity", "(x: U8) -> U8", "x - (x / 2u8) * 2u8",
                    "result == x - quotient(x, 2) * 2")
    for ty in widths:
        ops += leaf(owner, "half"+ty.lower(), f"(x: {ty}) -> {ty}", "x / 2"+ty.lower(), "result == quotient(x, 2)")
    return apply(c, create(c, owner), "inputs", ops)


def source(owner, widths, mode="normal"):
    n = owner+"::"
    test = n+"positiveq("+A+")"
    if mode == "guard":
        test = n+"valid("+A+")"
    if mode == "operand":
        test = n+"positiveq("+B+")"
    sq = n+"square("+A+")"
    quotient = n+"divide("+sq+", "+A+")"
    check = n+"both(child.left.ready, "+n+"valid("+B+"))"
    text = "{ Record_positive { amount: if "+test+" { "+quotient+" } else { "+B+" }, ready: "+check
    for ty in widths:
        text += ", f"+ty.lower()+": "+n+"half"+ty.lower()+"(child.left.f"+ty.lower()+")"
    if widths:
        text = text.replace(n+"halfu8(child.left.fu8)", n+"parity("+n+"halfu8(child.left.fu8))")
    return text+" } }"


def project(ids,owner,key,text):
    sig = '(child: {"struct_impl_hash":"'+ids["pair"]+'"}) -> {"struct_impl_hash":"'+ids["positive"]+'"}'
    ops = public_function(owner, key, sig, text.replace("Record_positive","Record_"+ids["positive"]))
    ops[0]["provided_contract"] = ops[1]["public_contract"] = ids["plain"]
    ops[0].update(TARGET)
    ops[2].update(TARGET)
    return ops


def factory(ids, owner):
    def part(x):
        vals = "".join(", f"+ty.lower()+": "+("-7" if ty.startswith("I") else "9")+ty.lower() for ty in WIDTHS)
        return "Record_"+ids["positive"]+" { amount: "+str(x)+"i64, ready: true"+vals+" }"
    def pair(x):
        return "Record_"+ids["pair"]+" { left: "+part(x)+", right: "+part(7)+", total: 0i64 }"
    ops = public_function(owner, "make", '(flag: Bool) -> {"struct_impl_hash":"'+ids["pair"]+'"}',
                          "{ if flag { "+pair(5)+" } else { "+pair(0)+" } }")
    ops[0]["provided_contract"] = ops[1]["public_contract"] = ids["plain"]
    ops[0].update(TARGET)
    ops[2].update(TARGET)
    return ops


KEYS = ["positiveq", "square", "divide", "valid", "both"]+["half"+ty.lower() for ty in WIDTHS]
KEYS.insert(KEYS.index("halfu8")+1, "parity")


def verify(c, ws, ids):
    result = c.call("verify_workspace", scope(ws))["report"]
    assert result["ok"], str(result)[:1300]
    rows = [r for r in result["report"]["state_construction_checks"] if r["implementation_hash"] == ids["fromleft"]]
    assert len(rows) == 2
    for row in rows:
        assert row["status"] == "VERIFIED"
        sites = row["projected_calls"]
        keys = KEYS
        assert [r["callee_impl_hash"] for r in sites] == [ids[key] for key in keys]
        assert [r["required_contract_hash"] for r in sites] == [ids[key+"rule"] for key in keys]
        assert [r["result"] for r in sites] == ["$call"+str(i) for i in range(len(keys))]
        assert sites[2]["arguments"] == ["$call1", A]
        assert sites[4]["arguments"] == ["child.left.ready", "$call3"]
        for i, site in enumerate(sites):
            assert site["guards"] == ([dict(result="$call0", take=True)] if i in (1,2) else [])
    return rows


def author(c):
    ws = setup(c, "family", WIDTHS)
    ids = ws["identities"].copy()
    ws = apply(c, ws, "factory", factory(ids, "family"))
    ws = apply(c, ws, "project", project(ids, "family", "fromleft", source("family", WIDTHS)))
    ids["fromleft"] = ws["identities"]["fromleft"]
    assert verify(c, ws, ids) == verify(c, ws, ids)
    pub = publish(c, ws)
    print(pub["version_hash"], ids["fromleft"], flush=True)
    return pub, ids


def replay(c, work, pub, ids):
    restored = c.call("import_package", dict(path=str(work/"repo"/"checkout"/"family")))
    assert restored["version_hash"] == pub["version_hash"]
    ws = c.call("open_workspace", dict(package_name="family"))
    verify(c, ws, ids)
    raw = c.call("inspect_spg", dict(package_name="family", mode="raw", include_record_graph=True))
    tables = raw["tables"]
    impl = ids["fromleft"]
    row = tables["functions"][impl]
    assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
    assert impl == digest("llmlang-implementation/v2", dict(function_signature_hash=row["functionSignatureHash"],
        body_hash=row["bodyHash"], provided_contract_hash=ids["plain"], **TARGET))
    edges = {(e["relation"], e["target"]["key"]) for e in raw["record_graph"]["edges"]
             if e["source"]["key"] == impl}
    obligations = list(tables["verification_obligations"].values())
    claims = [o for o in obligations if o["kind"] == "call_compatibility" and o["callerImplHash"] == impl]
    assert len(claims) == len(row["scalarReferences"]) == len(KEYS)
    for name in KEYS:
        contract = ids[name+"rule"]
        assert {("Callee", ids[name]), ("RequiredContract", contract)} <= edges
        obligation, = [o for o in claims if o["calleeImplHash"] == ids[name]
                       and o["callerRequiredContractHash"] == contract]
        body, = [o for o in obligations if o["kind"] == "body_conformance" and o["callerImplHash"] == ids[name]]
        assert tables["functions"][ids[name]]["providedContractHash"] == contract
        for check in (body, obligation):
            assert any(r["status"] == "VERIFIED" and r["obligationHash"] == check["obligationHash"]
                       for r in tables["verification_runs"].values()), check
    text = row["canonicalBody"]
    again = apply(c, ws, "again", project(ids, "family", "fromleft", text)[:1])
    assert again["identities"]["fromleft"] == impl
    src = source("family", WIDTHS)
    for key, changed in [
        ("stale", text.replace(ids["square"], "f"*64)),
        ("contract", text.replace(ids["positiveqrule"], ids["validrule"])),
        ("width", src.replace("child.left.fi8", "child.left.fu8")),
        ("result", src.replace("family::halfi8(child.left.fi8)", "family::halfu8(child.left.fu8)")),
        ("guard", src.replace("family::positiveq", "family::square")),
        ("nested", src.replace("family::square", "family::valid")),
        ("loan", src.replace("child.left.ready", "&child.left.ready")),
    ]:
        assert changed not in (text, src)
        apply(c, ws, key, project(ids, "family", "fromleft", changed)[:1], succeeds=False)
    for level in (0, 3):
        built = c.call("build_package", dict(package_name="family", target="linux-x86_64", optimize=bool(level)))
        make, run = [built["exports"]["family."+key] for key in ("make", "fromleft")]
        run_native_witness(work, built, level, "group", f"""
fn main() {{
    for (flag, expected) in [(true,5),(false,7)] {{
        let mut p = llmlang_native::{make}(flag);
        let r = llmlang_native::{run}(p);
        assert_eq!((r.amount,r.ready),(expected,true));
        assert_eq!((r.fi8,r.fi16,r.fi32,r.fu8,r.fu16,r.fu32,r.fu64),(-3,-3,-3,0,4,4,4));
        p.left.fu8 = u8::MAX;
        p.left.fi8 = i8::MIN;
        p.left.fu64 = u64::MAX;
        let edge = llmlang_native::{run}(p);
        assert_eq!((edge.fi8,edge.fu8,edge.fu64),(-64,1,9223372036854775807));
    }}
}}""")


def negatives(c):
    for owner in ("guard", "operand", "badbool", "badfield", "zero", "minimum", "multiply"):
        ops = layout(owner, [])
        ops += leaf(owner, "positiveq", TEST, "x >= 0i64" if owner == "badbool" else "x > 0i64",
                    "result == (x > 0)")
        ops += leaf(owner, "valid", TEST, "x >= 0i64", "result == (x >= 0)")
        ops += leaf(owner, "both", "(x: Bool, y: Bool) -> Bool", "x && y", "result == (x and y)")
        if owner == "multiply":
            ops += leaf(owner, "square", UNARY, "(x * 2i64) / 2i64", "result == x", "x >= 0")
        else:
            ops += leaf(owner, "square", UNARY, "x * x", "result == x * x", "x >= 0 and x <= 5")
        pre = {"zero": "x >= 0", "minimum": "y != 0"}.get(owner, "x >= 0 and y > 0")
        ops += leaf(owner, "divide", DIV, "x / y", "result == quotient(x, y)", pre)
        base = apply(c, create(c, owner), "inputs", ops)
        src = source(owner, [], owner)
        if owner == "badfield":
            src = src.replace("::valid", "::positiveq")
        ws = apply(c, base, "project", project(base["identities"], owner, "fromleft", src))
        outcome = c.call("verify_workspace", scope(ws))["report"]
        assert not outcome["ok"] and outcome["code"] == "VerificationFailed", str(outcome)[:500]
        report = outcome["report"]
        rows = report["state_construction_checks"]
        assert len(rows) == 2
        if owner in ("guard", "operand"):
            for r in rows:
                args = r["arguments"]
                assert r["status"] == "REJECTED" and args[A] == 0 and args["$call0"]
                if owner == "operand":
                    assert args[B] > 0
        elif owner == "badfield":
            failed, = [r for r in rows if r["status"] == "REJECTED"]
            assert failed["check_boundary"] == "write" and failed["arguments"][B] == 0
        else:
            assert all(r["status"] == "VERIFIED" for r in rows), str(rows)[:500]
            witness, = [w for r in report["checks"] for w in r.get("body_counterexamples", [])
                        if w["status"] == "confirmed-source"]
            args = witness["arguments"]
            observed = witness["observed_outcome"]
            if owner == "badbool":
                assert args["x"] == 0 and observed["value"] is True
            elif owner == "zero":
                assert args["y"] == 0 and observed["error"] == "DivisionByZero"
            else:
                assert observed["error"] == "ArithmeticOverflow"
                if owner == "minimum":
                    assert args == dict(x=-2**63, y=-1)
                else:
                    assert args["x"] > (2**63-1)//2
        assert c.call("commit_workspace", scope(ws), succeeds=False)["code"] == "VerificationFailed"
        print(owner, "refused", flush=True)
    # Remainder is only represented in specialized ASTs. Ordinary scalar
    # authoring has no such proof/native path even with a positive U8 literal.
    ops = leaf("remainder", "rem", "(x: U8) -> U8", "x % 2u8", "result == x - quotient(x, 2) * 2")
    result = apply(c, create(c, "remainder"), "attempt", ops, succeeds=False)
    assert result["code"] == "ValidationFailed" and "unsupported scalar operator" in result["message"]


if __name__ == "__main__":
    with TemporaryDirectory() as directory:
        work = Path(directory)
        server = Path(sys.argv[1]).resolve()
        with session(server, work/"author") as client:
            pub, ids = author(client)
            clean_git_package(work/"repo", pub)

        for backend in ("file", "sqlite"):
            with session(server, work/backend, backend) as client:
                replay(client, work, pub, ids)
                negatives(client)
                print(backend, "verified", flush=True)
