"""Independently validate raw HTTP evidence and replay every solver transaction."""
from collections import Counter
from hashlib import sha256
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys

HERE = Path(__file__).resolve().parent
WIDTH = {"F8E4M3FN": 8, "F8E5M2": 8, "F16": 16, "F32": 32, "F64": 64}
Z3 = Path(shutil.which("z3"))
CVC = Path(shutil.which("cvc5"))
VERIFY, COMMIT = "verify_workspace", "commit_workspace"
ECHO = '(echo "llmlang-response-end")'


def roster(label, matched):
    yield VERIFY, {}, None
    if label in ("heldA", "timeoutA"):
        yield VERIFY, {}, None
    for tool in (VERIFY, COMMIT):
        if label == "heldA":
            yield tool, {"expected_revision": 0}, "StaleRevision"
        if label == "sharedB":
            for key, value in [("capabilities", ["smtlib"]), ("evidence", "checked-proof"),
                               ("timeout_ms", 0), ("cancellation_token", "cancelled"),
                               ("smtlib", "(check-sat-assuming (p))")]:
                yield tool, {key: value}, "InvalidArguments"
            if matched:
                for value in (True, False, "false"):
                    error = "InvalidArguments" if isinstance(value, str) else (
                        "VerificationFailed" if tool == COMMIT else None)
                    yield tool, {"run_process_cases": value}, error


def queries(width, good):
    """Construct domain, body negation and public implications from the source."""
    bv = f"(_ BitVec {width})"
    decl = [f"(declare-const v{i} {bv})" for i in (0, 1)]
    truth = "(define-fun v2 () Bool true)"
    prefix = decl + [truth]
    if not good:
        prefix.append(f"(define-fun v3 () {bv} (_ bv0 {width}))")
    n = 3 if good else 4
    rhs = "v0" if good else "v3"
    public = prefix + [f"(define-fun v{n} () Bool (= v1 {rhs}))"]
    body = public + [f"(define-fun v{n+1} () Bool (= v0 {rhs}))"]
    domain = ["(assert v2)", ""]
    return [
        body + domain,
        body + [f"(define-fun v{n+2} () Bool (not v{n+1}))", "(assert v2)", f"(assert v{n+2})", ""],
        public + domain,
        public + [f"(define-fun v{n+1} () Bool (not v2))", "(assert v2)", f"(assert v{n+1})", ""],
        [truth, f"(declare-const v{n} Bool)", f"(define-fun v{n+2} () Bool (and v2 v{n}))",
         f"(define-fun v{n+3} () Bool (not v{n}))", f"(assert v{n+2})", f"(assert v{n+3})", ""],
    ]


def replay(events, width, witness, expected):
    blocks = []
    versions = 0
    for event in events:
        wire = event["wire"]
        assert wire[-1] == ECHO
        if wire[0] == "(get-info :version)":
            versions += 1
            assert wire == ["(get-info :version)", ECHO] and event["response"] == ['(:version "4.13.3")']
        elif wire[0] == "(reset)":
            assert wire[1:3] == ["(set-option :produce-models true)", "(set-option :produce-unsat-cores false)"]
            assert re.fullmatch(r"\(set-option :timeout [1-9]\d*\)", wire[3])
            assert wire[-2] == "(check-sat)"
            blocks.append([event])
        else:
            assert wire == ["(get-value (v0))", ECHO]
            blocks[-1].append(event)
    assert [b[0]["wire"][4:-2] for b in blocks] == expected
    assert sum(len(b)-1 for b in blocks) == int(witness is not None)
    for block in blocks:
        lines = [line for e in block for line in e["wire"]]
        answer = [line for e in block for line in e["response"] + ["llmlang-response-end"]]
        z = subprocess.run([Z3, "-in", "-smt2"], input="\n".join(lines)+"\n", text=True,
                           capture_output=True, timeout=30, check=True)
        assert z.stdout.splitlines() == answer
        portable = ["(set-logic QF_BV)", lines[1]] + [line for line in lines[4:] if line != ECHO]
        c = subprocess.run([CVC, "--lang=smt2"], input="\n".join(portable)+"\n", text=True,
                           capture_output=True, timeout=30, check=True)
        result = c.stdout.splitlines()
        assert result[0] == answer[0] and len(result) == len(block)
        if len(block) > 1:
            assert len(block) == 2 and witness
            assert block[1]["response"] == [f"((v0 #x{witness:0{width//4}x}))"]
            word = re.fullmatch(r"\(\(v0 #b([01]+)\)\)", result[1])[1]
            assert len(word) == width and int(word, 2) != 0
    return [b[0]["response"][0] for b in blocks], versions


