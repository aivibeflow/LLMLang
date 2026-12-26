"""ADR-054 exact concrete multiset lookup through ordinary HTTP MCP."""
from itertools import product
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from mcp_e2e import local, scope
from unified_cycle_e2e import create, session, verify, publish
from unified_record_mutation import COPY, SWAP, TARGET, apply, declarations, operation
from unified_record_package import pin
from unified_propagation_e2e import FORMS, PLAIN
from unified_size_spelling_e2e import public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package

TOOL = "find_functions_by_parameter_types"
LINUX = "linux-x86_64"
POINTS = {"package_name":"points"}
CLIENT = {"package_name":"client"}


def named(name, passing="any"):
    return {"type":{"name":name}, "passing":passing}


def exact(kind, passing="any"):
    return {"type":{"descriptor":kind}, "passing":passing}


def query(c,selection,params,*,target=LINUX,**kwargs):
    request = {"scope":selection,"parameters":params,**kwargs}
    if target:
        request["target"] = target
    return c.call(TOOL, request)


def structures(c):
    rows = declarations("points")
    rows.extend([dict(rows[2], id="other", name="points.Other"),
                 dict(rows[3], id="other_layout", structure=local("other")),
                 dict(rows[4], id="other_type", layout=local("other_layout"))])
    for key,name in (("range","Range"),("other","Other")):
        rows.append(dict(op="bind_structure",name="points."+name,structure=local(key),
                         expected_structure=None,**TARGET))
    return apply(c,create(c,"points"),"declarations",rows)


def different(base, key, reverse=False):
    ids = base["identities"]
    ops = operation(base,"points",method=key)
    first,second = ops[0]["signature"][1:].split(") ->")[0].split(", dest: ")
    second = "dest: "+second.replace(ids["range"],ids["other"])
    signature = "("+", ".join([second,first] if reverse else [first,second])+") -> I64"
    for row in ops[:2]:
        row["signature"] = signature
    return ops


def stage(c):
    base = structures(c)
    ab = different(base,"ab")
    ba = different(base,"ba",True)
    alias = different(base,"alias")[1:]
    alias[1]["implementation"] = local("ab")
    hidden = dict(ab[0],id="hidden",canonical_body=COPY.replace("return previous;","return dest.low;"))
    ops = ab + ba + alias + [hidden] + operation(base,"points")
    ops += operation(base,"points",SWAP,"swap","exclusive")
    ops += operation(base,"points",COPY.replace("return previous;","return source;"),"take","owned","owned")
    draft = apply(c,base,"api",ops)
    ids = {**base["identities"],**draft["identities"]}
    selection = scope(draft)
    verify(c,draft)
    before = c.call("inspect_workspace",dict(workspace_id=draft["workspace_id"]))
    found = check(c,selection,ids,True)
    assert before == c.call("inspect_workspace",dict(workspace_id=draft["workspace_id"]))
    eligible = query(c,selection,[named("points.Other"),named("points.Range")],
                     runtime_profile="auto",only_features=["lang.type.i64"])["matches"]
    assert len(eligible) == 3 and all(r["eligibility"]["required_features"] == ["lang.type.i64"] for r in eligible)
    assert c.call("inspect_workspace",dict(workspace_id=draft["workspace_id"])) == before
    selected, = [r for r in eligible if r.get("interface_name") == "points.ab"]
    name = selected["interface_name"].replace(".","::")
    def call(body):
        return dict(op="put_function",id="forward",provided_contract=ids["plain"],
                    signature=selected["function_signature_content"], canonical_body=body,**TARGET)
    for i,body in enumerate(("{ "+name+"(&mut *dest, &*source) }","{ dest.ab(source) }")):
        apply(c,draft,"wrong"+str(i),[call(body)],succeeds=False)
    draft = apply(c,draft,"ordered",[call("{ "+name+"(&*source, &mut *dest) }")])
    checked = verify(c,draft)["report"]["report"]["state_mutation_checks"]
    assert any(r.get("callee_impl_hash") == selected["impl_hash"] and r["argument_slots"] == [0,1]
               for r in checked)
    stale = c.call(TOOL,dict(scope=selection,parameters=[]),succeeds=False)
    assert stale["code"] == "StaleRevision"
    pub = publish(c,draft)
    ids.update(draft["identities"])
    print("records",pub["version_hash"])
    return pub,ids


