"""Independent readback, release accounting and ordinary publication audit."""
from collections import Counter
from copy import deepcopy
from hashlib import sha256
from itertools import product
from pathlib import Path
import json
import re
import sys

ORDER = ["reference","skip","move","retain","alias","wrong"]


def require(value, message):
    if not value:
        raise ValueError(message)


def encoded(obj):
    return json.dumps(obj, separators=(",",":"), sort_keys=True)


def trace(body, record, cap, mode):
    # Split at branch boundaries. Match constructors at their source positions.
    parts = re.split(r"if count == (\d)i64 && failure == (\d)i64 \{ ",body)
    require(parts.pop(0) == "{ " and len(parts) == 6*(cap+1), "domain")
    rows = []
    failed = []
    for n,f in product(range(cap+1),range(2)):
        a,b,code = parts[:3]
        del parts[:3]
        require((int(a),int(b)) == (n,f), "guard")
        moved = mode == "move" and n > 0 and f == 1
        if moved:
            require(code.startswith("let held = { "), "inner scope")
            code = code.removeprefix("let held = { ")
        acquired = []
        for tag in range(n):
            value = 0 if mode == "alias" else tag
            keep = int(mode == "skip" and f and tag == n-1)
            literal = f"let owner{tag} = Record_{record} {{ tag : {value}i64 , live : 1i64 , keep : {keep}i64 }} ; "
            require(code.startswith(literal), "constructor")
            code = code[len(literal):]
            acquired.append([value,keep])
        suffix = f"owner{n-1} }} ; " if moved else ""
        if f:
            suffix += "return 0i64 ; " if mode == "wrong" else "return 1i64 ; "
        suffix += "} " if parts else "} return 0i64 ; }"
        require(code == suffix, "edge")
        if mode not in ORDER[:3]:
            continue
        inner = acquired[:-1] if moved else acquired
        disposals = [[t,1,k] for t,k in reversed(inner)]
        # O1 itself is invariant under permutations of valid releases.
        released = Counter(t for t,pre,post in disposals if (pre,post) == (1,0))
        if released != Counter(range(n)):
            failed.append([n,f])
        rows.append(dict(count=n,failure=f,acquired=acquired,disposals=disposals,
                         outer_disposal=[n-1,1,0] if moved else None,result=f,
                         edge="move" if moved else "return" if f else "fallthrough"))
    expected = [[n,1] for n in range(1,cap+1)] if mode in ("skip","move") else []
    require(failed == expected, "counterexamples")
    return rows,failed


