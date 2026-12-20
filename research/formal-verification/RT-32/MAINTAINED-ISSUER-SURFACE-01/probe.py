"""Read only the ordinary authenticated MCP capability surface; no evidence submission."""
import argparse,hashlib,json,subprocess,sys,tempfile
from pathlib import Path
HERE=Path(__file__).resolve().parent
def sha(f):
    with Path(f).open("rb") as x:return hashlib.file_digest(x,"sha256").hexdigest()
def stable(obj):return json.dumps(obj,sort_keys=True,separators=(",",":"),ensure_ascii=True)
def digest(obj):return hashlib.sha256(stable(obj).encode()).hexdigest()
def tree(root,rev):
    return subprocess.check_output(["git","-C",str(root),"rev-parse",rev+":draft"],text=True).strip()
def capture(src,serverbin):
    protocol=json.loads((HERE/"protocol.json").read_bytes())
    assert sha(serverbin)==protocol["binary_sha256"]
    assert tree(src,protocol["baseline"])==tree(src,protocol["preexisting_build_revision"])==protocol["common_exact_draft_tree"]
    exact=json.loads((HERE/"exact-sources.json").read_bytes())
    for p,ids in exact.items():
        actual=[subprocess.check_output(["git","-C",str(src),"rev-parse",x+":"+p],text=True).strip()
                for x in (protocol["baseline"],protocol["preexisting_build_revision"])]
        assert actual==ids and len(set(ids))==1
    sys.path.insert(0,str(src/"draft/build/server/tests"))
    from mcp_e2e import server, stop_suite_daemon
    full=None;cases={}
    for mode in protocol["stores"]:
        with tempfile.TemporaryDirectory(prefix="rt32-surface-") as scratch:
            state=Path(scratch)/"state"
            try:
                with server(serverbin,state,state_store=mode) as client:
                    t=client.request("tools/list")
                    rs=client.request("resources/templates/list")
                    positive=client.call("inspect_spg",{})
                    before={"tools":t,"resource_templates":rs,"empty_read":positive}
                    cases[mode]={k:digest(v) for k,v in before.items()}
                    assert set(t)=={"tools"} and set(rs)=={"resourceTemplates"}
                    names=sorted(x["name"] for x in t["tools"])
                    assert names==protocol["expected_tools"]
                    assert sorted(r["name"] for r in rs["resourceTemplates"])==protocol["expected_templates"]
                    catalog={x["name"]:x["inputSchema"] for x in t["tools"]}
                    for name in ("verify_workspace","commit_workspace"):
                        x=catalog[name]
                        assert sorted(x["properties"])==["expected_revision","run_process_cases","workspace_id"]
                        assert sorted(x["required"])==["expected_revision","workspace_id"]
                        assert x["additionalProperties"] is False
                    schema=catalog["import_package"]
                    assert sorted(schema["properties"])==sorted(schema["required"])==["path"]
                    assert schema["additionalProperties"] is False
                    assert positive=={"packages":[]},positive
                    if full is None:full=before
                    else:assert before==full
            finally:
                stop_suite_daemon(state)
    return {"source_match":protocol["common_exact_draft_tree"],"binary_sha256":sha(serverbin),
            "full_single_observation":full,"observed_stores":cases}
if __name__=="__main__":
    p=argparse.ArgumentParser()
    p.add_argument("source",type=lambda x:Path(x).resolve(strict=True))
    p.add_argument("server",type=lambda x:Path(x).resolve(strict=True));a=p.parse_args()
    print(stable(capture(a.source,a.server)))
