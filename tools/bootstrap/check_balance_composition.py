"""Optional independent QF_LIA check of fresh 0010 evidence. Never supplies MCP proof receipts."""
from copy import deepcopy
from hashlib import sha256
import json
import operator
from pathlib import Path
import sys

import z3

from check_current_balance import ENTRY, MANAGED, OPS, current
from unified_balance_loans import settlement


def digest(obj):
    return sha256(json.dumps(obj, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def contracts(evidence):
    app, helpers, report, entry = (evidence[k] for k in ("application", "helpers", "scalar", "entry"))
    assert report["status"] == report["scalar_status"] == "VERIFIED"
    assert not report["primitive_boundaries"] and not report["no_behavioral_obligations"]
    assert entry["status"] == "CHECKED_CONDITIONAL"
    assert entry["numeric"]["helper"] == {"imports": {}, "version_hash": current.VERSIONS[OPS]}
    assert entry["stdlib"]["version_hash"] == current.VERSIONS["stdlib"]
    assert digest(report["contract_ir"]) == "aceb6e333151615e45c9010f6478b40fb8e822d8e0c84cb82d9e5ea747cc8b56"
    assert digest(app["verification_obligations"]) == "ee0d29589fb9a4faca11e0d5b6e7b1f2c13281da02ec3461b585b809d66dcd98"
    assert digest(entry["numeric"]["providers"]) == "e53448e8bd6aa40e300585cb4992b333b92bdff6e770ec5f1ee55663cd0d6a1a"
    verified = {}
    for check in report["checks"]:
        assert check["body"] == check["refinement"] == "verified"
        identity = report["identities"][check["function"]]
        impl = identity["implementation_hash"]
        pin = helpers["functions"][impl]["providedContractHash"]
        assert identity["required_or_public_contract_hash"] == identity["provided_contract_hash"] == pin
        verified[impl] = report["contract_ir"][impl][pin]
    assert len(verified) == len(report["checks"]) == len(helpers["functions"]) == 4
    row = app["functions"][ENTRY]
    source = row["canonicalBody"]
    assert sha256(source.encode()).hexdigest() == "1ccaff06b3a4bcd383dcf20b90d1c84b1514ef1cf1fb7e249ebbe07abfe0fb7c"
    # Bind the finite transaction model below to the two selector calls,
    # their operand order, the empty journal slice and the only publish point.
    markers = [
        "values [2] != 0", "if ! valid", "return 2 ; } let [source , destination , amount] = values",
        "let entry = [(amount , amount)]", "let before = (source , destination , & entry [.. 0])",
        "let [(debit , credit)] = entry", "match balance_ops :: status (source , destination , amount)",
        """Ok (1) => break 'transfer (& b"insufficient funds" [..] , before , 1)""",
        """Ok (2) => break 'transfer (& b"balance overflow" [..] , before , 1)""",
        "Ok (0) => ()",
        "let Ok (source_after) = balance_ops :: transfer (source , destination , amount , false)",
        "let Ok (destination_after) = balance_ops :: transfer (source , destination , amount , true)",
        "let Ok (true) = balance_ops :: audit (source , destination , source_after , destination_after , debit , credit)",
        '(& b"committed" [..] , (source_after , destination_after , & entry [..]) , 0)',
        "let (source_after , destination_after , ledger) = state",
    ]
    selected = {}
    for ref in row["packageReferences"]:
        if ref["package_slot"] != OPS:
            continue
        name = ref["qualified_interface"]
        evidence = entry["numeric"]["providers"][name]
        impl = evidence["implementation"]
        contract = ref["required_contract_hash"]
        assert helpers["functions"][impl]["providedContractHash"] == contract
        assert evidence["binding"]["interface"]["interface_hash"] == ref["required_interface_hash"]
        assert any(o["kind"] == "call_compatibility" and o["calleeImplHash"] == impl
                   and o["callerImplHash"] == ENTRY and o["callerRequiredContractHash"] == contract
                   for o in app["verification_obligations"].values())
        selected[name.split(".")[1]] = impl
    assert set(selected) == {"status", "transfer", "audit"}
    (call,) = report["calls"]
    assert call["caller_impl_hash"] == selected["transfer"]
    assert call["callee_impl_hash"] in set(verified) - set(selected.values())
    assert call["required_contract_hash"] == helpers["functions"][call["callee_impl_hash"]]["providedContractHash"]
    for text, native in [(source, False), (entry["native"]["rust_source"], True)]:
        for marker in markers:
            if native:
                for name, impl in selected.items():
                    marker = marker.replace("balance_ops :: "+name, "llmlang_source_"+impl)
            assert marker in text, marker
            text = text.split(marker, 1)[1]
    return {name: verified[impl] for name, impl in selected.items()}


def term(node, env):
    op = node["op"]
    if op in ("int","literal"):
        return z3.IntVal(node["value"])
    if op == "variable":
        return env[node["name"]]
    if op == "field":
        return env[node["state"], node["role"], ".".join(node["path"])]
    if op == "binary":
        op = dict(eq="==", le="<=", ge=">=", gt=">", add="+", sub="-", **{"and":"and","or":"or"})[node["operator"]]
        args = [node["left"], node["right"]]
    else:
        args = node["args"]
    fn = {"==":operator.eq,"<=":operator.le,">=":operator.ge,">":operator.gt,
          "+":operator.add,"-":operator.sub,"and":z3.And,"or":z3.Or,"not":z3.Not}[op]
    return fn(*(term(a,env) for a in args))


def prove(evidence):
    public = contracts(evidence)
    source, destination, amount, status, left, right = z3.Ints("source destination amount status left right")
    passed = z3.Bool("audit")
    maximum = 2**64 - 1
    solver = z3.SolverFor("QF_LIA")
    solver.set(timeout=5000)

    def require(result, *facts):
        solver.push()
        solver.add(*facts)
        actual = solver.check()
        assert actual == result, (actual, solver.model() if actual == z3.sat else solver.reason_unknown())
        solver.pop()

    def post(name, result, *args):
        spec = public[name]
        assert not spec["requires"] and not spec["errors"]
        env = dict(zip([p["name"] for p in spec["parameters"]],args,strict=True), result=result)
        return z3.And(*(term(p,env) for p in spec["ensures"]))

    solver.add(source >= 0, destination >= 0, amount > 0, source <= maximum, destination <= maximum, amount <= maximum)
    # Establish a witness for every input before assuming any helper
    # postcondition. Otherwise inconsistent promises could hide a case.
    code = z3.If(amount > source, 1, z3.If(destination + amount > maximum, 2, 0))
    debit = z3.If(code == 0, source - amount, source)
    credit = z3.If(code == 0, destination + amount, destination)
    require(z3.unsat, z3.Not(z3.And(
        post("status", code, source, destination, amount),
        post("transfer", debit, source, destination, amount, z3.BoolVal(False)),
        post("transfer", credit, source, destination, amount, z3.BoolVal(True)),
        post("audit", code == 0, source, destination, debit, credit, amount, amount))))
    solver.add(post("status", status, source, destination, amount))
    # These specifications are total for typed arguments. Instantiate both
    # on refused inputs too, to check the helper's own unchanged-state promise.
    for result, recipient in [(left,False),(right,True)]:
        solver.add(post("transfer", result, source, destination, amount, z3.BoolVal(recipient)))
    solver.add(post("audit", passed, source, destination, left, right, amount, amount))
    success = status == 0
    require(z3.sat, success, source + destination > maximum)
    require(z3.sat, status == 1, destination + amount > maximum)
    require(z3.sat, status == 2)
    require(z3.unsat, success, z3.Not(passed))
    require(z3.unsat, z3.Not(success), z3.Or(left != source, right != destination))
    require(z3.unsat, z3.Or(left < 0, right < 0, left > maximum, right > maximum))
    committed = z3.And(success, passed)
    view = {
        "source.initial":source, "destination.initial":destination, "amount":amount, "status":status,
        "source.balance":z3.If(committed,left,source), "destination.balance":z3.If(committed,right,destination),
        "journal.entries":z3.If(committed,1,0), "journal.debit":z3.If(committed,amount,0),
        "journal.credit":z3.If(committed,amount,0),
    }

    def valid(values):
        return term(settlement(), {("current","self",k):v for k,v in values.items()})

    require(z3.unsat, z3.Not(valid(view)))
    # Reuse each exact managed domain predicate as a mathematical goal.
    # This establishes the state relation only, never an atomic runtime.
    env = {("before","source","balance"):source, ("before","destination","balance"):destination}
    for key in ("entries","debit","credit"):
        env["before","journal",key] = z3.IntVal(0)
    for path, value in view.items():
        if "." in path:
            for phase in ("after","current"):
                env[(phase,*path.split("."))] = value
    domain = MANAGED["transfer_contract"]()
    assert len(domain["rules"]) == 7
    for rule in domain["rules"]:
        assert rule["check_boundary"] == "transaction_commit"
        require(z3.unsat, committed, z3.Not(term(rule["predicate"],env)))
    require(z3.sat, committed, z3.Not(valid(view | {"destination.balance":left})))
    require(z3.sat, status == 1, z3.Not(valid(view | {"journal.entries":z3.IntVal(1)})))
    require(z3.sat, status == 2, z3.Not(valid(view | {"destination.balance":z3.IntVal(0)})))
    require(z3.unsat, success, post("audit",z3.BoolVal(True),source,destination,left,right,amount,z3.IntVal(0)))
    print("Z3", z3.get_version_string(), "13 UNSAT, 6 SAT")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("requires Python assertions")
    file, sqlite = map(Path, sys.argv[1:])
    for name in ("O0.json","O3.json"):
        assert (file/name).read_bytes() == (sqlite/name).read_bytes()
    for root in (file, sqlite):
        record = json.loads((root/"evidence.json").read_text())
        prove(record)
        for section, key in [("scalar","checks"),("entry","numeric"),("application","verification_obligations")]:
            wrong = deepcopy(record)
            if key == "checks":
                wrong[section][key][0]["body"] = "unknown"
            elif key == "numeric":
                wrong[section][key]["providers"]["balance_ops.audit"]["implementation"] = "0"*64
            else:
                wrong[section][key].popitem()
            try:
                contracts(wrong)
            except AssertionError:
                continue
            raise AssertionError("accepted changed "+key)
