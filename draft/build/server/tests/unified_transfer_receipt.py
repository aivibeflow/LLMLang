"""Immutable 0010 receipt projection. This fixture never creates a managed handle."""
from functools import reduce
from hashlib import sha256
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from unified_guarded_region import (M, TARGET, apply, clean_git_package, create, digest, local,
                                    public_function, publish, run_native_witness, scope, session)
from unified_invariant_constructor import ABI, field

OWNER = "transfer_receipt"
FIELDS = dict(old_source="U64", old_destination="U64", amount="U64", injected="Bool",
              status="I32", source="U64", destination="U64", entries="I64", debit="U64", credit="U64")
ORIGINAL = M["transfer_body"]("domain", "ledger")
# Manual projection is only applicable to this exact program. A role remap,
# reentrant edit or an intervening writer invalidates the one-version premise.
assert sha256(ORIGINAL.encode()).hexdigest() == "932c0a2a1a88928fbeff4ab51232f19b0ef0fa699acf92ff8a670dec4fa1abfc"
PREFLIGHT = ORIGINAL.split("if initial_status", 1)[0]
CREDIT = ORIGINAL.split("journal_credit: ", 1)[1].split(",", 1)[0]
OUTCOME = ORIGINAL.split("status: if committed", 1)[1].split(",", 1)[0]


def update(path):
    line = ORIGINAL.split(f"draft.{path}.balance = ", 1)[1].split(";", 1)[0]
    return line.replace(f"draft.{path}.balance", path).replace("draft.amount", "amount")


BODY = PREFLIGHT + """
    let journal_credit = CREDIT;
    let staged_source = if initial_status == 0i32 { DEBIT } else { source };
    let staged_destination = if initial_status == 0i32 { DEPOSIT } else { destination };
    let committed = if initial_status == 0i32 {
        if journal_credit == amount { true } else { false }
    } else { false };
    let status = if initial_status != 0i32 { initial_status } else if committedOUTCOME;
    Record_PIN {
        old_source: source, old_destination: destination, amount: amount, injected: inject_failure,
        status: status,
        source: if committed { staged_source } else { source },
        destination: if committed { staged_destination } else { destination },
        entries: if committed { 1i64 } else { 0i64 },
        debit: if committed { amount } else { 0u64 },
        credit: if committed { journal_credit } else { 0u64 },
    }
}""".replace("CREDIT", CREDIT).replace("OUTCOME", OUTCOME).replace("DEBIT", update("source")).replace("DEPOSIT", update("destination"))


# Whole-record selection represents the two distinct refusal exits.
def literal(status, visible):
    return """Record_PIN {
        old_source: source, old_destination: destination, amount: amount, injected: inject_failure,
        status: STATUS, VISIBLE
    }""".replace("STATUS", status).replace("VISIBLE", visible)


OLD = "source: source, destination: destination, entries: 0i64, debit: 0u64, credit: 0u64"
NEW = (f"source: {update('source')}, destination: {update('destination')}, "
       "entries: 1i64, debit: amount, credit: journal_credit")
BRANCH = PREFLIGHT + f"""
    let journal_credit = {CREDIT};
    return if initial_status != 0i32 {{
        {literal("initial_status", OLD)}
    }} else if journal_credit == amount {{
        {literal("0i32", NEW)}
    }} else {{
        {literal("4i32", OLD)}
    }};
}}"""


def predicate():
    b, num = M["binary"], M["integer"]
    a, d, n, fault, status, left, right, entries, debit, credit = map(field, FIELDS)
    zero, one = num(0), num(1)
    high = num(2**63-1)
    maximum = b("add", b("add", high, high), one)

    def both(*xs):
        return reduce(lambda x, y: b("and", x, y), xs)

    def eq(x, y):
        return b("eq", x, y)

    def state(node):
        # Instantiate the original seven domain predicates on the visible
        # committed tuple. Before-state journal fields are zero.
        if node["op"] == "binary":
            return b(node["operator"], state(node["left"]), state(node["right"]))
        if node["op"] == "int":
            return node
        assert node["op"] == "field"
        key = node["role"], tuple(node["path"])
        before = node["state"] == "before"
        return {
            ("source", ("balance",)): a if before else left,
            ("destination", ("balance",)): d if before else right,
            ("journal", ("entries",)): zero if before else entries,
            ("journal", ("debit",)): zero if before else debit,
            ("journal", ("credit",)): zero if before else credit,
        }[key]

    domain = M["transfer_contract"]()["rules"]
    assert len(domain) == 7 and all(r["check_boundary"] == "transaction_commit" for r in domain)
    total = b("add", d, n)
    enough = b("le", n, a)
    ready = both(b("gt", n, zero), enough, b("le", total, maximum))
    failed = reduce(lambda x, y: b("or", x, y), [
        both(eq(n, zero), eq(status, num(2))),
        both(b("gt", n, a), eq(status, one)),
        both(enough, b("gt", total, maximum), eq(status, num(3))),
        both(ready, fault, eq(status, num(4))),
    ])
    rollback = both(failed, eq(a, left), eq(d, right), eq(entries, zero), eq(debit, zero), eq(credit, zero))
    success = both(ready, dict(op="not", operand=fault), eq(status, zero), eq(debit, n),
                   *(state(r["predicate"]) for r in domain))
    return b("or", success, rollback)


