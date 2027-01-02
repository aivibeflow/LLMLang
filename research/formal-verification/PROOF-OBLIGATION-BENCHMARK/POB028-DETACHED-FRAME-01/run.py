"""Routine MCP verification of fresh local exact record-result candidates."""
import argparse, hashlib, json, os, shutil, sys
from pathlib import Path
from unittest.mock import patch
HERE=Path(__file__).resolve().parent
CONFIG=json.loads((HERE/'subjects.json').read_bytes())
def sha(p):
    with p.open("rb") as f:return hashlib.file_digest(f,"sha256").hexdigest()
def run_one(executable,d,label):
    from associated_operations_target import function,publish_as,version
    from mcp_e2e import apply_request, local, read_object, scope, server, stop_suite_daemon
    from package_certificates_target import traced_z3
    d.mkdir()
    wrapper,logs=traced_z3(d)
    catalog=d/'catalog'
    package=CONFIG["namespace"]
    kind=package+'.Snapshot'
    body=CONFIG["source"][label]
    method=CONFIG["function"]
    def captures():
        return [p.read_text() for p in sorted(logs.iterdir())]
    def call(client,method,data):
        x=client.client.call_tool(method,data)
        return {"response":x.get("structuredContent") or json.loads(x["content"][0]["text"]),
                "error":x.get("isError",False)}
    try:
        with patch.dict(os.environ,{"Z3":str(wrapper)}),server(executable,catalog) as client:
            workspace=client.call("create_package",{"name":package,"language_version":CONFIG["edition"]})
            operations=[
              version(CONFIG["version"]),
              {"op":"put_structure","id":"snapshot","name":kind,"parents":[],"fields":CONFIG["record"],"copy_policy":"copyable"},
              {"op":"bind_structure","name":kind,"structure":local("snapshot"),"expected_structure":None},
              {"op":"put_contract","id":"invariant","rules":[{"kind":"ensures","predicate":CONFIG["clause"]}]},
              function(method,CONFIG["signature"],body,local("invariant")),
              *publish_as(method,package+"."+method,local("invariant"))]
            response=call(client,"apply_change_set",apply_request(workspace["workspace_id"],0,label,operations))
            if response["error"]:
                return {"case":label,"authoring":response,"ledger":{"authoring":captures()}}
            work=response["response"]
            ids=work["identities"]
            base=f"llmlang://workspace/{work['workspace_id']}/object"
            stored={k:read_object(client,f"{base}/{table}/{ids[key]}") for k,(table,key) in
                    {"function":("functions",method),"interface":("interfaces",method+"_api"),
                     "record":("structures","snapshot"),"contract":("contracts","invariant")}.items()}
            tables=client.call("inspect_spg",{"workspace_id":work["workspace_id"],"table":"contract_rules"})["tables"]
            stored["rules"]=[r for r in tables["contract_rules"].values()
                             if r["contractHash"]==ids["invariant"]]
            assert len(stored["rules"])==1 and stored["rules"][0]["kind"]=="ensures"
            assert stored["rules"][0]["predicate"]["expression"]==CONFIG["clause"]
            start=captures()
            request=scope(work)
            preview=call(client,"verify_workspace",request)
            after=captures()
            publication=call(client,"commit_workspace",request)
            final=captures()
            return {"case":label,"source":body,"stored":stored,"identities":ids,"request":request,
                    "preview":preview,"publication":publication,
                    "ledger":{"authoring":start,"verify":after,"combined":final}}
    finally:
        stop_suite_daemon(catalog)
def main():
    p=argparse.ArgumentParser()
    p.add_argument("source",type=lambda x:Path(x).resolve(strict=True))
    p.add_argument("server",type=lambda x:Path(x).resolve(strict=True))
    p.add_argument("scratch",type=lambda x:Path(x).resolve())
    p.add_argument("archive",type=lambda x:Path(x).resolve())
    a=p.parse_args();a.scratch.mkdir()
    sys.path[:0]=[str(a.source/'draft/build/server/tests'),str(a.source/'draft/build/server')]
    from mcp_e2e import shutdown_suite_daemons
    z3=Path(shutil.which(os.environ.get("Z3","z3"))).resolve(strict=True)
    out={"binary_sha256":sha(a.server),"z3_sha256":sha(z3),"cases":{}}
    try:
        for label in CONFIG["source"]:
            out["cases"][label]=run_one(a.server,a.scratch/label,label)
            a.archive.write_text(json.dumps(out,sort_keys=True,separators=(",",":"))+"\n")
    finally:
        shutdown_suite_daemons()
if __name__=="__main__":main()
