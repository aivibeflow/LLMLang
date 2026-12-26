"""Checked I64 add/subtract in a qualified ancestor constructor over HTTP MCP."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from unified_projected_calls import (
    LEFT, OTHER, TARGET, apply, clean_git_package, create, definitions, digest,
    function, project, provider, publish, rule, run_native_witness, scope, session,
)

X = "child.left.amount"
Y = "child.other.amount"
UNARY = "(x: I64) -> I64"


def setup(c, owner):
    diff = rule("difference", "result == x - y", "x >= y")
    diff["rules"].append(dict(kind="requires", predicate="y >= 0"))
    return apply(c, create(c, owner), "inputs", definitions(owner) + [
        diff, rule("plus", "result == x + 1", "x + 1 <= 9223372036854775807"),
        rule("same", "result == x", "x >= 0"),
        *provider(owner, "stable", UNARY, "{ return (x - 1i64) + 1i64; }", "same"),
        *provider(owner, "advance", UNARY, "{ return x + 1i64; }", "plus"),
        *provider(owner, "delta", "(x: I64, y: I64) -> I64", "{ return x - y; }", "difference"),
    ])


def source(owner, mode="ok"):
    first = f"{owner}::advance({X})"
    args = f"{X}, {first}" if mode == "swap" else f"{first}, {X}"
    a = LEFT.replace(X, f"{owner}::delta({args})")
    b = OTHER.replace(Y, f"{owner}::advance({Y if mode == 'guard' else X})")
    b = b.replace("child.other.base.id", f"{owner}::stable(child.other.base.id)")
    return "{ if flag { " + a + " } else { " + b + " } }"


def verify(c, ws, ids):
    outcome = c.call("verify_workspace", scope(ws))["report"]
    assert outcome["ok"], str(outcome)[:1600]
    rows = [r for r in outcome["report"]["state_construction_checks"]
            if r["implementation_hash"] == ids["guarded"]]
    assert sorted(r["component_path"] for r in rows) == [[], ["base"]]
    for r in rows:
        assert r["status"] == "VERIFIED"
        sites = r["projected_calls"]
        assert [(s["callee_impl_hash"], s["required_contract_hash"], s["arguments"],
                 s["guards"], s["result"]) for s in sites] == [
            (ids["advance"], ids["plus"], [X], [True], "$call0"),
            (ids["delta"], ids["difference"], ["$call0", X], [True], "$call1"),
            (ids["stable"], ids["same"], ["child.other.base.id"], [False], "$call2"),
            (ids["advance"], ids["plus"], [X], [False], "$call3")]
    return rows


def author(c):
    ws = setup(c, "family")
    ids = ws["identities"].copy()
    ws = apply(c, ws, "make", function(ids, "family", "make"))
    ws = apply(c, ws, "project", project(ids, "family", "guarded", source("family")))
    ids["guarded"] = ws["identities"]["guarded"]
    assert verify(c, ws, ids) == verify(c, ws, ids)
    pub = publish(c, ws)
    print(pub["version_hash"], ids["guarded"], ids["advance"], ids["delta"], ids["stable"], flush=True)
    return pub, ids


def replay(c, work, pub, ids):
    imported = c.call("import_package", dict(path=str(work/"repo"/"checkout"/"family")))
    assert imported["version_hash"] == pub["version_hash"]
    ws = c.call("open_workspace", dict(package_name="family"))
    verify(c, ws, ids)
    raw = c.call("inspect_spg", dict(package_name="family", mode="raw", include_record_graph=True))
    tables = raw["tables"]
    impl = ids["guarded"]
    row = tables["functions"][impl]
    assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
    assert impl == digest("llmlang-implementation/v2", dict(function_signature_hash=row["functionSignatureHash"],
        body_hash=row["bodyHash"], provided_contract_hash=ids["plain"], **TARGET))
    edges = {(e["relation"], e["target"]["key"]) for e in raw["record_graph"]["edges"]
             if e["source"]["key"] == impl}
    claims = [o for o in tables["verification_obligations"].values()
              if o["kind"] == "call_compatibility" and o["callerImplHash"] == impl]
    for name, claim in [("advance", "plus"), ("delta", "difference"), ("stable", "same")]:
        assert {("Callee", ids[name]), ("RequiredContract", ids[claim])} <= edges
        obligation, = [o for o in claims if o["calleeImplHash"] == ids[name]
                       and o["callerRequiredContractHash"] == ids[claim]]
        body, = [o for o in tables["verification_obligations"].values()
                 if o["kind"] == "body_conformance" and o["callerImplHash"] == ids[name]]
        assert tables["functions"][ids[name]]["providedContractHash"] == ids[claim]
        for check in (body, obligation):
            assert any(r["status"] == "VERIFIED" and r["obligationHash"] == check["obligationHash"]
                       for r in tables["verification_runs"].values()), check
    text = row["canonicalBody"]
    again = apply(c, ws, "again", project(ids, "family", "guarded", text)[:1])
    assert again["identities"]["guarded"] == impl
    for key, pin in [("advance", "f"*64), ("plus", ids["difference"])]:
        changed = text.replace(ids[key], pin)
        assert text != changed
        apply(c, ws, key, project(ids, "family", "guarded", changed)[:1], succeeds=False)
    for level in (0, 3):
        built = c.call("build_package", dict(package_name="family", target="linux-x86_64", optimize=bool(level)))
        make, guard = [built["exports"]["family."+key] for key in ("make", "guarded")]
        run_native_witness(work, built, level, "arithmetic", f"""
