"""Benign literal record-result argument admission matrix via canonical ordinary tools."""
import argparse,hashlib,json,os,shlex,shutil,subprocess,sys
from pathlib import Path
from unittest.mock import patch
HERE=Path(__file__).resolve().parent
S=json.loads((HERE/"subjects.json").read_bytes())
P=json.loads((HERE/"protocol.json").read_bytes())
def sha(p):
    with p.open("rb") as stream:return hashlib.file_digest(stream,"sha256").hexdigest()
def git(root,ref,path):
    return subprocess.check_output(["git","-C",str(root),"rev-parse",f"{ref}:{path}"],text=True).strip()
def captures(d):return [p.read_text() for p in sorted(d.iterdir())]
def trace_boogie(root):
    binary=Path(shutil.which(os.environ.get("BOOGIE","boogie"))).resolve(strict=True)
    assert sha(binary)==P["boogie_launcher_sha256"]
    folder=root/"boogie-wire"
    folder.mkdir()
    wrapper=root/"boogie"
    wrapper.write_text("#!/bin/sh\nif [ -f obligations.bpl ]; then\n"
                       +f"  cp obligations.bpl {shlex.quote(str(folder))}/$$.bpl || exit 1\n"
                       +"fi\n"
                       +f"exec {shlex.quote(str(binary))} \"$@\"\n")
    wrapper.chmod(0o700)
    return wrapper,folder
def probe(exe,d,name,signature):
    from associated_operations_target import function,publish_as,version
    from mcp_e2e import apply_request,local,read_object,scope,server,stop_suite_daemon
    from package_certificates_target import traced_z3
    d.mkdir()
    wrapper,journal=traced_z3(d);state=d/"catalog";boogie,boogie_wire=trace_boogie(d)
    ns=S["namespace"];decl=ns+".Out"
    def call(client,method,data):
        x=client.client.call_tool(method,data)
        return {"response":x.get("structuredContent") or json.loads(x["content"][0]["text"]),"error":x.get("isError",False)}
    try:
        with patch.dict(os.environ,{"Z3":str(wrapper),"BOOGIE":str(boogie)}),server(exe,state) as client:
            w=client.call("create_package",{"name":ns,"language_version":S["edition"]})
            ops=[version("1"),{"op":"put_structure","id":"out","name":decl,"parents":[],
                  "fields":[{"name":"slot","type":"U8"},{"name":"byte","type":"U8"}],"copy_policy":"copyable"},
                  {"op":"bind_structure","name":decl,"structure":local("out"),"expected_structure":None},
                  {"op":"put_contract","id":"rule","rules":[{"kind":"ensures","predicate":S["claim"]}]},
                  function("probe",signature,S["body"],local("rule")),
                  *publish_as("probe",ns+".probe",local("rule"))]
            applied=call(client,"apply_change_set",apply_request(w["workspace_id"],0,"signature-ladder",ops))
            if applied["error"]:return {"case":name,"authoring":applied,"solver_wire":captures(journal),"boogie_inputs":captures(boogie_wire)}
            selected=applied["response"]; ids=selected["identities"]
            base=f"llmlang://workspace/{selected['workspace_id']}/object"
            fn=read_object(client,f"{base}/functions/{ids['probe']}")["row"]
            api=read_object(client,f"{base}/interfaces/{ids['probe_api']}")["row"]
            existing=client.call("inspect_spg",{"workspace_id":selected["workspace_id"],"table":"contract_rules"})
            rules=[r for r in existing["tables"]["contract_rules"].values() if r["contractHash"]==ids["rule"]]
            assert len(rules)==1 and rules[0]["predicate"]["expression"]==S["claim"]
            verify=call(client,"verify_workspace",scope(selected))
            return {"case":name,"function":fn,"interface":api,"identities":ids,"rule":rules[0],
                    "verify":verify,"solver_wire":captures(journal),"boogie_inputs":captures(boogie_wire)}
    finally:
        stop_suite_daemon(state)
def main():
    q=argparse.ArgumentParser()
    for arg in ("source","exe","scratch","output"):q.add_argument(arg,type=lambda v:Path(v).resolve())
    a=q.parse_args()
    assert sha(a.exe)==P["binary_sha256"]
    assert all(git(a.source,P[k],"draft")==P["common_draft_tree"] for k in ("base","exact_build_revision","prior_stock_measured_source"))
    for path,h in json.loads((HERE/"original-blobs.json").read_bytes()).items():assert git(a.source,P["base"],path)==h
    z=Path(shutil.which(os.environ.get("Z3","z3"))).resolve(strict=True)
    assert sha(z)==P["z3_sha256"]
    a.scratch.mkdir()
    sys.path[:0]=[str(a.source/"draft/build/server/tests"),str(a.source/"draft/build/server")]
    out={"tree":P["common_draft_tree"],"binary":sha(a.exe),"z3":sha(z),"cases":[]}
    for case,signature in S["signatures"].items():
        r=probe(a.exe,a.scratch/case,case,signature)
        out["cases"].append(r)
        a.output.write_text(json.dumps(out,sort_keys=True,separators=(",",":"))+"\n")
        if case=="u8_only":
            if "verify" not in r or r["verify"]["error"] or not r["verify"]["response"]["report"]["ok"] or not any("(check-sat)" in s for s in r["solver_wire"]):
                break
if __name__=="__main__":main()
