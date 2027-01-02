"""Exact ordinary MCP editing, freezing, checking and local baseline publication."""
import ctypes
from hashlib import sha256
from time import perf_counter_ns

from oracle import INPUTS, expected


SIGNATURE = "(a: I64, q: I64) -> I64"
EXPRESSIONS = {"debit":"a - q","keep":"a","zero":"0"}


def local(name):
    return {"local":name}


def body(fields):
    boundary = fields["boundary"]
    floor = int(fields["floor"])
    yes,no = (EXPRESSIONS[fields[key]] for key in ("on success","on shortage"))
    if boundary == "always":
        return f"{{ return {yes}; }}"
    operator = "<=" if boundary == "inclusive" else "<"
    return f"{{ if q + {floor} {operator} a {{ return {yes}; }} return {no}; }}"


def rules(fields,floor):
    op,no_op = ("<=",">") if fields["boundary"] == "inclusive" else ("<",">=")
    clauses = [{"kind":"requires","predicate":"0 <= a <= 20"},
               {"kind":"requires","predicate":f"1 <= q <= {fields['max quantity']}"}]
    for slot,condition in (("on success",no_op),("on shortage",op)):
        kind = fields[slot]
        if kind != "free":
            clauses.append({"kind":"ensures","predicate":f"q + {floor} {condition} a or result == {EXPRESSIONS[kind]}"})
    return clauses


def body_ops(label,source,contract,sign=SIGNATURE):
    api = local(label+"_api")
    return [{"op":"put_function","id":label,"signature":sign,"canonical_body":source,"provided_contract":contract},
            {"op":"put_interface","id":label+"_api","name":label,"public_contract":contract},
            {"op":"bind","interface":api,"implementation":local(label),"expected_implementation":None},
            {"op":"put_export","interface":api,"declaration":{"abi":"linux-x86_64-sysv","symbol":"llmlang_c_"+label}}]


def scope(workspace):
    return {"workspace_id":workspace["workspace_id"],"expected_revision":workspace["revision"]}


class Session:
    def __init__(self,client,read_object):
        self.client = client
        self.read_object = read_object
        self.trace = []
        self.clock = []

    def call(self,name,args,*,succeeds=True):
        start = perf_counter_ns()
        value = self.client.call(name,args,succeeds=succeeds)
        self.clock.append({"operation":name,"ns":perf_counter_ns()-start})
        self.trace.append({"operation":name,"expected_revision":args.get("expected_revision"),
                           "returned_revision":value.get("revision"),"code":value.get("code")})
        return value

    def edit(self,workspace,key,ops):
        updated = self.call("apply_change_set",scope(workspace)|{"idempotency_key":key,"operations":ops})
        return updated | {"identities":workspace.get("identities",{}) | updated["identities"]}

    def resource(self,workspace,identity):
        start = perf_counter_ns()
        result = self.read_object(self.client,f"llmlang://workspace/{workspace['workspace_id']}/object/functions/{identity}")
        self.clock.append({"operation":"read_resource","ns":perf_counter_ns()-start})
        self.trace.append({"operation":"read_resource","implementation":identity,"revision":workspace["revision"]})
        return result

    def draft(self,name,fields,contract,floor,baseline=None):
        if baseline is None:
            workspace = self.call("create_package",{"name":name,"language_version":"2.5.8.1.1"})
            label,prior,version = "hold",None,"1"
        else:
            workspace = self.call("open_workspace",{"snapshot_id":baseline["snapshot"]})
            label,prior,version = "maintained",workspace["version"],name
        source = body(fields)
        changes = [{"op":"set_version","version":version,"expected_version":prior},
                   {"op":"put_contract","id":"goal","rules":rules(contract,floor)},
                   *body_ops(label,source,local("goal"))]
        workspace = self.edit(workspace,"first-candidate",changes)
        return workspace,self.freeze(workspace,label,source)

    def freeze(self,workspace,label,source):
        ids = workspace["identities"]
        routed = self.resource(workspace,ids[label])
        assert routed["row"]["canonical_body"] == source
        return {"label":label,"canonicalBody":source,"sha256":sha256(source.encode()).hexdigest(),
                "content_hash":routed["content_hash"],"revision":workspace["revision"],
                "implementation":ids[label],"interface":ids[label+"_api"],"contract":ids["goal"]}

    def repair(self,workspace,frozen,fields):
        source = body(fields)
        label,previous = frozen["label"],frozen["implementation"]
        if source == frozen["canonicalBody"]:
            return workspace,frozen
        ops = [{"op":"put_function","id":label,"signature":SIGNATURE,"canonical_body":source,
                "provided_contract":frozen["contract"],"previous":previous,"expected_hash":frozen["content_hash"]},
               {"op":"bind","interface":frozen["interface"],"implementation":local(label),"expected_implementation":previous},
               {"op":"remove_object","table":"functions","identity":previous,"expected_hash":frozen["content_hash"]}]
        updated = self.edit(workspace,"repair-candidate",ops)
        receipt = self.freeze(updated,label,source)
        assert receipt["contract"] == frozen["contract"] and receipt["interface"] == frozen["interface"]
        return updated,receipt

    def check(self,workspace):
        result = self.call("verify_workspace",scope(workspace))["report"]
        detail = result["report"]
        witnesses = [item for check in detail["checks"] for item in check.get("body_counterexamples",[])
                     if item.get("status") == "confirmed-source"]
        return {"status":detail["status"],"verified":result["ok"],"witnesses":witnesses}

    def baseline(self,fields,reference):
        workspace = self.call("create_package",{"name":"hold_maintenance_baseline","language_version":"2.5.8.1.1"})
        spec = [{"op":"set_version","version":"1","expected_version":None},
                {"op":"put_contract","id":"goal","rules":rules(reference,0)},
                *body_ops("hold",body(fields),local("goal")),
                {"op":"put_contract","id":"unaffected_goal","rules":[
                    {"kind":"requires","predicate":"0 <= a <= 20"},
                    {"kind":"ensures","predicate":"result == a"}]},
                *body_ops("unchanged", "{ return a; }", local("unaffected_goal"),"(a: I64) -> I64")]
        edited = self.edit(workspace,"baseline",spec)
        frozen = self.freeze(edited,"hold",body(fields))
        proof = self.check(edited)
        assert proof["verified"],proof
        lineage = {name:self.resource(edited,edited["identities"][name])["content_hash"] for name in ("hold","unchanged")}
        publication = self.call("commit_workspace",scope(edited))
        snapshot = publication["snapshot_id"]
        artifact = self.call("build_package",{"snapshot_id":snapshot,"target":"linux-x86_64","artifact_kind":"c_shared","optimize":False})
        lib = ctypes.CDLL(artifact["artifact"])
        quote, unchanged = lib.llmlang_c_hold,lib.llmlang_c_unchanged
        quote.argtypes,quote.restype = (ctypes.c_int64,ctypes.c_int64),ctypes.c_int64
        unchanged.argtypes,unchanged.restype = (ctypes.c_int64,),ctypes.c_int64
        assert all(quote(a,q)==expected(a,q,0) for a,q in INPUTS)
        assert all(unchanged(a)==a for a in range(21))
        return {"snapshot":snapshot,"all_inputs":len(INPUTS),"unaffected_inputs":21,"proof":proof,"frozen":frozen,
                "retained_identities":{name:edited["identities"][name] for name in lineage},"retained_content":lineage}

    def assert_retained(self,workspace,baseline):
        retained = {name:self.resource(workspace,identity)["content_hash"] for name,identity in baseline["retained_identities"].items()}
        assert retained == baseline["retained_content"]
        return retained
