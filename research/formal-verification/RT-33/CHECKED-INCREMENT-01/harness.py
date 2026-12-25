"""Use the RT-33 paired harness's stored source reader, arithmetic oracle and BPL capture."""
from pathlib import Path
import json, os, runpy, sys
from contextlib import contextmanager
HERE = Path(__file__).resolve().parent
RT = HERE.parent
base = RT/"SCALAR-BACKEND-CORRESPONDENCE-01"
fixture = runpy.run_path(str(base/"run.py"))
vir = runpy.run_path(str(RT/"NATIVE-VIR-SPG-01/check.py"))
from mcp_e2e import TestSession, scope, apply_request, local, connect_http
from mcp_test_daemon import daemon

@contextmanager
def serve(server, state, **extra):
    state.mkdir(exist_ok=True)
    env = dict(os.environ, BOOGIE=str(base/"capture-boogie.sh"),
               LLMLANG_REAL_BOOGIE=os.environ["BOOGIE"], LLMLANG_BPL_CAPTURE=str(state), **extra)
    with daemon(server,"--state-store","json","--state-dir",state,env=env) as (url,token):
        with connect_http(url,token=token) as connected:
            yield TestSession(connected,state)


def author(c, name, delta=1, weak=False):
    w = c.call("create_package",{"name":name,"language_version":"2.5.8.1.1"})
    rules = [{"kind":"error_declaration","error_label":"ArithmeticOverflow"},
             {"kind":"error_guard","error_label":"ArithmeticOverflow","predicate":"n == 9223372036854775807"}]
    if not weak:
        rules.insert(0,{"kind":"ensures","predicate":"result == n + 1"})
    operations = [
        {"op":"set_version","version":"1","expected_version":None},
        {"op":"put_contract","id":"goal","rules":rules},
        {"op":"put_function","id":"f","signature":"(n: I64) -> I64",
         "canonical_body":f"{{ return n + {delta}; }}","provided_contract":local("goal")},
        {"op":"put_interface","id":"api","name":f"{name}.f","public_contract":local("goal")},
        {"op":"bind","interface":local("api"),"implementation":local("f"),"expected_implementation":None}]
    staged = c.call("apply_change_set",apply_request(w["workspace_id"],0,"submit",operations))
    body, signature, content = vir["extract"](c,fixture,staged)
    assert body == operations[2]["canonical_body"] and signature == operations[2]["signature"]
    return staged,dict(operations=operations,body=body,signature=signature,content=content,ids=staged["identities"])