def audit(row, label, binary, cap):
    d,t,p = row["draft"],row["tables"],row["preview"]
    ids = d["identities"]
    ns = "owner_scope" if cap == 3 else "dev_scope"
    require(row["label"] == label and row["binary"] == binary, "identity")
    require(d["revision"] == p["revision"] == 1 and d["workspace_id"] == p["workspace_id"]
            and row["request"] == dict(workspace_id=d["workspace_id"],expected_revision=1), "revision")
    require(d["manifest"]["language_version"] == "2.5.8.1.1" and not d["manifest"]["dependencies"],"manifest")
    link, = t["structure_bindings"].values()
    version, = t["versions"]
    record = ids["record"]
    require(link == dict(name=ns+".Owner",structImplHash=record,versionHash=version), "structure binding")
    require(t["structures"][record]["canonicalDeclaration"] == dict(name=ns+".Owner",copyPolicy="forbidden",
            cleanup="dispose",fields=[dict(name=x,kind=dict(scalar="I64")) for x in ("tag","live","keep")]),"owner")
    require(len(t["bindings"]) == len(t["functions"]) == len(t["interfaces"]) == 2,"closure")
    for name,contract,api in [("exercise","strong",".exercise"),("dispose","plain",".Owner.dispose")]:
        i = ids[name+"_api"]
        require(dict(versionHash=version,interfaceHash=i,implHash=ids[name],os="",arch="") in t["bindings"].values(),"binding")
        require(t["interfaces"][i]["name"] == ns+api and t["interfaces"][i]["publicContractHash"] == ids[contract]
                and t["functions"][ids[name]]["providedContractHash"] == ids[contract],"contract")
    fn,drop = (t["functions"][ids[x]] for x in ("exercise","dispose"))
    sig,dsig = (r["functionSignatureHash"] for r in (fn,drop))
    receiver = encoded(dict(borrow="exclusive",type=dict(struct_impl_hash=record)))
    require(t["function_signatures"][sig]["functionSignatureContent"] == "(count: I64, failure: I64) -> I64"
            and t["function_signatures"][dsig]["functionSignatureContent"] == f"safe (self: {receiver}) -> Unit","signature")
    require(drop["canonicalBody"] == ("{ self.live = 1i64; }" if label=="retain" else "{ self.live = self.keep; }"), "disposer")
    rules = {(x["kind"],x["predicate"]["expression"]):x["ruleHash"] for x in t["contract_rules"].values()
             if x["contractHash"] == ids["strong"]}
    require(len(t["contract_rules"]) == len(rules) == 3,"rule set")
    pins = [rules["requires",f"0 <= count <= {cap}"],rules["requires","0 <= failure <= 1"],rules["ensures","result == failure"]]
    q = dict(model="lexical-owner/1",manifest=d["manifest"],cap=cap,rules=pins,record=record,version=version,
             implementation=ids["exercise"],interface=ids["exercise_api"],contract=ids["strong"],signature=sig,
             body=fn["canonicalBody"],dispose=ids["dispose"],dispose_api=ids["dispose_api"],dispose_body=drop["canonicalBody"],
             dispose_signature=dsig,dispose_contract=ids["plain"])
    rows,failed = trace(q["body"],record,cap,label)
    proof = dict(subject=sha256(encoded(q).encode()).hexdigest(),rows=rows)
    require(len(p["run_ids"]) == len(set(p["run_ids"])) == 2, "behavioral runs")
    reply = p["report"]
    report = reply["report"]
    commit = row["commit"]
    result = commit.get("structuredContent") or json.loads(commit["content"][0]["text"])
    if label == "reference":
        require(reply["ok"] is True and report["status"] == "VERIFIED" and not report.get("unsupported")
                and not commit.get("isError") and result["version"] == "1" and result["revision"] == 1
                and re.fullmatch("[0-9a-f]{64}",result["snapshot_id"]), "admission")
        base = dict(implementation_hash=ids["exercise"],owner_proof=proof,status="VERIFIED",
                    solver_check=False,solver=dict(checker="native-lexical-owner/1"))
        role = dict(base,contract_hash=ids["strong"],rule_hash=pins[2])
        expected = [dict(base,kind="structure_cleanup",struct_impl_hash=record,disposer_hash=ids["dispose"]),
                    dict(role,kind="body_conformance",depends_on="structure_cleanup"),
                    dict(role,kind="public_refinement",depends_on="body_conformance",interface_hash=ids["exercise_api"])]
        require(encoded(report.get("sequence_checks")) == encoded(expected),"proof roster")
    else:
        require(reply["ok"] is False and report["status"] == "UNSUPPORTED" and not report.get("sequence_checks")
                and commit["isError"] and result["code"] == "VerificationFailed","refusal")
        repeated = result["verification"]["report"]
        require(repeated["ok"] is False and repeated["report"]["status"] == "UNSUPPORTED"
                and repeated["report"]["unsupported"] == report["unsupported"]
                and not repeated["report"].get("sequence_checks"), "commit evidence")
        cleanup, = [x for x in report["unsupported"] if x["kind"]=="structure_cleanup"]
        require(cleanup["implementation_hash"] == ids["exercise"] and cleanup["struct_impl_hash"] == record
                and encoded(cleanup.get("owner_counterexample")) == encoded(proof if failed else None),"negative evidence")
    return dict(label=label,status=report["status"],cases=len(rows),failed=failed)


def controls(good,binary,cap):
    for key in ("revision","binary","binding","disposer","subject","omit","duplicate","edge",
                "post","role","dependency","commit"):
        r = deepcopy(good)
        checks = r["preview"]["report"]["report"]["sequence_checks"]
        proof = checks[0]["owner_proof"]
        last = proof["rows"][-1]
        if key == "revision":
            r["request"]["expected_revision"] = 2
        elif key == "binary":
            r["binary"] = "unrelated"
        elif key == "binding":
            next(iter(r["tables"]["bindings"].values()))["versionHash"] = "old"
        elif key == "disposer":
            r["tables"]["functions"][r["draft"]["identities"]["dispose"]]["canonicalBody"] = "{ self.live = 1i64; }"
        elif key == "subject":
            proof["subject"] = "wrong"
        elif key == "omit":
            last["disposals"].pop()
        elif key == "duplicate":
            last["disposals"].append(last["disposals"][0])
        elif key == "edge":
            last["edge"] = "fallthrough"
        elif key == "post":
            last["disposals"][0][2] = 1
        elif key == "role":
            checks[1] = checks[2]
        elif key == "dependency":
            checks[1]["depends_on"] = None
        else:
            r["commit"]["isError"] = True
        try:
            audit(r,"reference",binary,cap)
        except ValueError:
            print("rejected",key)
        else:
            raise ValueError(key)


if __name__ == "__main__":
    profile, data, exe = sys.argv[1:]
    cap = {"dev":2,"registered":3}[profile]
    binary = sha256(Path(exe).read_bytes()).hexdigest()
    rows = [json.loads(line) for line in Path(data).read_bytes().splitlines()]
    require([x["label"] for x in rows] == ORDER, "roster")
    for label,row in zip(ORDER,rows,strict=True):
        print(encoded(audit(row,label,binary,cap)))
    controls(rows[0],binary,cap)
