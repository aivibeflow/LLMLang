"""Replay the preregistered paired MCP experiment in private state directories."""
from copy import deepcopy
import gzip
import json
import os
from pathlib import Path
import sys
import tempfile
import time

import gate
from gate import sha, canonical, digest
from harness import HERE, author, serve, scope, vir


def read(file):
    return json.loads(file.read_text())


def catalog(state):
    root = state/"packages"
    return dict(snapshots={k:digest(v) for k,v in read(state/"state.json")["snapshots"].items()},
                files={str(p.relative_to(root)):sha(p) for p in root.rglob("*") if p.is_file()})


def observe(subject, wrong):
    ir = vir["lower"](subject["body"],subject["signature"])
    samples = []
    for n in [-2**63,-1,0,1,2**63-2,2**63-1]:
        actual = vir["run_ir"](ir,n)
        oracle = vir["sample_oracle"]("increment",n)
        assert (actual != oracle) == (wrong and n != 2**63-1)
        if wrong and n == 0:
            assert actual == ("Ok",2) and oracle == ("Ok",1)
        samples.append(dict(n=n,observed=actual,required=oracle))
    return samples


def damage(case, packet):
    p = deepcopy(packet)
    if case == "missing-overflow":
        p["obligations"].pop()
        p["certificate"] = success_only(p["certificate"])
    elif case == "duplicate":
        p["obligations"][1] = p["obligations"][0]
    elif case == "query":
        row = p["obligations"][0]
        row["query"] = row["query"].replace("< 9223372036854775807","< 5")
    elif case == "assumption":
        p["assumptions"].append("n < 9223372036854775807")
    elif case == "backend":
        p["backend"]["bpl"] = "0"*64
    elif case == "tool":
        p["tools"]["hashes"]["lean"] = "0"*64
    elif case == "rule":
        p["rule"] = "unchecked"
    elif case == "certificate":
        p["certificate"] = p["certificate"].replace("omega","sorry")
    else:
        assert case == "timeout"
    return p


def success_only(text):
    return text.split("theorem overflow")[0] + "#print axioms success\n"


