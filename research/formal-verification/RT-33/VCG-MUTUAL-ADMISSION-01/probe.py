"""Plain exact-package authoring and live proof controls; never run the recursive body."""
import argparse,hashlib,json,os,shlex,shutil,subprocess,sys
from pathlib import Path
from unittest.mock import patch
D=Path(__file__).resolve().parent
P=json.loads((D/"protocol.json").read_bytes())
S=json.loads((D/"subject.json").read_bytes())
def sha(path):
    with path.open("rb") as f:return hashlib.file_digest(f,"sha256").hexdigest()
def git(d,ref,path):
    return subprocess.check_output(["git","-C",str(d),"rev-parse",ref+":"+path],text=True).strip()
def capture(d):return [p.read_text() for p in sorted(d.iterdir())]
def boogie_trace(root):
    app=Path(shutil.which(os.environ.get("BOOGIE","boogie"))).resolve(strict=True)
    assert sha(app)==P["boogie_sha256"]
    wire=root/"boogie-wire";wire.mkdir()
    w=root/"boogie"
    w.write_text("#!/bin/sh\nif [ -f obligations.bpl ]; then\n"+
      f"  cp obligations.bpl {shlex.quote(str(wire))}/$$.bpl || exit 1\n"+
      "fi\n"+f"exec {shlex.quote(str(app))} \"$@\"\n")
    w.chmod(0o700)
    return w,wire
def call(client,tool,params):
    r=client.client.call_tool(tool,params)
    body=r.get("structuredContent") or json.loads(r["content"][0]["text"])
    if "package_path" in body:body["package_path"]="[local-disposable-catalog]"
    return {"error":r.get("isError",False),"response":body}
def one(exe,root,label):
    from associated_operations_target import function,publish_as,version
    from mcp_e2e import apply_request, local, read_object, scope, server, stop_suite_daemon
    from package_certificates_target import traced_z3
    root.mkdir();cat=root/"catalog";zg,zw=traced_z3(root);bg,bw=boogie_trace(root)
    def wire():return {"boogie":capture(bw),"z3":capture(zw)}
    try:
        with patch.dict(os.environ,{"BOOGIE":str(bg),"Z3":str(zg)}),server(exe,cat) as cli:
            w=cli.call("create_package",{"name":S["package"],"language_version":S["edition"]})
            sel={"workspace_id":w["workspace_id"]}
            before=cli.call("inspect_workspace",sel)
            previous=cli.call("inspect_spg",sel)
            edits=[version("1")]
            for name,key in zip(("even","odd"),S["roster"][label]):
                c=name+"_contract"
                edits.append({"op":"put_contract","id":c,"rules":[
                    {"kind":"requires","predicate":S["pre"]},
                    {"kind":"ensures","predicate":S["range"]},
                    {"kind":"ensures","predicate":S["post"][name]}]})
                edits.append(function(name,S["signature"],{"canonicalBody":S["bodies"][key]},local(c)))
                edits.extend(publish_as(name,contract=local(c)))
            req=apply_request(w["workspace_id"],0,label,edits)
            edited=call(cli,"apply_change_set",req)
            now=cli.call("inspect_workspace",sel)
            current=cli.call("inspect_spg",sel)
            out={"author":{"request":req,"result":edited},"workspace_before":before,"workspace_after":now,
                 "spg_unchanged":previous==current,"authoring_wire":wire()}
            if edited["error"]:
                out["backend"]="not reached"
                return out
            ids=edited["response"]["identities"]
            base=f"llmlang://workspace/{w['workspace_id']}/object"
            out["selected"]={n:read_object(cli,f"{base}/functions/{ids[n]}")["row"] for n in ("even","odd")}
            route=scope(edited["response"])
            out["preview"]=call(cli,"verify_workspace",route)
            out["after_preview"]=wire()
            out["commit"]=call(cli,"commit_workspace",route)
            out["after_commit"]=wire()
            return out
    finally:stop_suite_daemon(cat)
def main():
    p=argparse.ArgumentParser()
    for name in ("build_source","baseline_git","server","scratch","archive"):p.add_argument(name,type=lambda t:Path(t).resolve())
    a=p.parse_args()
    assert sha(a.server)==P["server_sha256"]
    assert git(a.build_source,P["exact_build_revision"],"draft")==git(a.baseline_git,P["baseline"],"draft")==P["draft_tree"]
    for path,h in json.loads((D/"inputs.json").read_bytes()).items():assert git(a.baseline_git,P["baseline"],path)==h
    assert sha(Path(shutil.which(os.environ.get("Z3","z3"))).resolve(strict=True))==P["z3_sha256"]
    sys.path[:0]=[str(a.build_source/"draft/build/server/tests"),str(a.build_source/"draft/build/server")]
    a.scratch.mkdir()
    out={"tree":P["draft_tree"],"binary":sha(a.server),"cases":{}}
    for label in ("cut","badcut","mutual","stutter"):
        r=one(a.server,a.scratch/label,label)
        out["cases"][label]=r
        a.archive.write_text(json.dumps(out,sort_keys=True,separators=(",",":"))+"\n")
        if label=="cut" and ("commit" not in r or r["commit"]["error"] or not r["after_preview"]["boogie"]):
            break
if __name__=="__main__":main()