fn main() {{
    for (flag,left,other) in [(true,(30,1),(32,2)), (false,(33,1),(35,6))] {{
        let p = llmlang_native::{make}(flag);
        for (take,expected) in [(true,left),(false,other)] {{
            let result = llmlang_native::{guard}(p,take);
            assert_eq!((result.base.id,result.amount),expected);
        }}
    }}
    for id in [0, i64::MAX] {{
        let mut p = llmlang_native::{make}(false);
        p.other.base.id = id;
        let result = llmlang_native::{guard}(p,false);
        assert_eq!((result.base.id,result.amount),(id,6));
    }}
}}""")


def negatives(c):
    for owner in ("swap", "guard", "overflow", "underflow", "wrong", "weak"):
        if owner in ("swap", "guard"):
            base = setup(c, owner)
            body = source(owner, owner)
        else:
            expr = {"overflow": "(x + 1i64) - 1i64", "underflow": "(x - 1i64) + 1i64",
                    "wrong": "x - 1i64", "weak": "x + 1i64"}[owner]
            claim = rule("promise", "result == x")
            if owner in ("wrong", "weak"):
                claim = rule("promise", "result == x + 1" if owner == "wrong" else "result <= x + 1",
                             "x >= 0")
                claim["rules"].append(dict(kind="requires", predicate="x <= 5"))
            base = apply(c, create(c, owner), "defs", definitions(owner) + [
                claim, *provider(owner, "leaf", UNARY, "{ return "+expr+"; }", "promise")])
            body = "{ " + LEFT.replace(X, f"{owner}::leaf({X})") + " }"
        key = "guarded" if owner in ("swap", "guard") else "fromleft"
        ws = apply(c, base, "make", project(base["identities"], owner, key, body))
        outcome = c.call("verify_workspace", scope(ws))["report"]
        assert not outcome["ok"] and outcome["code"] == "VerificationFailed", str(outcome)[:400]
        report = outcome["report"]
        checks = report["state_construction_checks"]
        assert len(checks) == 2
        if owner in ("swap", "guard"):
            for row in checks:
                assert row["status"] == "REJECTED"
                assert row["arguments"]["flag"] == (owner == "swap")
                if owner == "guard":
                    assert row["arguments"][Y] == 2**63-1
                else:
                    assert row["arguments"]["$call0"] == row["arguments"][X]+1
        elif owner == "weak":
            failed, = [r for r in checks if r["status"] == "REJECTED"]
            assert failed["component_path"] == [] and failed["arguments"]["$call0"] < 0
        else:
            assert all(r["status"] == "VERIFIED" for r in checks)
            witness, = [w for r in report["checks"] for w in r.get("body_counterexamples", [])
                        if w["status"] == "confirmed-source"]
            x = witness["arguments"]["x"]
            if owner == "wrong":
                assert witness["observed_outcome"]["value"] == x-1
            else:
                assert x == (2**63-1 if owner == "overflow" else -2**63)
                assert witness["observed_outcome"]["error"] == "ArithmeticOverflow"
        assert c.call("commit_workspace", scope(ws), succeeds=False)["code"] == "VerificationFailed"
        print(owner, "refused", flush=True)

    owner = "fallible"
    claim = rule("promise", "result == x + 1")
    claim["rules"].append(dict(kind="error_declaration", error_label="ArithmeticOverflow"))
    base = apply(c, create(c, owner), "defs", definitions(owner) + [
        claim, *provider(owner, "leaf", UNARY, "{ return x + 1i64; }", "promise")])
    body = "{ " + LEFT.replace(X, "fallible::leaf(child.left.amount)") + " }"
    apply(c, base, "make", project(base["identities"], owner, "fromleft", body), succeeds=False)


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