def check(c,selection,ids,local_rows):
    a,b = named("points.Range"),named("points.Other")
    x,y = [exact({"struct_impl_hash":ids[k]}) for k in ("range","other")]
    before = c.call("inspect_spg",{"mode":"raw",**{k:v for k,v in selection.items() if k!="expected_revision"}})
    page = query(c,selection,[a,b])
    matches = page["matches"]
    assert page == query(c,selection,[y,x]) == query(c,selection,[b,a])
    expected = {"points.ab":ids["ab"],"points.ba":ids["ba"],"points.alias":ids["ab"]}
    public = [r for r in matches if "interface_name" in r]
    assert {r["interface_name"]:r["impl_hash"] for r in public} == expected,matches
    assert len(matches) == (6+int("forward" in ids) if local_rows else 3),matches
    if local_rows:
        assert {r["impl_hash"] for r in matches if "interface_name" not in r} == {ids[k] for k in ("ab","ba","hidden","forward") if k in ids}
    owner = before if local_rows else c.call("inspect_spg",dict(POINTS,mode="raw"))
    tables = owner["tables"]
    for row in matches:
        assert row["package_name"] == "points" and row["contract_hash"] == ids["plain"]
        stored = tables["functions"][row["impl_hash"]]
        assert stored["functionSignatureHash"] == row["function_signature_hash"]
        sig = tables["function_signatures"][row["function_signature_hash"]]["functionSignatureContent"]
        assert row["function_signature_content"] == sig
        assert (sig.index(ids["range"]) > sig.index(ids["other"])) == (row["impl_hash"] == ids["ba"])
        if "interface_name" in row:
            key = row["interface_name"].split(".")[-1]
            assert row["interface_hash"] == ids[key+"_api"]
            assert row["binding_target"] == TARGET
            assert row["version_hash"] == row["binding_version"]
        if "version_hash" in owner:
            assert row["version_hash"] == owner["version_hash"]
    first = query(c,selection,[a,b],limit=1)
    assert first["matches"] == matches[:1]
    cursor = first["next_cursor"]
    assert query(c,selection,[y,x],cursor=cursor)["matches"] == matches[1:]
    shared = named("points.Range","shared")
    exclusive = named("points.Range","exclusive")
    assert query(c,selection,[shared,shared])["matches"] == []
    assert query(c,selection,[exclusive,b])["matches"] == []
    assert query(c,selection,[a,b,x])["matches"] == []
    assert query(c,selection,[x,y],target=None)["matches"] == []
    assert query(c,selection,[x,y],target="linux-i686")["matches"] == []
    assert query(c,selection,[exact({"struct_impl_hash":"f"*64}),y])["matches"] == []
    for params,keys in (([a,shared],["replace"]),([exclusive,exclusive],["swap"]),
                        ([a,exclusive],["take","swap","replace"]),([dict(a,passing="value"),a],["take"])):
        found = query(c,selection,params)["matches"]
        assert {r["impl_hash"] for r in found} == {ids[k] for k in keys},found
    # Enumerate both possible assignments independently of the server's
    # counter algorithm. Mix a named and an exact selector of the same pin.
    pairs = {"replace": ("shared", "exclusive"), "swap": ("exclusive", "exclusive"),
             "take": ("value", "exclusive")}
    for left, right in product(("any", "shared", "exclusive", "value"), repeat=2):
        wanted = {ids[key] for key, modes in pairs.items() if any(
            left in ("any", first) and right in ("any", second)
            for first, second in (modes, modes[::-1]))}
        params = [dict(a, passing=left), dict(x, passing=right)]
        found = query(c, selection, params)["matches"]
        assert {r["impl_hash"] for r in found} == wanted, (params, found)
        assert len(found) == len(wanted) * (2 if local_rows else 1)
    # A different mode invalidates a cursor even if it would yield the same rows.
    restricted = [shared, dict(b, passing="exclusive")]
    assert query(c, selection, restricted)["matches"] == matches
    error = c.call(TOOL, dict(scope=selection, parameters=restricted, target=LINUX, cursor=cursor), succeeds=False)
    assert error["code"] == "InvalidArguments" and "cursor" in error["message"], error
    for params,opts in (([x,x],dict(cursor=cursor)),([x,y],dict(target="linux-i686",cursor=cursor)),
                        ([a,b],dict(target="host")),([a,b],dict(target="linux-i686")),
                        ([named("points.Unknown")],{}),([exact({"borrow":"shared","type":{"struct_impl_hash":ids["range"]}})],{}),
                        ([exact("Usize")],{}),([exact("Result<Bool,  I32>")],{})):
        c.call(TOOL,dict(dict(scope=selection,parameters=params,target=LINUX),**opts),succeeds=False)
    assert c.call("inspect_spg",{"mode":"raw",**{k:v for k,v in selection.items() if k!="expected_revision"}}) == before
    return matches