def definitions():
    shape = dict(fields=[dict(path=[key], type=ty) for key, ty in FIELDS.items()])
    return [
        dict(op="put_contract", id="plain", rules=[]),
        dict(op="put_state_contract", id="settled", kind="structure",
             state_signature=dict(compatibility="static", roles=[dict(name="self", shape=shape)]),
             rules=[dict(kind="invariant", check_boundary="operation_exit", predicate=predicate())]),
        dict(op="put_structure", id="receipt", name=OWNER+".Receipt", parents=[],
             fields=[dict(name=k, type=v) for k, v in FIELDS.items()],
             copy_policy="copyable", contract_hash=local("settled")),
        dict(op="put_structure_layout", id="layout", structure=local("receipt"),
             target_abi_profile=ABI, fields=[]),
        dict(op="put_structure_type", id="type", layout=local("layout")),
        dict(op="bind_structure", name=OWNER+".Receipt", structure=local("receipt"),
             expected_structure=None, **TARGET),
    ]


def function(ids, body, name="settle"):
    sig = '(source: U64, destination: U64, amount: U64, inject_failure: Bool) -> {"struct_impl_hash":"' + ids["receipt"] + '"}'
    ops = public_function(OWNER, name, sig, body.replace("PIN", ids["receipt"]))
    ops[0]["provided_contract"] = ops[1]["public_contract"] = ids["plain"]
    ops[0].update(TARGET)
    ops[2].update(TARGET)
    return ops


def verify(c, ws, ids, ok=True, name="settle"):
    result = c.call("verify_workspace", scope(ws))["report"]
    assert result["ok"] == ok, str(result)[:720]
    r = result["report"]
    assert not r.get("managed_region_checks")
    row, = [v for v in r["state_construction_checks"] if v["implementation_hash"] == ids[name]]
    assert row["contract_hash"] == ids["settled"] and row["struct_impl_hash"] == ids["receipt"]
    assert row["status"] == ("VERIFIED" if ok else "REJECTED"), row
    return row


def controls(c, ids):
    ws = c.call("open_workspace", dict(package_name=OWNER))
    for key, before, after in [
        ("mixed", "status: status", "status: amount"),
        ("signed", "source - amount", "source - 1i64"),
        ("wrong_pin", "Record_PIN", "Record_" + ids["type"]),
        ("loan", "staged_source }", "&staged_source }"),
        ("read", "staged_source }", "region_read(&region, |view| view.source.balance) }"),
        ("edit", "staged_source }", "region_update(&mut region, 1i64, |draft, n| { true }) }"),
        ("arm", "staged_source }", "let x = staged_source; x }"),
    ]:
        assert before in BODY
        err = apply(c, ws, key, function(ids, BODY.replace(before, after))[:1], succeeds=False)
        assert err["code"] in ("ValidationFailed", "InvalidArgument"), err
    assert c.call("inspect_workspace", dict(workspace_id=ws["workspace_id"]))["revision"] == ws["revision"]

    ws = c.call("open_workspace", dict(package_name=OWNER))
    ops = function(ids, BRANCH.replace("status: 4i32", "status: 0i32"), "choice")
    ops[2]["expected_implementation"] = ids["choice"]
    bad = apply(c, ws, "false_commit", ops)
    old = ids["choice"]
    assert bad["identities"]["choice"] != old
    failed = verify(c, bad, dict(ids, choice=bad["identities"]["choice"]), ok=False, name="choice")
    assert failed["arguments"]["inject_failure"]
    assert c.call("commit_workspace", scope(bad), succeeds=False)["code"] == "VerificationFailed"

    # All these have legal types. The last three leave the visible record
    # identical on mathematical integers, but execute invalid U64 operations.
    for key, before, after in [
        ("wrong_status", "4i32", "0i32"),
        ("priority", "amount > source", "amount >= source"),
        ("wrong_update", "destination + amount", "destination + 0u64"),
        ("bad_credit", "if inject_failure { 0u64 }", "if inject_failure { amount }"),
        ("swapped", "staged_destination }", "staged_source }"),
        ("debit_leak", "else { source },", "else { staged_source },"),
        ("journal_leak", "1i64 } else { 0i64", "1i64 } else { 1i64"),
        ("overflow", "let status =", "let unused = destination + amount; let status ="),
        ("intermediate", "let status =", "let unused = (source + amount) - amount; let status ="),
        ("underflow", "let status =", "let unused = if inject_failure { source - amount } else { source }; let status ="),
    ]:
        assert before in BODY
        ws = c.call("open_workspace", dict(package_name=OWNER))
        ops = function(ids, BODY.replace(before, after))
        ops[2]["expected_implementation"] = ids["settle"]
        bad = apply(c, ws, key, ops)
        current = bad["identities"]["settle"]
        assert current != ids["settle"]
        failed = verify(c, bad, dict(ids, settle=current), ok=False)
        args = failed["arguments"]
        if key == "underflow":
            assert args["inject_failure"] and args["source"] < args["amount"]
        if key in ("intermediate", "overflow"):
            base = args["source" if key == "intermediate" else "destination"]
            assert base + args["amount"] >= 2**64
        print(key, args, flush=True)
        assert c.call("commit_workspace", scope(bad), succeeds=False)["code"] == "VerificationFailed"


