"""Author isolated local owners and exercise both ordinary workspace gates."""
from pathlib import Path
from tempfile import TemporaryDirectory
import hashlib
import json
import sys

sys.path.insert(0, str(Path("draft/build/server/tests").resolve()))
from associated_operations_target import PLAIN, borrow, function, publish_as, version
from mcp_e2e import apply_request, local, scope, server, shutdown_suite_daemons


def source(ns, cap, mode):
    arms = []
    for n in range(cap + 1):
        for fail in (0, 1):
            lines = [f"if count == {n}i64 && failure == {fail}i64 {{"]
            transfer = mode == "move" and fail and n
            if transfer:
                lines.append("let held = {")
            for slot in range(n):
                keep = int(mode == "skip" and fail and slot == n-1)
                tag = 0 if mode == "alias" else slot
                lines.append(f"let owner{slot} = record::{ns}::Owner {{ tag: {tag}i64, live: 1i64, keep: {keep}i64 }};")
            if transfer:
                lines.append(f"owner{n-1} }};")
            if fail:
                lines.append("return 0i64;" if mode == "wrong" else "return 1i64;")
            lines.append("}")
            arms.extend(lines)
    return "{ " + " ".join(arms) + " return 0i64; }"


def attempt(binary, cap, mode):
    ns = "owner_scope" if cap == 3 else "dev_scope"
    record = ns + ".Owner"
    rules = [{"kind": k, "predicate": p} for k, p in [
        ("requires", f"0 <= count <= {cap}"), ("requires", "0 <= failure <= 1"),
        ("ensures", "result == failure")]]
    disposer = "{ self.live = self.keep; }" if mode != "retain" else "{ self.live = 1i64; }"
    ops = [version("1"), PLAIN, {"op": "put_contract", "id": "strong", "rules": rules},
           {"op": "put_structure", "id": "record", "name": record, "parents": [],
            "fields": [{"name": f, "type": "I64"} for f in ("tag","live","keep")],
            "copy_policy": "forbidden", "cleanup": "dispose"},
           {"op":"bind_structure","name":record,"structure":local("record"),"expected_structure":None},
           function("dispose", f"safe (self: {borrow('Structure<'+record+'>','exclusive')}) -> Unit", disposer),
           *publish_as("dispose",record+".dispose"),
           function("exercise","(count: I64, failure: I64) -> I64",source(ns,cap,mode),local("strong")),
           *publish_as("exercise", ns+".exercise", local("strong"))]
    with TemporaryDirectory() as tmp:
        try:
            with server(binary, Path(tmp)/"catalog") as client:
                ws = client.call("create_package", {"name":ns,"language_version":"2.5.8.1.1"})
                draft = client.call("apply_change_set", apply_request(ws["workspace_id"],0,mode,ops))
                tables = client.call("inspect_spg", {"workspace_id":ws["workspace_id"]})["tables"]
                req = scope(draft)
                preview = client.call("verify_workspace",req)
                commit = client.client.call_tool("commit_workspace",req)
                return dict(label=mode,binary=hashlib.sha256(binary.read_bytes()).hexdigest(),
                            draft=draft,tables=tables,request=req,preview=preview,commit=commit)
        finally:
            shutdown_suite_daemons()


if __name__ == "__main__":
    profile, path = sys.argv[1:]
    if profile not in ("dev", "registered"):
        raise ValueError(profile)
    modes = ["reference","skip","move","retain","alias","wrong"]
    for label in modes:
        print(json.dumps(attempt(Path(path).resolve(), 2 if profile == "dev" else 3, label),
                         sort_keys=True), flush=True)