def repin(c,ids,client):
    # The query only sees client.number. The dependency changes while
    # both local matches and the client VersionHash remain identical.
    selector = [exact("I32")]
    original = query(c,CLIENT,selector)
    assert len(original["matches"]) == 2
    cursor = query(c,CLIENT,selector,limit=1)["next_cursor"]
    before = query(c,CLIENT,[named("points.Range"),named("points.Other")])
    params = [named("points.Range"),named("points.Other")]
    assert query(c,CLIENT,params,runtime_profile="auto",only_features=[])["matches"] == []
    records = query(c,CLIENT,params,runtime_profile="auto")["matches"]
    assert [dict(r, eligibility=e["eligibility"]) for r,e in zip(before["matches"],records)] == records
    assert len(records) == 3 and all(r["eligibility"]["required_features"] == ["lang.type.i64"] for r in records)
    eligible = query(c,CLIENT,selector,runtime_profile="auto")["matches"]
    assert len(eligible) == 1 and eligible[0]["interface_name"] == "client.number"
    assert eligible[0]["eligibility"]["verification_context_hash"]
    assert query(c,CLIENT,[exact("U32")])["matches"] == []
    mixed = query(c,CLIENT,[exact("I32"),exact("Bool")])
    assert mixed == query(c,CLIENT,[exact("Bool"),exact("I32")])
    assert {r["interface_name"] for r in mixed["matches"] if "interface_name" in r} == {"client.left","client.right"}
    assert all(r["binding_target"] == {"arch":"","os":""} for r in mixed["matches"] if "interface_name" in r)
    parent = c.call("open_workspace",POINTS)
    updated = apply(c,parent,"new_binding",[dict(op="bind",interface=ids["alias_api"],
        implementation=ids["hidden"],expected_implementation=ids["ab"],**TARGET)])
    verify(c,updated)
    changed = publish(c,updated)
    refusal = c.call(TOOL,dict(scope=CLIENT,parameters=selector,target=LINUX),succeeds=False)
    assert refusal["code"] == "MissingDependency",refusal
    update = apply(c,c.call("open_workspace",CLIENT),"repin",[pin(changed["version_hash"])])
    verify(c,update)
    current = publish(c,update)
    assert current["version_hash"] == client["version_hash"] and current["imports"] != client["imports"]
    assert query(c,CLIENT,selector) == original
    error = c.call(TOOL,dict(scope=CLIENT,parameters=selector,target=LINUX,cursor=cursor),succeeds=False)
    assert error["code"] == "InvalidArguments" and "cursor" in error["message"]
    after = query(c,CLIENT,[named("points.Other"),named("points.Range")])
    assert before != after
    alias, = [r for r in after["matches"] if r["interface_name"] == "points.alias"]
    assert alias["binding_version"] == changed["version_hash"] and alias["impl_hash"] == ids["hidden"]
    assert alias["interface_hash"] == ids["alias_api"]


def sums(c):
    changes = [PLAIN]
    for key in ("retain","both","plain_result","plain_option"):
        changes.extend(public_function("flow",key,*FORMS[key]))
    ws = apply(c,create(c,"flow"),"sums",changes)
    verify(c,ws)
    pub = publish(c,ws)
    return pub,ws["identities"]


def check_sums(c,ids):
    selection = dict(package_name="flow")
    for name,key in (("Result<Bool, I32>","plain_result"),("Option<Bool>","plain_option")):
        rows = query(c,selection,[exact(name)]*2,target=None)["matches"]
        assert len(rows) == 2 and {r["impl_hash"] for r in rows} == {ids[key]},rows
        public, = [r for r in rows if "interface_name" in r]
        assert public["binding_target"] == {"arch":"","os":""}
        eligible, = query(c,selection,[exact(name)]*2,runtime_profile="auto",only_features=[])["matches"]
        assert eligible["eligibility"]["required_features"] == []
        assert dict(public,eligibility=eligible["eligibility"]) == eligible
    for malformed in ("Option<>", "Option<Bool,Bool>", "Result<I32>", "Result<Bool,,I32>",
                      "Option<Bool>junk", "Result<Bool,>", "Option<Result<I32>>", "Option<Bool><I32>",
                      {"option": "Option<>"}, {"result": ["Bool", "Result<>"]}):
        error = c.call(TOOL, dict(scope=selection, parameters=[exact(malformed)]), succeeds=False)
        assert error["code"] == "InvalidArguments", (malformed, error)
    for absent in ("Option<Result<Bool,I32>>", "Result<Option<Bool>,Result<U8,I32>>"):
        assert not query(c, selection, [exact(absent)], target=None)["matches"]
    for generic in ("Option<T>","Result<T,E>"):
        assert query(c,selection,[exact(generic)]*2,target=None)["matches"] == []


def run(server,work):
    with session(server,work/"author") as c:
        provider,ids = stage(c)
        check(c,POINTS,ids,True)
        draft = apply(c,create(c,"client"),"imports",[pin(provider["version_hash"]),PLAIN,
            *public_function("client","number","(v: I32) -> I32","{ return v; }"),
            *public_function("client","left","(v: I32, on: Bool) -> I32","{ return v; }"),
            *public_function("client","right","(on: Bool, v: I32) -> I32","{ return v; }")])
        verify(c,draft)
        expected = check(c,scope(draft),ids,False)
        client = publish(c,draft)
        assert check(c,CLIENT,ids,False) == expected
        flow,functions = sums(c)
        check_sums(c,functions)
        packages = [provider,client,flow]
        paths = [clean_git_package(work/pub["package_name"],pub) for pub in packages]
    for backend in ("file","sqlite"):
        with session(server,work/backend,backend) as c:
            for path,pub in zip(paths,packages):
                assert c.call("import_package",dict(path=str(path)))["version_hash"] == pub["version_hash"]
            check(c,POINTS,ids,True)
            assert check(c,CLIENT,ids,False) == expected
            check_sums(c,functions)
            repin(c,ids,client)
            print(backend,"recovered, ordered calls, sums and repin passed")


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        run(Path(sys.argv[1]).resolve(),Path(tmp))
