"""ADR-054 scoped observations of the logical 0010 runtime domain."""
import hashlib
import json
import os
import shutil
import subprocess
from unittest.mock import patch
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from unified_guarded_region import (M, NAME, TARGET, apply, clean_git_package, create, digest,
                                    local, public_function, publish, scope, session)

PATHS = dict(source="source.balance", destination="destination.balance", entries="journal.entries",
             debit="journal.debit", credit="journal.credit")
ROLES = dict(source="source", destination="destination", journal="journal")
KEYS = [*PATHS, "owned", "snapshot"]


def definitions():
    for op in list(M["declarations"](exact=True))[:12]:
        if op["op"] == "bind_structure_type":
            key = op["chosen_type"]["local"].removesuffix("_type")
            op = dict(op="bind_structure", name=op["name"], structure=local(key),
                      expected_structure=None, **TARGET)
        yield op
    name = NAME+".Snapshot"
    yield dict(op="put_structure", id="copy", name=name, parents=[], copy_policy="copyable",
               fields=[dict(name=k, type="I64" if k=="entries" else "U64") for k in PATHS])
    yield dict(op="put_structure_layout", id="copy_layout", structure=local("copy"),
               target_abi_profile=M["SYSTEM_V"], fields=[])
    yield dict(op="put_structure_type", id="copy_type", layout=local("copy_layout"))
    yield dict(op="bind_structure", name=name, structure=local("copy"), expected_structure=None, **TARGET)
    yield M["transfer_contract"]()
    yield dict(op="put_contract", id="plain", rules=[])


def operation(ids, key):
    handle = dict(mode="owned" if key=="owned" else "shared", domain_contract_hash=ids["domain"],
                  record=dict(struct_impl_hash=ids["ledger"]), role_mapping=ROLES)
    ty = json.dumps(dict(managed_region=handle),sort_keys=True,separators=(",",":"))
    if key=="snapshot":
        result = json.dumps(dict(struct_impl_hash=ids["copy"]),sort_keys=True,separators=(",",":"))
        fields = ", ".join(f"{name}: view.{path}" for name,path in PATHS.items())
        expression = "Record_"+ids["copy"]+" { "+fields+" }"
    else:
        result = "I64" if key=="entries" else "U64"
        expression = "view."+PATHS.get(key,PATHS["source"])
    arg = "&handle" if key=="owned" else "handle"
    ops = public_function(NAME,key,f"(handle: {ty}) -> {result}",
                          f"{{ return region_read({arg}, |view| {expression}); }}")
    ops[0].update(TARGET)
    ops[2].update(TARGET)
    ops[0]["provided_contract"]=ops[1]["public_contract"]=ids["plain"]
    return ops


def identity(value):
    return hashlib.sha256(json.dumps(value,sort_keys=True,separators=(",",":")).encode()).hexdigest()


def check(c,ws,ids):
    result=c.call("verify_workspace",scope(ws))["report"]
    assert result["ok"],str(result)[:650]
    r=result["report"]
    assert not r["checks"] and not r["managed_region_checks"],r.keys()
    rows={row["implementation_hash"]:row for row in r["managed_observations"]}
    assert set(rows)=={ids[k] for k in KEYS}==set(r["no_behavioral_obligations"])
    for key in KEYS:
        row=rows[ids[key]]
        assert row["status"]=="CHECKED"
        assert row["context_hash"]==identity(["llmlang-scoped-read/v1",
                                              {k:v for k,v in row.items() if k!="context_hash"}])
        types=["ledger","account","journal"]+(["copy"] if key=="snapshot" else [])
        assert row["layouts"]=={ids[k]:dict(layout_hash=ids[k+"_layout"],type_hash=ids[k+"_type"])
                                for k in types}
        assert row["handle"]==dict(mode="owned" if key=="owned" else "shared",
            record=dict(struct_impl_hash=ids["ledger"]),domain_contract_hash=ids["domain"],role_mapping=ROLES)
        expected=(dict(snapshot=[[name,path.split(".")] for name,path in PATHS.items()])
                  if key=="snapshot" else dict(scalar=PATHS.get(key,PATHS["source"]).split(".")))
        assert row["observation"]==expected
    return rows


def replay(c,ids,evidence):
    raw=c.call("inspect_spg",dict(package_name=NAME,mode="raw",include_record_graph=True))
    ws=c.call("open_workspace",dict(package_name=NAME))
    for name in KEYS:
        impl=ids[name]
        row=raw["tables"]["functions"][impl]
        assert row["bodyHash"]==digest("llmlang-semantic-ast/v1",row["semanticBody"])
        assert impl==digest("llmlang-implementation/v2",dict(function_signature_hash=row["functionSignatureHash"],
                body_hash=row["bodyHash"],provided_contract_hash=ids["plain"],**TARGET))
        assert evidence[impl]["signature_hash"]==row["functionSignatureHash"]
        edges={(e["relation"],e["target"]["key"]) for e in raw["record_graph"]["edges"] if e["source"]["key"]==impl}
        assert {("ManagedDomain",ids["domain"]),("Structure",ids["ledger"])}<=edges,edges
        if name=="snapshot":
            assert ("Structure",ids["copy"]) in edges
        op=operation(ids,name)[0]
        assert "|view|" in row["canonicalBody"] and "handle" in row["canonicalBody"]
        op["canonical_body"]=row["canonicalBody"]
        ws=apply(c,ws,"again_"+name,[op])
        assert ws["identities"][name]==impl