def run(server, state, strict):
    log = dict(server=sha(server),cases=[],subjects={},packets={},catalogs={})
    submitted = state/"submitted.json"
    event = state/"event.json"
    work = state/"modules"
    if strict:
        log["modules"] = gate.prepare(work)

    def checkpoint():
        data = catalog(state)
        key = digest(data)
        log["catalogs"][key] = data
        return key

    def submit(packet):
        if packet is None:
            submitted.unlink(missing_ok=True)
        else:
            submitted.write_text(canonical(packet))
            log["packets"][digest(packet)] = packet

    def candidate(name, delta=1, weak=False):
        w, subject = author(c,name,delta,weak)
        subject["samples"] = observe(subject,delta==2)
        subject["program"] = read(state/"state.json")["workspaces"][w["workspace_id"]]["program"]
        log["subjects"][name] = subject
        return w

    def invoke(label,w,action,expected):
        before = checkpoint()
        event.unlink(missing_ok=True)
        ok = expected in ("VERIFIED","ACCEPTED","REJECTED")
        start = time.monotonic_ns()
        answer = c.call(action+"_workspace",scope(w),succeeds=ok)
        item = dict(case=label,action=action,revision=scope(w),expected=expected,before=before,
                    wall_ns=time.monotonic_ns()-start,answer=answer,after=checkpoint())
        if event.exists():
            record = read(event)
            item["gate"] = record
            assert record["result"] == expected, record["result"]
            if "expected" in record:
                packet = read(state/"expected.json")
                assert digest(packet) == record["expected"]
                log["packets"][digest(packet)] = packet
            if expected == "ACCEPTED":
                assert record["received"] == record["expected"]
        else:
            assert not strict or label == "wrong"
        if ok:
            if action == "verify":
                observed = answer["report"]["report"]["status"]
                assert observed == ("VERIFIED" if expected == "ACCEPTED" else expected)
                assert answer["report"]["ok"] == (expected != "REJECTED")
            else:
                snapshot = read(state/"state.json")["snapshots"][answer["snapshot_id"]]
                tables = snapshot["tables"]
                assert {x["kind"] for x in tables["verification_obligations"].values()} == {
                    "body_conformance","public_refinement"}
                assert {x["status"] for x in tables["verification_runs"].values()} == {"VERIFIED"}
                item["published"] = snapshot
                if strict:
                    saved = deepcopy(snapshot)
                    for key in ("verification_runs","verification_obligations"):
                        del saved["tables"][key]
                    assert saved == packet["subject"]["program"]
                assert item["before"] != item["after"]
        else:
            assert answer["code"] == "VerificationFailed"
            if expected != "VerificationFailed":
                assert answer["message"] == "RT33 "+expected
        if action != "commit" or not ok:
            assert item["before"] == item["after"]
        log["cases"].append(item)
        print(label,action,expected,flush=True)
        return answer

    def both(label,w,outcome):
        invoke(label,w,"verify",outcome)
        return invoke(label,w,"commit",outcome)

    with serve(server,state,RT33_CHECKER=str(HERE/"gate.py")) as c:
        prior = candidate("prior")
        if strict:
            invoke("prior-request",prior,"verify","MISSING_EVIDENCE")
            previous = read(state/"expected.json")
            submit(previous)
        both("prior",prior,"ACCEPTED" if strict else "VERIFIED")
        wrong = candidate("wrong",2)
        r = invoke("wrong",wrong,"verify","REJECTED")
        witness = r["report"]["report"]["checks"][0]["body_counterexamples"][0]
        assert witness["status"] == "confirmed-source"
        invoke("wrong",wrong,"commit","VerificationFailed")
        weak = candidate("weak",weak=True)
        both("weak",weak,"REQUIREMENTS_REVIEW" if strict else "VERIFIED")
        current = candidate("current")
        if strict:
            both("other-revision",current,"STALE_SUBJECT")
            submit(None)
            both("absent",current,"MISSING_EVIDENCE")
            exact = read(state/"expected.json")
            (work/"SuccessOnly.lean").write_text(success_only(exact["certificate"]))
            log["success_only"] = gate.closure["compile"](gate.lean,work,"SuccessOnly")
            for label, reason in [
                ("missing-overflow","INCOMPLETE"),("duplicate","INCOMPLETE"),
                ("query","STALE_QUERY"),("assumption","STALE_ASSUMPTIONS"),
                ("backend","STALE_BACKEND"),("tool","STALE_TOOLS"),
                ("rule","UNSUPPORTED_RULE"),("certificate","UNCHECKABLE_CERTIFICATE"),
                ("timeout","TIMEOUT")]:
                submit(damage(label,exact))
                if label == "timeout":
                    (state/"short-budget").touch()
                both(label,current,reason)
                (state/"short-budget").unlink(missing_ok=True)
                assert read(state/"expected.json") == exact
            submit(exact)
            invoke("valid-preview",current,"verify","ACCEPTED")
            submit(damage("missing-overflow",exact))
            invoke("swap-after-preview",current,"commit","INCOMPLETE")
            submit(exact)
        both("current",current,"ACCEPTED" if strict else "VERIFIED")
        final = checkpoint()
    with serve(server,state,RT33_CHECKER=str(HERE/"gate.py")):
        assert checkpoint() == final
    log["recovered"] = final
    log["bpl"] = {sha(p):p.read_text() for p in state.glob("*.bpl")}
    for row in log["cases"]:
        if "gate" in row:
            assert row["gate"]["request"]["report"]["boogie_source_sha256"] in log["bpl"]
        elif row["action"] == "verify":
            assert row["answer"]["report"]["report"]["boogie_source_sha256"] in log["bpl"]
    return log


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Assertions required")
    with tempfile.TemporaryDirectory() as temp:
        results = {}
        for variant, server in zip(("stock","overlay"),sys.argv[1:3],strict=True):
            state = Path(temp)/variant
            state.mkdir()
            results[variant] = run(Path(server).resolve(),state,variant=="overlay")
        Path(sys.argv[3]).write_bytes(gzip.compress(canonical(results).encode(),mtime=0))
