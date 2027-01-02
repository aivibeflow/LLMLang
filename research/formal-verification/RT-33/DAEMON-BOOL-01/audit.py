"""Independent truth table, fresh Z3, complete transcript and corruption checks."""

from collections import Counter
import copy
import hashlib
from itertools import product
import json
from pathlib import Path
import re
import subprocess
import sys
import time

from inputs import cases, script, EVIDENCE, PROFILE

Z3_SHA = "1cc0766515f49af2b79d2243685f496814b0feb9ceab28744cfecdbf7c5f5d9c"
CAP = dict(profile=PROFILE, evidence=EVIDENCE, slice=4, max_rows=256, max_commands=64,
           max_variables=8, max_literals=8, ttl_seconds=60, max_pending=8, max_bytes=8192)


def require(test):
    if not test:
        raise ValueError("unexpected observation")


def same(a, b):
    # Compare typed JSON including exact embedded wire, ignoring object member order.
    return json.dumps(a, sort_keys=True) == json.dumps(b, sort_keys=True)


def table(name, cmds):
    # Independent scope projection for this fixed roster. Only inner retains b7.
    clauses = [c["assert"] for c in cmds if isinstance(c, dict) and "assert" in c
               and len(c["assert"]) > 1]
    if name == "inner":
        clauses.append([7])
    clauses.extend([n] for n in cmds[-1]["check"])
    witnesses = []
    for bits in product([False, True], repeat=7):
        assignment = bits[::-1]
        true_literals = {i if v else -i for i, v in enumerate(assignment, 1)}
        false = [i for i, clause in enumerate(clauses) if true_literals.isdisjoint(clause)]
        if not false:
            return dict(status="sat", model=list(assignment), rows=len(witnesses)+1)
        witnesses.append(false[0])
    return dict(status="unsat", false_indices=witnesses, rows=128)


def verify(records, sha, binary):
    offset = 0
    seen = set()
    counts = Counter()

    def take(name, route, args, tool="boolean_session"):
        nonlocal offset
        require(offset < len(records))
        row = records[offset]
        offset += 1
        require(set(row) == {"sha","binary","case","route","name","arguments","reply","ns"})
        require(type(row["ns"]) is int and row["ns"] > 0)
        require((row["sha"], row["binary"], row["case"], row["route"], row["name"])
                == (sha, binary, name, route, tool))
        require(same(row["arguments"], args))
        reply = row["reply"]
        require(set(reply) == {"isError","content","structuredContent"} and reply["isError"] is False)
        content = reply["content"]
        require(len(content) == 1 and content[0]["type"] == "text")
        result = reply["structuredContent"]
        require(same(json.loads(content[0]["text"]), result))
        return result

    require(same(take("probe", "setup", {"action":"capabilities"}), CAP))
    work = take("create", "setup", {"name":"session","language_version":"2.5.8.1.1"}, "create_package")
    pin = {"workspace_id": work["workspace_id"]}
    before = take("before", "setup", pin, "inspect_workspace")
    require(before["workspace_id"] == pin["workspace_id"] and before["revision"] == 0
            and before["package"] == "session" and before["state"] == "open")
    for name, route, cmds, req in cases():
        result = take(name, route, req)
        if name in ("downgrade", "theory", "underflow", "undeclared"):
            require(result == {"status":"unsupported"})
            counts["unsupported"] += 1
            continue
        raw = json.dumps([PROFILE, EVIDENCE, cmds, req["rows"]], separators=(",", ":"))
        key = hashlib.sha256(raw.encode()).hexdigest()
        context = dict(identity=key, commands=cmds, wire=script(cmds))
        answer = table(name, cmds)
        if name in ("short","zero"):
            require(req["rows"] < answer["rows"])
            answer = dict(status="limit", rows=req["rows"])
        for rows in range(4, answer["rows"], 4):
            cursor = result.get("cursor", "")
            require(re.fullmatch("[a-f0-9]{32}", cursor) and cursor not in seen)
            seen.add(cursor)
            require(same(result, dict(context, status="pending", rows=rows, cursor=cursor)))
            resume = dict(action="resume", cursor=cursor)
            if name == "cancel":
                require(same(take(name, route, dict(action="cancel", cursor=cursor)),
                             dict(identity=key, status="cancelled", rows=rows)))
                require(take(name, route, resume) == {"status":"stale"})
                counts["cancelled"] += 1
                break
            result = take(name, route, resume)
        else:
            require(same(result, dict(context, **answer)))
            counts[answer["status"]] += 1
    require(same(before, take("after", "setup", pin, "inspect_workspace")))
    require(offset == len(records))
    return counts


def main(sha, binary, raw, z3):
    require(re.fullmatch("[0-9a-f]{40}", sha) and re.fullmatch("[0-9a-f]{64}", binary))
    rows = [json.loads(line) for line in Path(raw).read_text().splitlines()]
    print("MCP", len(rows), sum(r["ns"] for r in rows), verify(rows, sha, binary), flush=True)
    require(hashlib.sha256(Path(z3).read_bytes()).hexdigest() == Z3_SHA)
    for name, route, cmds, req in cases():
        if route == "wire" and name in ("exact","edited","inner","outer","plain"):
            start = time.monotonic_ns()
            p = subprocess.run([z3, "-in", "-smt2"], input=req["wire"]+"\n", text=True,
                               capture_output=True, timeout=10)
            print(json.dumps(dict(case=name, binary=Z3_SHA, ns=time.monotonic_ns()-start,
                                  wire=req["wire"], stdout=p.stdout, stderr=p.stderr, exit=p.returncode)),
                  flush=True)
            require(p.returncode == 0 and p.stderr == "" and p.stdout == table(name,cmds)["status"]+"\n")
    for kind in ("omit", "duplicate", "order", "revision", "binary", "subject",
                 "cursor", "verdict", "witness"):
        trial = copy.deepcopy(rows)
        if kind == "omit":
            trial.pop()
        elif kind == "duplicate":
            trial.append(trial[-1])
        elif kind == "order":
            trial[3], trial[4] = trial[4], trial[3]
        elif kind in ("revision","binary"):
            trial[3]["sha" if kind == "revision" else "binary"] = ""
        elif kind == "subject":
            trial[3]["arguments"]["rows"] -= 1
        elif kind == "cursor":
            trial[4]["arguments"]["cursor"] = ""
        else:
            reply = next(r["reply"] for r in trial if r["reply"]["structuredContent"].get("status") == "unsat")
            obj = reply["structuredContent"]
            if kind == "verdict":
                obj["status"] = "sat"
            else:
                obj["false_indices"][0] = 255
            reply["content"][0]["text"] = json.dumps(obj)
        try:
            verify(trial, sha, binary)
        except ValueError:
            print("rejected", kind)
        else:
            raise ValueError(kind)


if __name__ == "__main__":
    main(*sys.argv[1:])