def check(path, matched):
    d = json.loads(path.read_bytes())
    assert d["sha256"]["z3"] == sha256(Z3.read_bytes()).hexdigest()
    assert set(d["cases"]) == set(WIDTH)
    assert set(d["init"]["capabilities"]) == {"resources", "tools"}
    assert len(d["tools"]) == 10
    for op in (VERIFY, COMMIT):
        schema = d["tools"][op]
        assert not schema["additionalProperties"]
        assert set(schema["properties"]) == {"expected_revision", "workspace_id", "run_process_cases"}
    totals = Counter()
    for kind, group in d["cases"].items():
        labels = {"freshA", "freshB", "sharedB", "duplicateA", "heldA"}
        if matched:
            labels.add("readerA")
        if kind == "F32":
            labels.add("timeoutA")
        assert set(group) == labels
        h = group["heldA"]
        assert h["pending"] and h["decision"] == "sat"
        assert h["notice"] == [{"method": "notifications/cancelled", "params": {"requestId": 700}}, [202, None]]
        first = {l: v["calls"][0] for l, v in group.items()}
        assert first["heldA"]["begin"] < h["sent"] < first["duplicateA"]["begin"]
        assert first["duplicateA"]["end"] < first["sharedB"]["begin"] < first["sharedB"]["end"]
        assert first["sharedB"]["end"] < h["release"] < first["heldA"]["end"]
        a, b = (set(first[k]["cache"]) for k in ("freshA", "freshB"))
        assert len(a) == 2 and len(b) == 1 and not a & b
        if matched:
            assert set(first["duplicateA"]["cache"]) == a
            assert all(set(first[k]["cache"]) == a | b for k in ("sharedB", "heldA", "readerA"))
        else:
            assert [len(first[k]["cache"]) for k in ("duplicateA", "sharedB", "heldA")] == [2, 3, 5]
        for label, subject in group.items():
            good = label.endswith("A")
            reference = group["fresh"+label[-1]]
            assert subject["edited"] == reference["edited"] and subject["edit"] == reference["edit"]
            edit = subject["edit"]
            ops = edit["operations"]
            assert ops[2]["signature"] == f"(value: {kind}) -> {kind}" and ops[2]["canonical_body"] == "{ value }"
            rhs = "bits(value)" if good else "0"
            assert ops[1]["rules"] == [{"kind": "ensures", "predicate": "bits(result) == "+rhs}]
            assert ops[3]["public_contract"] == ops[2]["provided_contract"] == {"local": "exact"}
            ids = subject["edited"]["identities"]
            for i, (call, expected) in enumerate(zip(subject["calls"], roster(label, matched), strict=True)):
                op, extra, error = expected
                args = {"workspace_id": edit["workspace_id"], "expected_revision": 1} | extra
                assert call["request"] == {"id": 700+i, "method": "tools/call",
                                           "params": {"name": op, "arguments": args}}
                http, body = call["reply"]
                assert http == 200 and body["id"] == 700+i
                result = body["result"]
                p = json.loads(result["content"][0]["text"])
                assert p == result.get("structuredContent", p)
                assert bool(result.get("isError")) == bool(error) and p.get("code") == error
                totals[error or "success"] += 1
                totals["ns"] += call["end"] - call["begin"]
                if error in ("InvalidArguments", "StaleRevision"):
                    assert not call["wire"]
                    continue
                if error:
                    p = p["verification"]
                assert p["workspace_id"] == args["workspace_id"] and p["revision"] == 1
                report = p["report"]["report"]
                timeout = label == "timeoutA" and not i
                status = "UNKNOWN" if timeout else ("VERIFIED" if good else "REJECTED")
                assert report["floating_solver"] == {"name": "Z3", "version": "4.13.3"}
                assert report["status"] == status
                rows = report["floating_checks"]
                assert [r["kind"] for r in rows] == ["body_conformance", "public_refinement"]
                assert [r["status"] for r in rows] == [status, "VERIFIED"]
                assert rows[1]["interface_hash"] == ids["api"]
                for r in rows:
                    assert r["contract_hash"] == r["provided_contract_hash"] == ids["exact"]
                    assert r["implementation_hash"] == ids["identity"]
                witness = None
                if not good:
                    model = rows[0]["counterexample"]
                    assert model["value"] == model["result"] and model["value"]["type"] == kind
                    witness = int(model["value"]["bits"], 16)
                    assert 0 < witness < 2**WIDTH[kind]
                    totals["witnesses"] += 1
                if timeout:
                    assert rows[0]["diagnostic"] == "verification time limit"
                both = label == "readerA" or (label == "heldA" and i == 1)
                public = both or (label == "heldA" and matched) or (i > 0 and label in ("sharedB", "timeoutA"))
                assert [r.get("reused", False) for r in rows] == [both, public]
                stats = p["cache_stats"]
                assert stats["verdicts"]["hits"] == both + public
                assert stats["certificates"] == {"generated": 0, "replayed": 0}
                expected = queries(WIDTH[kind], good)
                if timeout:
                    del expected[1]
                elif public:
                    expected = [] if both else expected[:2]
                answers, starts = replay(call["wire"], WIDTH[kind], witness, expected)
                want = [] if both else ["sat", "unsat" if good else "sat"]
                if timeout:
                    assert starts == 2
                    want = ["sat"]
                if not public:
                    want += ["sat", "unsat", "unsat"]
                assert answers == want and stats["direct_z3_checks_started"] == len(want)
                totals.update(checks=len(want), roles=2, hits=both+public, versions=starts)
    print(path.name, dict(totals))


if __name__ == "__main__":
    assert __debug__
    print("cvc5", sha256(CVC.read_bytes()).hexdigest())
    for name in ("managed", "matched"):
        check((Path(sys.argv[1]) if len(sys.argv)>1 else HERE) / (name+".json"), name == "matched")
