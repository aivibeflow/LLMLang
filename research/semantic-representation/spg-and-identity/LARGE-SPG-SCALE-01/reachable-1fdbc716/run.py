"""Matched reachable graph study, Linux only."""
import hashlib
import json
import os
from pathlib import Path
import re
import sys
from tempfile import TemporaryDirectory
import time

ROOT = Path(__file__).resolve().parents[5]
sys.path.insert(0, str(ROOT/"draft/build/server/tests"))
from unified_duplicates_e2e import create, session
from unified_cycle_e2e import apply, entry
from unified_transitive_e2e import pin
from mcp_e2e import local, scope


def contract(label="bound", predicate="result >= 0"):
    return dict(op="put_contract", id=label, rules=[dict(kind="ensures", predicate=predicate)])


def api(i):
    return dict(op="put_interface", id=f"a{i}", name=f"leaves.f{i}", signature="() -> I32",
                public_contract=local("bound"))


def function(i):
    return dict(op="put_function", id=f"f{i}", signature="() -> I32",
                canonical_body=f"{{ return {i}i32; }}", provided_contract=local("bound"))


def providers(c, n):
    ops = [contract()]
    for i in range(n):
        ops.extend([api(i), function(i), dict(op="bind", interface=local(f"a{i}"),
                    implementation=local(f"f{i}"), expected_implementation=None)])
    return apply(c, create(c, "leaves"), "install", *ops)


def consumer(c, n, version):
    w = apply(c, create(c,"client"),"local",contract(),pin("leaves",version),
              api(0),api(1),*(function(i) for i in range(2,n)))
    ids = w["identities"]
    body = "{ " + "".join(
        f'let x{i} = call("{ids[f"f{i}"]}", "{ids["bound"]}"); ' for i in range(2,n)
    ) + "let first = leaves::f0(); return leaves::f1(); }"
    out = apply(c,w,"root",*entry("client","collect","() -> I32",body,ids["bound"])[:-1])
    out["identities"].update(ids)
    return out


def digest(data):
    return hashlib.sha256(data).hexdigest()


def memory():
    children = [p.name for p in Path("/proc").glob("[0-9]*") if (p/"status").exists() and re.search(rf"PPid:\s+{os.getpid()}$", (p/"status").read_text(), re.M)]
    pid, = [p for p in children if Path(f"/proc/{p}/exe").resolve() == binary]
    return {k: int(v) for k,v in re.findall(r"(VmRSS|VmHWM):\s+(\d+)", Path(f"/proc/{pid}/status").read_text())}


def timed(c, stage, op, args, succeeds=True):
    before = memory()
    journal.write_bytes(b"")
    start = time.monotonic_ns()
    result = c.call(op, args, succeeds=succeeds)
    elapsed = time.monotonic_ns()-start
    after = memory()
    events = {}
    for line in journal.read_text().splitlines():
        event = json.loads(line)
        if event["category"] in ("mcp", "mcp-stage"):
            continue
        pair = events.setdefault(event["category"]+"/"+event["step"], [0,0])
        pair[0] += 1
        pair[1] += event["elapsed_ns"]
    row = dict(stage=stage, op=op, wall_ns=elapsed, before=before, after=after, events=events)
    if "cache_stats" in result:
        row["cache"] = result["cache_stats"]
    if op == "verify_workspace":
        report = result["report"]["report"]
        row["checks"] = len(report["checks"])
        row["status"] = report["status"]
        row["source"] = report.get("boogie_source_sha256")
        row["tools"] = report.get("tools")
        view = result["publication_projection"]["build_closures"]["targets"]["portable"]
        assert view["available"]
        row["closure"] = sorted(v for ids in view["implementations"].values() for v in ids)
        row["selection"] = sorted((edge["impl_hash"], edge["candidate_contract_hash"],
                                   edge["implementation_proof"]["query_hash"],
                                   edge["verification_context_hash"])
                                  for edge in result.get("dependency_upgrade",{}).get("checks",[]))
        row["modular"] = sorted(i["modular_query_hash"] for i in report["checks"] if "modular_query_hash" in i)
        row["reused"] = report.get("reused_obligations",0)
        assert result["report"]["ok"] and report["status"] == "VERIFIED", str(result)[:600]
    if "version_hash" in result:
        row["version"] = result["version_hash"]
    records.append(row)
    print(stage, round(elapsed/1e6,1), row.get("checks"), row.get("cache",{}).get("verdicts"), flush=True)
    return result


def repeat(c, stage, w):
    for suffix in ("first", "again"):
        timed(c, stage+"."+suffix, "verify_workspace", scope(w))
    return timed(c, stage+".commit", "commit_workspace", scope(w))


def opened(c, name):
    return c.call("open_workspace", {"package_name":name})


def replacement(c, ids, n):
    i = n-1
    return apply(c, opened(c,"leaves"),"replace",
                 {**function(i),"canonical_body":f"{{ return 1001i32; }}","provided_contract":ids["bound"]},
                 dict(op="bind",interface=ids[f"a{i}"],implementation=local(f"f{i}"),
                      expected_implementation=ids[f"f{i}"]))


def run(root, n):
    import shutil
    with session(binary,root/"author") as c:
        w = providers(c,2)
        ids = w["identities"]
        expected = {ids[f"f{i}"] for i in range(2)}
        assert len(expected) == 2
        leaves = repeat(c,"providers",w)
        shutil.copytree(leaves["package_path"],root/"leaves")
        w = consumer(c,n,leaves["version_hash"])
        main = w["identities"]["collect"]
        client = repeat(c,"consumer",w)
        shutil.copytree(client["package_path"],root/"client")
        replay = repeat(c,"reopen",opened(c,"client"))
        assert replay["version_hash"] == client["version_hash"]
        changed = replacement(c,ids,2)
        updated = repeat(c,"changed",changed)
        assert updated["version_hash"] != leaves["version_hash"]
        repin = apply(c,opened(c,"client"),"repin",pin("leaves",updated["version_hash"]))
        final = repeat(c,"repin",repin)
        assert final["imports"] != client["imports"]
    for trial in range(2):
        with session(binary,root/f"fresh{trial}") as c:
            for name in ("leaves","client"):
                imported = timed(c,f"clean{trial}.{name}","import_package",{"path":str(root/name)})
                assert imported["package_name"] == name
            repeat(c,f"clean{trial}",opened(c,"client"))
    return dict(providers=sorted(expected), main=main, replacement=changed["identities"]["f1"])


if __name__ == "__main__":
    binary = Path(sys.argv[1]).resolve()
    records = []
    with TemporaryDirectory() as temp:
        root = Path(temp)
        journal = root/"events"
        os.environ["LLMLANG_TIMING_JOURNAL"] = str(journal)
        ids = run(root,int(sys.argv[2]))
        Path(sys.argv[3]).write_text(json.dumps(dict(binary=digest(binary.read_bytes()), ids=ids, records=records)))
