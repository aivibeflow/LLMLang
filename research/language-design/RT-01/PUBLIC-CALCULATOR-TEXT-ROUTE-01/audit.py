"""Join the real cold catalog route and separately frozen existing behavior."""
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import sys

HERE=Path(__file__).resolve().parent
LITERAL=json.loads((HERE/"scenarios.json").read_bytes())
PINS=json.loads((HERE/"pins.json").read_bytes())
ORDER=["as-checked-in","authoritative-no-debug","whole-text-projection"]
ROLE="/disposable-study/package/0003-calculator"

def hash_text(text):
    return sha256(text.encode()).hexdigest()

def parse_tool(results):
    return results.get("structuredContent") or json.loads(results["content"][0]["text"])

def audit(rows):
    assert [r["lane"] for r in rows]==ORDER
    outputs={}
    native_reference=None
    for r in rows:
        original=r["original"]
        assert original == PINS["package_inventories"]["draft/examples/0003-calculator"]
        retained=r["retained"]
        assert all(original[k]==v for k,v in retained.items())
        assert set(retained) <= set(original)
        dumped=set(original)-set(retained)
        if r["lane"]==ORDER[0]:
            assert not dumped
        elif r["lane"]==ORDER[1]:
            assert dumped == {k for k in original if k+".dump" in original or
                              k.endswith(".json") and k.removesuffix(".json")+".dump" in original}
            assert dumped and all(not k.endswith(".index.json") for k in dumped)
        else:
            assert dumped == {k for k in original if k.endswith(".dump")} and dumped
        assert {"manifest.json","package.json"} <= set(retained)
        methods={}
        tools={}
        start=None
        for f in r["frames"]:
            stage=json.loads(f["request_utf8"])
            assert hash_text(f["request_utf8"])==f["request_sha256"]
            assert hash_text(f["response_utf8"])==f["response_sha256"]
            assert f["elapsed_ns"]>0
            if f["status"] == 202:
                assert stage["method"]=="notifications/initialized" and not f["response_utf8"]
                continue
            response=json.loads(f["response_utf8"])
            assert stage["id"] == response["id"] and "result" in response
            val=response["result"]
            if stage["method"]=="tools/call":
                args=stage["params"]
                tools.setdefault(args["name"],[]).append((args["arguments"],parse_tool(val),val.get("isError",False)))
            else:
                assert stage["method"] not in methods
                methods[stage["method"]]=val
        assert methods["tools/list"]==r["tools"] and methods["resources/templates/list"]==r["resources"]
        inc, out=tools["inspect_spg"]
        assert r["before"]==inc[1] and r["after"]==out[1] and not (inc[2] or out[2])
        imp=tools["import_package"]
        supplied=[Path(q["path"]).name for q,_,_ in imp]
        assert supplied==["builtin","syscalls","darwin_io","stdlib","0003-calculator"]
        assert r["imports"]==[x[1] for x in imp[:-1]]
        assert not any(x[2] for x in imp[:-1])
        req,res,bad=imp[-1]
        assert req=={"path":ROLE} and res==r["result"] and r["import_ok"]!=bad
        identity={"lane":r["lane"],"omitted":len(dumped),"retained":len(retained),"native_cases":0}
        if bad:
            assert r["lane"]==ORDER[2]
            assert r["before"]==r["after"] and "native" not in r and "build_package" not in tools
            assert r["stop_scope"]=="ordinary import refused" and r["result"]["code"]=="ValidationFailed"
            identity.update({"status":"refused","diagnostic":r["result"], "publication":"unchanged"})
        else:
            assert res["version"]==r["version"]=="1" and res["snapshot_id"]==r["expected_snapshot"]
            expected_snap=r["expected_snapshot"]
            op, insp, b=[tools[name][0] for name in ("open_workspace","inspect_workspace","build_package")]
            assert op[0]=={"snapshot_id":expected_snap} and op[1]==r["opened"]
            assert r["opened"]["base_snapshot"]==r["inspected"]["base_snapshot"]==expected_snap
            assert op[1]["workspace_id"]==insp[0]["workspace_id"]==insp[1]["workspace_id"]
            assert op[1]["revision"]==insp[1]["revision"]==0
            assert not any(z[2] for z in (op,insp,b))
            assert b[0]=={"snapshot_id":expected_snap,"target":"linux-x86_64","optimize":False}
            assert r["build"]==b[1] and len(r["artifact_sha256"])==64
            observed=r["native"]
            assert len(observed)==len(LITERAL)
            for wanted,actual in zip(LITERAL,observed,strict=True):
                assert wanted["id"]==actual["id"] and wanted["stdin"].encode().hex()==actual["stdin_hex"]
                assert wanted["stdout"].encode().hex()==actual["stdout_hex"]
                assert wanted["stderr"].encode().hex()==actual["stderr_hex"]
                # A signal does not satisfy the assignment's process-ended failure class.
                assert actual["exit"]>=0 and (actual["exit"]==0)==(wanted["status"]=="zero")
            if native_reference is None:
                native_reference=observed
            else:
                assert observed==native_reference
            identity.update({"status":"accepted","snapshot":expected_snap,"native_cases":len(observed),
                             "artifact_sha256":r["artifact_sha256"]})
        identity.update({"tools":[x["name"] for x in methods["tools/list"]["tools"]],
                         "resources":[x.get("uriTemplate") for x in methods["resources/templates/list"]["resourceTemplates"]]})
        outputs[r["lane"]]=identity
    return outputs

if __name__=="__main__":
    rows=[json.loads(l) for l in Path(sys.argv[1]).read_text().splitlines()]
    summary=audit(rows)
    mutated=deepcopy(rows)
    mutated[0]["native"][0]["stdout_hex"]="00"
    wrong_graph=deepcopy(rows)
    wrong_graph[0]["opened"]["base_snapshot"]="0"*64
    missing=rows[:-1]
    for falsified in (mutated,wrong_graph,missing):
        try:audit(falsified)
        except AssertionError:pass
        else:raise AssertionError("incorrect observation accepted")
    print(json.dumps(summary,indent=2,sort_keys=True))