def controls(c,ids,evidence):
    ws=c.call("open_workspace",dict(package_name=NAME))
    for key,name,before,after in [
        ("borrow","owned","&handle","handle"),("extra","source","read(handle","read(&handle"),
        ("mutable","owned","&handle","&mut handle"),("capture","source","view.source","handle.source"),
        ("escape","source","view.source.balance","&view.source.balance"),
        ("mutation","source","view.source.balance","{ view.source.balance=0; 0 }"),
        ("wrong_kind","source","source.balance","journal.entries"),
        ("unmapped","source","view.source.balance","view.amount"),
        ("wrong_pin","snapshot","Record_"+ids["copy"],"Record_"+ids["ledger"]),
        ("duplicate","snapshot","credit: view","debit: view"),
        ("order","snapshot","source: view.source.balance, destination: view.destination.balance",
         "destination: view.destination.balance, source: view.source.balance"),
        ("missing","snapshot",", credit: view.journal.credit",""),
        ("alias","source",'"destination":"destination"','"destination":"source"'),
        ("partial","source",'"destination":"destination",',""),
        ("domain","source",ids["domain"],"a"*64),
        ("record","source",ids["ledger"],ids["journal"]),
        ("mode","snapshot",'"shared"','"owned"'),
    ]:
        op=operation(ids,name)[0]
        field="canonical_body" if before in op["canonical_body"] else "signature"
        assert before in op[field]
        op[field]=op[field].replace(before,after)
        err=apply(c,ws,key,[op],succeeds=False)
        assert err["code"] in ("ValidationFailed","InvalidArguments","InvalidArgument"),err
    assert c.call("inspect_workspace",dict(workspace_id=ws["workspace_id"]))["revision"]==ws["revision"]
    nonempty = dict(op="put_contract",id="promise",rules=[dict(kind="ensures",predicate="result == 0")])
    err=apply(c,ws,"unsupported",[nonempty,dict(operation(ids,"source")[0],
                                               provided_contract=local("promise"))],succeeds=False)
    assert "empty function clauses" in err["message"],err
    stale=dict(op="unbind_structure",name=NAME+".Account",expected_structure="f"*64,**TARGET)
    assert apply(c,ws,"stale",[stale],succeeds=False)["code"]=="Conflict"
    err=apply(c,ws,"withdraw",[dict(stale,expected_structure=ids["account"])],succeeds=False)
    assert "managed Linux type" in err["message"],err
    assert check(c,ws,ids)==evidence
    ws=c.call("open_workspace",dict(package_name=NAME))
    ops=operation(ids,"snapshot")
    ops[0]["canonical_body"]=ops[0]["canonical_body"].replace("view.source.balance","view.destination.balance")
    ops[2]["expected_implementation"]=ids["snapshot"]
    changed=apply(c,ws,"sibling",ops)
    new=changed["identities"]["snapshot"]
    assert new!=ids["snapshot"]
    result=c.call("verify_workspace",scope(changed))["report"]
    assert result["ok"]
    rows={row["implementation_hash"]:row for row in result["report"]["managed_observations"]}
    assert rows[new]["context_hash"]!=evidence[ids["snapshot"]]["context_hash"]
    assert rows[new]["observation"]["snapshot"][0]==["source",["destination","balance"]]


def capture(work):
    wrapper=work/"rustc"
    wrapper.write_text("""#!/usr/bin/env python3
import os, pathlib, shutil, sys
for arg in sys.argv[1:]:
    if pathlib.Path(arg).name=="package.rs":
        shutil.copyfile(arg, os.environ["OBSERVED_SOURCE"])
os.execv(os.environ["REAL_RUSTC"], [os.environ["REAL_RUSTC"], *sys.argv[1:]])
""")
    wrapper.chmod(0o755)
    return patch.dict(os.environ,dict(REAL_RUSTC=shutil.which("rustc"),RUSTC=str(wrapper),
                                      OBSERVED_SOURCE=str(work/"generated.rs")))


