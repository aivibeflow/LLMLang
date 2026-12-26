"""Typed scalar assembly and ordinary Toolchain provider/caller checks."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys
from time import perf_counter_ns


HERE = Path(__file__).resolve().parent


def local(name):
    return {"local":name}


def var(name):
    return ["var",name]


def integer(value):
    return ["i64",int(value)]


def op(symbol,left,right):
    return ["bin",symbol,left,right]


def ret(term):
    return ["return",term]


def conditional(test,yes):
    return ["if",test,yes,[]]


def render(body,route):
    if route=="semantic":
        return body

    def expr(term):
        if isinstance(term,dict):
            refs = [json.dumps(term["callee_impl_hash"]),json.dumps(term["required_contract_hash"])]
            return "call("+", ".join(refs+[expr(arg) for arg in term["arguments"]])+")"
        tag,*args = term
        if tag == "bin":
            symbol,left,right = args
            return f"({expr(left)} {symbol} {expr(right)})"
        return json.dumps(args[0]) if tag == "bool" else str(args[0])

    def block(ops):
        strings = []
        for tag,*args in ops:
            if tag == "return":
                strings.append(f"return {expr(args[0])};")
            elif tag == "let":
                strings.append(f"let {args[0]} = {expr(args[1])};")
            else:
                test,then,other = args
                assert not other
                strings.append(f"if {expr(test)} {block(then)}")
        return "{ "+" ".join(strings)+" }"
    return block(body)


def helper(case,fields,gross,member=None,finish=ret):
    amount = integer(int(fields.get("amount",case["amount"])))
    threshold = integer(int(fields.get("threshold",case["threshold"])))
    meets = op(fields.get("boundary",">="),gross,threshold)
    if member is None:
        return [conditional(meets,[finish(amount)]),finish(integer(0))]
    cap,divisor = integer(fields["cap"]),int(fields["divisor"])
    cutoff = cap[1]*divisor-(fields["cap boundary"]=="early")
    quantity = gross
    if fields["rounding"] == "nearest":
        quantity = op("+",gross,integer(divisor//2))
    cap_case = [finish(cap)]
    member_case = [conditional(meets,[conditional(op("<",var("offer"),amount),[finish(amount)])]),finish(var("offer"))]
    if fields["selection"] == "stack":
        cap_case.insert(0,conditional(meets,[finish(op("+",cap,amount))]))
        member_case = [conditional(meets,[finish(op("+",var("offer"),amount))]),finish(var("offer"))]
    absent = [finish(integer(0))]
    if fields["nonmember"] == "ordinary":
        absent.insert(0,conditional(meets,[finish(amount)]))
    return [conditional(op("==",member,["bool",False]),absent),
            conditional(op(">=",gross,integer(cutoff)),cap_case),
            ["let","offer",op("/",quantity,integer(divisor))],*member_case]


def quote(case,fields,caller,implementation,contract):
    gross = var("gross")
    member = None if case["family"]=="T03" else var("member") if caller["membership"]=="passed" else ["bool",False]
    prefix = [["let","gross",op("*",var("u"),var("q"))]]
    if caller["bind"] == "inline":
        return prefix + helper(case,fields,gross,member,lambda value:ret(op("-",gross,value)))
    primary = gross if caller["bind"]=="gross" else var("u")
    ref = {"callee_impl_hash":implementation,"required_contract_hash":contract,
           "arguments":[primary]+([member] if member is not None else [])}
    return prefix+[ret(op("-",gross,ref))]


def exact(case,consumer=False):
    g = "(u * q)" if consumer else "g"
    discount = f"({g} - result)" if consumer else "result"
    threshold,amount = (case[name] for name in ("threshold","amount"))
    required = ["0 <= u <= 2000","1 <= q <= 20"] if consumer else ["0 <= g <= 40000"]
    basic = [f"{g} >= {threshold} or {discount} == 0", f"{g} < {threshold} or {discount} == {amount}"]
    if case["family"] == "T04":
        divisor,cap = (case[name] for name in ("divisor","cap"))
        basic = ["member or "+clause for clause in basic]
        cuts = sorted({0,threshold,(amount+1)*divisor,cap*divisor,40001})
        for low,high in zip(cuts,cuts[1:]):
            ordinary = amount if low>=threshold else 0
            earned = min(low//divisor,cap)
            if low>=cap*divisor:
                need = f"{discount} == {max(ordinary,cap)}"
            elif ordinary>0 and earned<=ordinary:
                need = f"{discount} == {ordinary}"
            else:
                need = f"({divisor} * {discount} <= {g} and {g} < {divisor} * ({discount} + 1))"
            basic.append(f"not member or {g} < {low} or {g} >= {high} or {need}")
    return [{"kind":kind,"predicate":text} for kind, group in (("requires",required),("ensures",basic)) for text in group]


def function(name,signature,source,contract,export=False):
    result = [{"op":"put_function","id":name,"signature":signature,"canonical_body":source,"provided_contract":contract}]
    if export:
        api = local(name+"_api")
        result.extend([{"op":"put_interface","id":name+"_api","name":name,"public_contract":contract},
                       {"op":"bind","interface":api,"implementation":local(name),"expected_implementation":None},
                       {"op":"put_export","interface":api,"declaration":{"abi":"linux-x86_64-sysv","symbol":"llmlang_c_"+name}}])
    return result


def evaluate(client,read_object,case,hfields,cfields,route,name):
    cost,traces = [],[]

    def rpc(operation,args):
        start = perf_counter_ns()
        result = client.client.call_tool(operation,args)
        cost.append({"tool":operation,"ns":perf_counter_ns()-start})
        traces.append({"tool":operation,"refused":result.get("isError",False)})
        payload = result.get("structuredContent") or json.loads(result["content"][0]["text"])
        return payload

    def scope(workspace):
        return {"workspace_id":workspace["workspace_id"],"expected_revision":workspace["revision"]}

    def write(workspace,key,edits):
        return rpc("apply_change_set",scope(workspace)|{"idempotency_key":key,"operations":edits})

    def build(snapshot,name):
        output = rpc("build_package",{"snapshot_id":snapshot,"target":"linux-x86_64","artifact_kind":"c_shared","optimize":False})
        assert not traces[-1]["refused"],output
        tick = perf_counter_ns()
        results = json.loads(subprocess.check_output([sys.executable,"-B",str(HERE/"oracle.py"),case["id"],output["artifact"],name]))
        cost.append({"tool":"independent_native_evaluator","ns":perf_counter_ns()-tick})
        results["artifact_sha256"] = sha256(Path(output["artifact"]).read_bytes()).hexdigest()
        return results

    bool_route = case["family"]=="T04"
    tail = ", member: Bool" if bool_route else ""
    hs,qs = f"(g: I64{tail}) -> I64",f"(u: I64, q: I64{tail}) -> I64"
    workspace = rpc("create_package",{"name":name,"language_version":"2.5.8.1.1"})
    helper_ast = helper(case,hfields,var("g"),var("member") if bool_route else None)
    hbody = render(helper_ast,route)
    half = write(workspace,"helper",[{"op":"set_version","version":"1","expected_version":None},
         {"op":"put_contract","id":"helper_goal","rules":exact(case)},
         {"op":"put_contract","id":"quote_goal","rules":exact(case,True)},
         *function("rebate",hs,hbody,local("helper_goal"))])
    assert not traces[-1]["refused"],half
    ids = half["identities"]
    quote_ast = quote(case,hfields,cfields,ids["rebate"],ids["helper_goal"])
    qbody = render(quote_ast,route)
    draft = write(half,"quote",function("quote",qs,qbody,ids["quote_goal"],export=True))
    result = {"canonicalBody":{"helper":hbody,"quote":qbody},"rpc":traces,"quote_native":None,"helper_native":None,
              "proof":None,"binding":None}
    if traces[-1]["refused"]:
        result.update({"status":"edit-refused","error_code":draft["code"]})
        return result,cost
    identity = draft["identities"]["quote"]
    workspace_id = draft["workspace_id"]
    canonical = {}
    for label,impl,tree in (("rebate",ids["rebate"],helper_ast),("quote",identity,quote_ast)):
        start = perf_counter_ns()
        frozen = read_object(client,f"llmlang://workspace/{workspace_id}/object/functions/{impl}")
        cost.append({"tool":"read_resource","ns":perf_counter_ns()-start})
        traces.append({"tool":"read_resource","refused":False})
        source = frozen["row"]["canonical_body"]
        assert source == render(tree,"text"),(label,source,render(tree,"text"))
        canonical[label] = source
    result["canonicalWorkspaceBodies"] = canonical
    result["frozen"] = {"revision":draft["revision"],"helper":ids["rebate"],"helper_contract":ids["helper_goal"],
                        "quote":identity,"quote_contract":ids["quote_goal"]}
    status = rpc("verify_workspace",scope(draft))["report"]
    detail = status["report"]
    witnesses = [sample for check in detail["checks"] for sample in check.get("body_counterexamples",[])
                 if sample.get("status")=="confirmed-source"]
    result["proof"] = {"ok":status["ok"],"status":detail["status"],"witnesses":witnesses,"calls":detail["calls"]}
    edges = [(call["caller_impl_hash"],call["callee_impl_hash"],call["required_contract_hash"]) for call in detail["calls"]]
    result["binding"] = edges==[(identity,ids["rebate"],ids["helper_goal"])]
    if not status["ok"]:
        result["status"] = "verification-refused"
        return result,cost
    if not result["binding"]:
        result["status"] = "structure-refused"
        return result,cost
    publication = rpc("commit_workspace",scope(draft))
    assert not traces[-1]["refused"],publication
    result["quote_native"] = build(publication["snapshot_id"],"quote")
    probe = rpc("open_workspace",{"snapshot_id":publication["snapshot_id"]})
    ref = {"callee_impl_hash":ids["rebate"],"required_contract_hash":ids["helper_goal"],
           "arguments":[var("g")]+([var("member")] if bool_route else [])}
    probed = write(probe,"helper-probe",[{"op":"set_version","version":"probe","expected_version":probe["version"]},
                    *function("helper_probe",hs,render([ret(ref)],route),ids["helper_goal"],export=True)])
    assert not traces[-1]["refused"],probed
    observed = rpc("commit_workspace",scope(probed))
    assert not traces[-1]["refused"],observed
    result["helper_native"] = build(observed["snapshot_id"],"helper_probe")
    result["status"] = "oracle-refused" if any(result[key]["mismatches"] for key in ("helper_native","quote_native")) else "accepted"
    return result,cost
