"""Ordinary paired static/runtime managed compatibility and exact receiver admissions."""
import argparse
from hashlib import file_digest, sha256
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE=Path(__file__).resolve().parent
PLAN=json.loads((HERE/"protocol.json").read_bytes())
SERVER_SHA="4db46b163b456f0af4154825b237afbb8225e19a2f7f2b74482ddfa4d59e3eaf"
FRAMES=[]


def digest(path):
    with Path(path).open("rb") as f:
        return file_digest(f, "sha256").hexdigest()


def archive_bytes(path):
    files={}
    for p in sorted(Path(path).rglob("*")):
        if p.is_file():
            files[p.relative_to(path).as_posix()]=digest(p)
    return files


def body(name, ids, mode, fixture, values):
    def entry(field, value, kind="Account"):
        return f"{field}: record::{name}::{kind} {{ balance: {value}i64 }}"
    left,right=(fixture[key] for key in ("source","destination"))
    records=[entry(left,8),entry(right,5)]
    if "marker" in fixture["fields"]:
        records.insert(0,"marker: 29i64")
    literal=", ".join(records)
    a,b=values
    return f'''{{
      match region_admit("{ids[mode]}", "{ids['record']}", record::{name}::Ledger {{ {literal} }},
                         [("source", "{left}"), ("destination", "{right}")]) {{
         Some(mut owner) => region_update(&mut owner, 0i64, |draft, request| {{
              draft.{left}.balance = {a}i64;
              draft.{right}.balance = {b}i64;
              true
         }}),
         None => false,
      }}
    }}'''


def field(role, time="current"):
    return {"op":"field", "role":role,"state":time,"path":["balance"]}


def binary(op,l,r):
    return {"op":"binary","operator":op,"left":l,"right":r}


def projection(value, root):
    if isinstance(value,dict):
        return {key:projection(item,root) for key,item in value.items()}
    if isinstance(value,list):
        return [projection(item,root) for item in value]
    if isinstance(value,str):
        return value.replace(str(root),"<isolated-research>")
    return value