def native(work,built,ids,level):
    generated=(work/"generated.rs").read_text()
    fn={key:built["exports"][NAME+"."+key] for key in KEYS}
    brand=identity(["llmlang-managed-role-mapping/v1",ids["domain"],ROLES])
    hi,lo=int(brand[:32],16),int(brand[32:],16)
    checks=",".join(fn[key]+"(&region)" for key in PATHS)
    harness=f"""
#[test]
fn scoped_observation() {{
    use __llmlang_region::{{admit,update}};
    type A=Record_{ids["account"]};
    type J=Record_{ids["journal"]};
    type L=Record_{ids["ledger"]};
    let initial=L{{source:A{{balance:100}},destination:A{{balance:50}},
        journal:J{{entries:0,debit:0,credit:0}},amount:25,journal_credit:25}};
    fn valid(v:&L)->bool {{
        let j=v.journal;
        j.debit==j.credit && ((j.entries==0 && j.debit==0)||(j.entries==1 && j.debit>0))
    }}
    let region=admit::<_,{hi},{lo}>(initial,valid,|a,b| {{
        valid(b) && a.journal.entries==0 && b.journal.entries==1
           && a.source.balance.checked_sub(b.source.balance)==Some(b.journal.debit)
           && b.destination.balance.checked_sub(a.destination.balance)==Some(b.journal.credit)
           && a.source.balance as u128+a.destination.balance as u128
               == b.source.balance as u128+b.destination.balance as u128
    }}).unwrap();
    let copy=||{{let s={fn["snapshot"]}(&region);(s.source,s.destination,s.entries,s.debit,s.credit)}};
    let before=copy();
    assert_eq!(before,(100,50,0,0,0));
    for credit in [24,25] {{
        assert_eq!(update(&region,25,|draft,n| {{
            draft.source.balance-=n as u64;
            draft.destination.balance+=n as u64;
            draft.journal=J{{entries:1,debit:n as u64,credit}};
            assert_eq!(copy(),before);
            Some(true)
        }}),credit==25);
        let expected=if credit==25 {{(75,75,1,25,25)}} else {{before}};
        assert_eq!(copy(),expected);
        assert_eq!(({checks}),expected);
    }}
    assert_eq!(before,(100,50,0,0,0));
    assert_eq!({fn["owned"]}(region),75);
}}
"""
    source=work/"observed.rs"
    source.write_text(generated+harness)
    exe=work/"witness"
    cmd=["rustc","--edition=2021","--test","-Awarnings","-C","overflow-checks=yes",
         "-C",f"opt-level={level}",str(source)]
    subprocess.run([*cmd,"-o",str(exe)],check=True)
    subprocess.run([str(exe),"--exact","scoped_observation"],check=True)
    if level==0:
        swapped=dict(ROLES,source="destination",destination="source")
        stale=identity(["llmlang-managed-role-mapping/v1",ids["domain"],swapped])
        mismatch=harness.replace(f"_,{hi},{lo}",f"_,{int(stale[:32],16)},{int(stale[32:],16)}")
        for code,bad in [("E0308",mismatch),
                         ("E0382",harness.replace("(region),75);",f'(region),75); {fn["source"]}(&region);'))]:
            source.write_text(generated+bad)
            result=subprocess.run([*cmd,"--emit=metadata","-o",str(work/"bad.rmeta")],capture_output=True,text=True)
            assert result.returncode and code in result.stderr,result.stderr[:500]


def run(binary,work,store):
    with session(binary,work/"wire",store) as c:
        defs=list(definitions())
        layout=next(op for op in defs if op.get("id")=="account_layout")
        layout["fields"]=[dict(name="balance", options=[dict(byte_order="be")])]
        ws=apply(c,create(c,NAME),"defs",defs)
        err=apply(c,ws,"wire",operation(ws["identities"],"source"),succeeds=False)
        assert "managed host byte order" in err["message"],err
    with session(binary,work/"author",store) as c:
        ws=apply(c,create(c,NAME),"defs",list(definitions()))
        ids=ws["identities"].copy()
        for key in KEYS:
            ws=apply(c,ws,key,operation(ids,key))
            ids[key]=ws["identities"][key]
        evidence=check(c,ws,ids)
        pub=publish(c,ws)
        assert pub["version_hash"]=="881f8bae0047a23aae9c86d22a7d9c85db37521217924ca8033cc640f151d557"
        assert identity(evidence)=="ddf80e59be1105a77a3f526d3f89c7db41c5df7cebf54f1192b843b05e9de3cf"
        print(store,pub["version_hash"],identity(evidence),flush=True)
        clean_git_package(work/"git",pub)
    with capture(work), session(binary,work/"cold",store) as c:
        restored=c.call("import_package",dict(path=str(work/"git"/"checkout"/NAME)))
        assert restored["version_hash"]==pub["version_hash"]
        assert check(c,c.call("open_workspace",dict(package_name=NAME)),ids)==evidence
        replay(c,ids,evidence)
        controls(c,ids,evidence)
        for level in (0,3):
            built=c.call("build_package",dict(package_name=NAME,target="linux-x86_64",optimize=bool(level)))
            native(work,built,ids,level)


if __name__=="__main__":
    with TemporaryDirectory() as root:
        for backend in ("file","sqlite"):
            run(Path(sys.argv[1]).resolve(),Path(root)/backend,backend)