def run(binary, work, store):
    with session(binary, work/"author", store) as c:
        ws = apply(c, create(c, OWNER), "layout", definitions())
        ids = ws["identities"].copy()
        ws = apply(c, ws, "settle", function(ids, BODY))
        ids["settle"] = ws["identities"]["settle"]
        ws = apply(c, ws, "choice", function(ids, BRANCH, "choice"))
        ids["choice"] = ws["identities"]["choice"]
        proof = verify(c, ws, ids)
        alternative = verify(c, ws, ids, name="choice")
        pub = publish(c, ws)
        print(store, pub["version_hash"], ids, flush=True)
        clean_git_package(work/"git", pub)
    with session(binary, work/"cold", store) as c:
        restored = c.call("import_package", dict(path=str(work/"git"/"checkout"/OWNER)))
        assert restored["version_hash"] == pub["version_hash"]
        ws = c.call("open_workspace", dict(package_name=OWNER))
        assert verify(c, ws, ids) == proof
        assert verify(c, ws, ids, name="choice") == alternative
        raw = c.call("inspect_spg", dict(package_name=OWNER, mode="raw", include_record_graph=True))
        for key in ("settle", "choice"):
            row = raw["tables"]["functions"][ids[key]]
            assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
            assert ids[key] == digest("llmlang-implementation/v2", dict(
                function_signature_hash=row["functionSignatureHash"], body_hash=row["bodyHash"],
                provided_contract_hash=ids["plain"], **TARGET))
            edges = {(e["relation"], e["target"]["key"]) for e in raw["record_graph"]["edges"]
                     if e["source"]["key"] == ids[key]}
            assert {("Signature", row["functionSignatureHash"]), ("ProvidedContract", ids["plain"]),
                    ("StructureType", ids["type"])} <= edges, edges
            print(key, row["bodyHash"], flush=True)
            ws = apply(c, ws, "again_"+key, function(ids, row["canonicalBody"], key)[:1])
            assert ws["identities"][key] == ids[key]
        for level in (0, 3):
            artifact = c.call("build_package", dict(package_name=OWNER, target="linux-x86_64", optimize=bool(level)))
            settle = artifact["exports"][OWNER+".settle"]
            choice = artifact["exports"][OWNER+".choice"]
            run_native_witness(work, artifact, level, OWNER, f"""
fn main() {{
    let cases = [0u64,1,2,49,50,99,100,u64::MAX-1,u64::MAX];
    for a in cases {{ for d in cases {{ for n in cases {{ for fault in [false,true] {{
        for r in [llmlang_native::{settle}(a,d,n,fault), llmlang_native::{choice}(a,d,n,fault)] {{
        let code = if n == 0 {{2}} else if n > a {{1}}
                   else if d.checked_add(n).is_none() {{3}} else if fault {{4}} else {{0}};
        let visible = if code == 0 {{(a-n,d+n,1,n,n)}} else {{(a,d,0,0,0)}};
        assert_eq!((r.old_source,r.old_destination,r.amount,r.injected),(a,d,n,fault));
        assert_eq!(r.status,code);
        assert_eq!((r.source,r.destination,r.entries,r.debit,r.credit),visible);
        }}
    }} }} }} }}
}}""")
        print(store, "native passed", flush=True)
        controls(c, ids)


if __name__ == "__main__":
    with TemporaryDirectory() as root:
        for backend in ("file", "sqlite"):
            run(Path(sys.argv[1]).resolve(), Path(root)/backend, backend)
