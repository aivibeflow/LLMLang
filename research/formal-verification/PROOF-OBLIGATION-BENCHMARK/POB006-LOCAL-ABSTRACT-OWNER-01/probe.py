"""Ordinary stock proof admission for benign local one-owner controls."""
import argparse,hashlib,json,os,shlex,shutil,subprocess,sys
from pathlib import Path
from unittest.mock import patch
HERE=Path(__file__).resolve().parent
S=json.loads((HERE/"subjects.json").read_bytes())
P=json.loads((HERE/"protocol.json").read_bytes())
def sha(path):
    with path.open("rb") as f:return hashlib.file_digest(f,"sha256").hexdigest()
def get(root,rev,path):
    return subprocess.check_output(["git","-C",str(root),"rev-parse",rev+":"+path],text=True).strip()
def capture(folder):return [f.read_text() for f in sorted(folder.iterdir())]
def traced_boogie(root):
    binary=Path(shutil.which(os.environ.get("BOOGIE","boogie"))).resolve(strict=True)
    assert sha(binary)==P["boogie_launcher_sha256"]
    folder=root/"boogie-input";folder.mkdir()
    wrapper=root/"boogie"
    wrapper.write_text("#!/bin/sh\nif [ -f obligations.bpl ]; then\n"+
      f"  cp obligations.bpl {shlex.quote(str(folder))}/$$.bpl || exit 1\n"+
      "fi\n"+f"exec {shlex.quote(str(binary))} \"$@\"\n")
    wrapper.chmod(0o700)
    return wrapper,folder
def call(client,tool,params):
    x=client.client.call_tool(tool,params)
    p=x.get("structuredContent") or json.loads(x["content"][0]["text"])
    if tool=="commit_workspace" and isinstance(p,dict) and "package_path" in p:
        p["package_path"]="[local-disposable-catalog]"
    return {"error":x.get("isError",False),"response":p}
def probe(exe,root,variant):
    from associated_operations_target import borrow,function,publish_as,version
    from mcp_e2e import apply_request,local,read_object,scope,server,stop_suite_daemon
    from package_certificates_target import traced_z3
    root.mkdir();catalog=root/"catalog"
    boogie,bfiles=traced_boogie(root)
    z3,qfiles=traced_z3(root)
    ns=S["package"];record=ns+".Token"
    ops=[version("1"),{"op":"put_contract","id":"strong","rules":S["rules"]}]
    if variant!="scalar":
        fields={"op":"put_structure","id":"token","name":record,"parents":[],
                "fields":[{"name":"live","type":"I64"}],"copy_policy":"forbidden"}
        if variant!="untracked":fields["cleanup"]="dispose"
        ops += [fields,{"op":"bind_structure","name":record,"structure":local("token"),"expected_structure":None}]
        if variant!="untracked":
            ops += [{"op":"put_contract","id":"plain","rules":[]},
                    function("dispose",f"safe (self: {borrow(f'Structure<{record}>','exclusive')}) -> Unit",S[variant]),
                    *publish_as("dispose",record+".dispose")]
    src=S["scalar"] if variant=="scalar" else S["owner"]
    ops +=[function("exercise",S["signature"],src,local("strong")),*publish_as("exercise",ns+".exercise",local("strong"))]
    def wires():return {"boogie":capture(bfiles),"z3":capture(qfiles)}
    try:
        with patch.dict(os.environ,{"BOOGIE":str(boogie),"Z3":str(z3)}),server(exe,catalog) as client:
            workspace=client.call("create_package",{"name":ns,"language_version":S["edition"]})
            edited=call(client,"apply_change_set",apply_request(workspace["workspace_id"],0,"one-abstract-token",ops))
            if edited["error"]:return {"authoring":edited,"wire":wires()}
            draft=edited["response"]; ids=draft["identities"]; base=f"llmlang://workspace/{draft['workspace_id']}/object"
            stored={"root":read_object(client,f"{base}/functions/{ids['exercise']}")["row"]}
            if variant!="scalar":stored["token"]=read_object(client,f"{base}/structures/{ids['token']}")["row"]
            if variant not in ("scalar","untracked"):
                stored["dispose"]=read_object(client,f"{base}/functions/{ids['dispose']}")["row"]
                stored["disposal_interface"]=read_object(client,f"{base}/interfaces/{ids['dispose_api']}")["row"]
            before=wires()
            preview=call(client,"verify_workspace",scope(draft))
            after=wires()
            commit=call(client,"commit_workspace",scope(draft))
            return {"identities":ids,"subject":stored,"before":before,"preview":preview,
                    "after_preview":after,"commit":commit,"after_commit":wires()}
    finally:stop_suite_daemon(catalog)
def main():
    cli=argparse.ArgumentParser()
    for arg in ("source","server","scratch","archive"):cli.add_argument(arg,type=lambda x:Path(x).resolve())
    a=cli.parse_args()
    assert sha(a.server)==P["server_sha256"]
    for key in ("baseline","server_build_revision"):
        assert get(a.source,P[key],"draft")==P["draft_tree"]
    for path,id in json.loads((HERE/"original-blobs.json").read_bytes()).items():
        assert get(a.source,P["baseline"],path)==id
    z=Path(shutil.which(os.environ.get("Z3","z3"))).resolve(strict=True)
    assert sha(z)==P["z3_sha256"]
    a.scratch.mkdir()
    sys.path[:0]=[str(a.source/"draft/build/server/tests"),str(a.source/"draft/build/server")]
    out={"binary":sha(a.server),"draft_tree":P["draft_tree"],"cases":{}}
    for label in ("scalar","untracked","retire","keep_live"):
        out["cases"][label]=probe(a.server,a.scratch/label,label)
        a.archive.write_text(json.dumps(out,sort_keys=True,separators=(",",":"))+"\n")
        if label=="scalar":
            entry=out["cases"][label]
            if "commit" not in entry or entry["commit"]["error"] or not entry["after_preview"]["boogie"]:break
if __name__=="__main__":main()