def measure(client, state, tag, layout):
    from mcp_e2e import apply_request, local, scope, read_object
    from region_package_read_target import managed_argument
    from associated_operations_target import EDITION, PLAIN, version, function, publish_as

    def call(label, params, succeeds=True):
        answer=client.call(label, params, succeeds=succeeds)
        FRAMES.append({"label":tag,"method":label,"request":projection(params,state),
                       "response":projection(answer,state),"expected_tool_success":succeeds})
        return answer

    def update(ws,rev,key,ops,succeeds=True):
        return call("apply_change_set",apply_request(ws,rev,key,ops),succeeds=succeeds)

    def constructor(key,alias,fields):
        name_f=f"{name}.{alias}"
        return [{"op":"put_structure","id":key,"name":name_f,"parents":[],
                 "fields":fields,"copy_policy":"copyable"},
                {"op":"bind_structure","name":name_f,"structure":local(key),"expected_structure":None}]

    def domain(mode):
        return {"op":"put_state_contract","id":mode,"kind":"domain","state_signature":{
                 "compatibility":mode,"roles":[{"name":r,"shape":{"struct_impl_hash":local("account")}}
                                                for r in ("source","destination")]},
                 "rules":[
                     {"kind":"invariant","check_boundary":"transaction_commit",
                      "predicate":binary("eq",binary("add",field("source"),field("destination")),{"op":"int","value":13})},
                     {"kind":"transition","check_boundary":"transaction_commit",
                      "predicate":binary("ge",field("destination","after"),field("destination","before"))},
                 ]}

    name="managed_mode_"+tag
    created=call("create_package",{"name":name,"language_version":EDITION})
    ws=created["workspace_id"]
    initial=update(ws,created["revision"],"declarations",[
        version("1"),PLAIN,
        *constructor("account","Account",[{"name":"balance","type":"I64"}]),
        *constructor("record","Ledger",[
            {"name":member,"type":"I64" if member=="marker" else {"struct_impl_hash":local("account")}}
            for member in layout["fields"]]),
        domain("static"),domain("runtime"),
    ])
    ids=initial["identities"]
    assert ids["static"]!=ids["runtime"]
    mapping={r:layout[r] for r in ("source","destination")}
    clean=call("inspect_workspace",{"workspace_id":ws})
    assert clean["revision"]==initial["revision"]
    typed={}
    for mode in ("static","runtime"):
        descriptor=dict(ids,domain=ids[mode])
        share=managed_argument(descriptor,"shared",mapping)
        owner=managed_argument(descriptor,"owned",mapping)
        typed[mode]=[
            ("peek",f"(receiver: {share}) -> I64",
             "{ region_read(receiver, |view| view." + mapping["source"] + ".balance) }"),
            ("forward",f"(receiver: {owner}) -> {owner}","{ return receiver; }"),
        ]
    for name_f,sig,src in typed["static"]:
        error=update(ws,initial["revision"],"static-"+name_f,[
            function(name_f,sig,src,ids["plain"]),
            *publish_as(name_f,contract=ids["plain"]),
        ],succeeds=False)
        assert "managed reads require runtime domain compatibility" in error["message"], error
        assert call("inspect_workspace",{"workspace_id":ws})==clean

    def probes(values,replacement=False):
        ops=[]
        for mode in ("static","runtime"):
            name_f=mode+"_probe"
            id_f=name_f+"_next" if replacement else name_f
            ops.append(function(id_f,"() -> Bool",body(name,ids,mode,layout,values),ids["plain"]))
            if replacement:
                ops.append({"op":"bind","interface":first_ids[name_f+"_api"],
                            "implementation":local(id_f),"expected_implementation":first_ids[name_f]})
            else:
                ops.extend(publish_as(id_f,contract=ids["plain"]))
        return ops

    first=update(ws,initial["revision"],"runtime-typed-and-v1",[
        *[op for f,sig,src in typed["runtime"]
          for op in [function(f,sig,src,ids["plain"]),*publish_as(f,contract=ids["plain"])]],
        *probes((7,6)),
        function("runtime_bad","() -> Bool",body(name,ids,"runtime",layout,(6,6)),ids["plain"]),
        *publish_as("runtime_bad",contract=ids["plain"]),
        function("main","() -> ExitStatus",
                 f"{{ if {name}::static_probe() && {name}::runtime_probe() && !{name}::runtime_bad() {{ 0 }} else {{ 1 }} }}",
                 ids["plain"]),*publish_as("main",contract=ids["plain"]),
    ])
    first_ids=first["identities"]

    versions=[]
    for number,change in [(1,first),(2,None)]:
        if number==2:
            loaded=call("open_workspace",{"snapshot_id":versions[0]["snapshot"]})
            change=update(loaded["workspace_id"],loaded["revision"],"v2",[version("2","1"),*probes((6,7),True)])
        report=call("verify_workspace",scope(change))
        assert report["report"]["ok"], report
        info=report["report"]["report"]
        programs=change["identities"]
        subject=programs["static_probe" if number==1 else "static_probe_next"]
        runtime=programs["runtime_probe" if number==1 else "runtime_probe_next"]
        proof=info["managed_region_checks"]
        subjects={subject, *[v["static_impl"] for v in versions]}
        assert {row["implementation_hash"] for row in proof}==subjects, proof
        assert all(row["status"]=="VERIFIED" and row["contract_hash"]==ids["static"]
                   and row["struct_impl_hash"]==ids["record"] and row["role_mapping"]==mapping for row in proof), proof
        assert len(proof)==3*len(subjects), proof
        assert {p["phase"] for p in proof}=={"admission","publication"}
        assert not any(p["implementation_hash"]==runtime for p in proof)
        pub=call("commit_workspace",scope(change))
        restored=call("import_package",{"path":pub["package_path"]})
        assert restored["snapshot_id"]==pub["snapshot_id"]
        for function_id,_,_ in typed["runtime"]:
            fn=first_ids[function_id]
            node=read_object(client,f"llmlang://snapshot/{pub['snapshot_id']}/object/functions/{fn}")
            assert node["row"]
        native=call("build_package",{"snapshot_id":pub["snapshot_id"],"target":"linux-x86_64","optimize":False})
        execution=subprocess.run([native["artifact"]],capture_output=True,timeout=15)
        assert execution.returncode==0 and not execution.stdout and not execution.stderr
        versions.append({"static_impl":subject,"runtime_impl":runtime,"snapshot":pub["snapshot_id"],
                         "artifact_sha256":digest(native["artifact"]),"outcome":execution.returncode,
                         "retained_static_subjects":sorted(subjects),
                         "build_verification_status":native.get("verification_status"),"static_proof_count":len(proof),
                         "package_path":pub["package_path"]})

    before=archive_bytes(versions[-1]["package_path"])
    loaded=call("open_workspace",{"snapshot_id":versions[-1]["snapshot"]})
    invalid=update(loaded["workspace_id"],loaded["revision"],"v3-statically-false",[
        version("3","2"),function("bad_static","() -> Bool",body(name,ids,"static",layout,(6,6)),ids["plain"]),
        {"op":"bind","interface":first_ids["static_probe_api"],"implementation":local("bad_static"),
         "expected_implementation":versions[-1]["static_impl"]},
    ])
    error=call("commit_workspace",scope(invalid),succeeds=False)
    assert error["code"]=="VerificationFailed"
    check=error["verification"]["failures"]
    assert any(f["kind"]=="managed-publication-rejected" and f["evidence"]["phase"]=="publication" for f in check)
    assert archive_bytes(versions[-1]["package_path"])==before and before
    for released in versions:
        del released["package_path"]
    return {"proof_modes":{k:ids[k] for k in ("record","static","runtime")},
            "receiver_ids":{k:first_ids[k] for k in ("peek","forward")},
            "versions":versions,"v2_archive_unchanged_file_count":len(before),
            "candidate_3":error["code"]}


def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--source",type=Path,required=True)
    ap.add_argument("--server",type=Path,required=True)
    ap.add_argument("--out",type=Path,required=True)
    args=ap.parse_args()
    assert digest(args.server)==SERVER_SHA
    sys.path.insert(0,str(args.source/"draft/build/server/tests"))
    from mcp_e2e import server, shutdown_suite_daemons
    results={}
    with TemporaryDirectory(prefix="managed-compatibility-boundary-") as tmp:
        state=Path(tmp)
        try:
            with server(args.server,state) as client:
                for key,layout in PLAN["layouts"].items():
                    results[key]=measure(client,state,key,layout)
        finally:
            args.out.write_text(json.dumps({"baseline":PLAN["baseline"],"server_sha256":SERVER_SHA,
                                          "layouts":results,"ordinary":FRAMES},sort_keys=True,indent=2)+"\n")
            shutdown_suite_daemons()


if __name__=="__main__":
    main()
