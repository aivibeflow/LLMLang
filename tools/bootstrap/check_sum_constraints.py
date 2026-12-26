"""MCP exercise for explicit repeated binders and declaration-fixed payloads."""

from pathlib import Path
from tempfile import TemporaryDirectory
import sys
import subprocess
import json
import shutil
from check_sum_contracts import (
    VERSION,
    apply,
    scope,
    create,
    io,
    publish,
    session,
    verify,
    clean_git_package,
    public_function,
    pin,
    check_edges,
    rejected,
    CONTRACT,
    SIG,
    BODY,
)

REL = dict(
    io.PLAIN,
    rules=[
        dict(kind="requires", predicate="value >= 0"),
        dict(kind="requires", predicate="other >= 0"),
        dict(kind="ensures", predicate="result >= 0"),
    ],
)
CASES = [
    ("choose", "Bool,T", "{ match item { Ok(flag) if flag => value, Ok(rest) => other, Err(_) => value } }"),
    ("same", "T,T", "{ match item { Ok(left) => value, Err(_) => other } }"),
    ("error", "T,I32", "{ match item { Ok(left) => value, Err(code) => other } }"),
    ("success", "I32,T", "{ match item { Ok(code) => value, Err(_) => other } }"),
]


def sig(pair):
    return f"<T>(item: Result<{pair}>, value: I32, other: I32) -> I32"


def failures(c):
    for i, (pair, body) in enumerate(
        [
            ("T,I32", "{ match item { Ok(left) => value, Err(code) => code } }"),
            ("I32,T", "{ match item { Ok(code) => code, Err(_) => value } }"),
        ]
    ):
        name = f"negative{i}"
        ops = public_function(name, "select", sig(pair), body)
        ws = apply(c, create(c, name), "leaf", [VERSION, REL, *ops])
        case = rejected(c, ws)
        assert case["status"] == "confirmed-source" and case["kind"] == "body-postcondition"
        args = case["arguments"]
        assert (
            args["sum_tag_0"] == bool(i)
            and case["observed_outcome"]["value"] == args["sum_tag_payload_0"] < 0
        )
    ws = create(c, "unknown")
    for i, pred in enumerate(["code >= 0", "sum_tag_payload_0 >= 0", "item == item"]):
        rule = dict(io.PLAIN, rules=[dict(kind="requires", predicate=pred)])
        ops = public_function("unknown", "bad", sig("I32,T"), CASES[-1][2])
        err = apply(c, ws, "unknown" + str(i), [VERSION, rule, *ops], succeeds=False)
        assert "unbound contract operand" in err["message"], err
    for i, body in enumerate(
        [
            CASES[0][2],
            "{ match item { Ok(x) => x, Err(_) => value } }",
            "{ match item { Ok(x) => x.field, Err(_) => value } }",
        ]
    ):
        ops = public_function("unknown", "bad", sig("T,T"), body)
        err = apply(c, ws, "abstract" + str(i), [VERSION, REL, *ops], succeeds=False)
        assert err["code"] in ("ValidationFailed", "InvalidArguments"), err


def two_errors(c):
    ops = public_function("guard", "select", SIG, BODY)
    ws = apply(c, create(c, "guard"), "leaf", [VERSION, CONTRACT, *ops])
    verify(c, ws)
    pub = publish(c, ws)
    ws = apply(c, create(c, "wrong"), "pin", [VERSION, CONTRACT, pin(pub), ops[1]])
    bad = io.linux_function("wrong", "swap", SIG, "{ guard::select::<T,E>(item, other, value) }")
    stage = apply(c, ws, "swap", [CONTRACT, *bad])
    r = c.call("verify_workspace", scope(stage))["report"]["report"]
    assert r["status"] == "REJECTED" and r["boogie_summary"]["errors"] == 2, r
    [check] = [k for k in r["checks"] if k["body"] == "errors"]
    cases = {v["kind"]: v for v in check["body_counterexamples"]}
    assert len(cases) == 2 and all(x["status"] == "confirmed-contract" for x in cases.values())
    pre = cases["callee-precondition"]
    post = cases["body-postcondition"]
    assert pre["invalid_call"]["arguments"]["value"] == pre["arguments"]["other"] < 0
    call = post["permitted_call"]
    assert call["outcome"]["value"] == call["arguments"]["value"] == post["arguments"]["other"] >= 0
    assert call["outcome"]["value"] != post["arguments"]["value"] >= 0
    assert c.call("commit_workspace", scope(stage), succeeds=False)["code"] == "VerificationFailed"
    assert call["interface_hash"] == pre["invalid_call"]["interface_hash"] == ws["identities"]["select_api"]
    assert (
        call["required_contract_hash"]
        == pre["invalid_call"]["required_contract_hash"]
        == ws["identities"]["plain"]
    )
    return check["modular_query_hash"], pub["version_hash"]


def run(server, work, store):
    with session(server, work / "author", store) as c:
        failures(c)
        query, wrong_version = two_errors(c)
        rows = [public_function("base", name, sig(pair), src) for name, pair, src in CASES]
        ws = apply(c, create(c, "base"), "all", [VERSION, REL, *sum(rows, [])])
        verify(c, ws)
        pub = publish(c, ws)
        print(store, pub["version_hash"], flush=True)
        empty = create(c, "relay")
        imports = [row[1] for row in rows]
        err = apply(
            c,
            empty,
            "misbound",
            [VERSION, REL, dict(pin(pub), version=wrong_version), *imports],
            succeeds=False,
        )
        assert err["code"] == "MissingDependency", err
        start = apply(c, empty, "pin", [VERSION, REL, pin(pub), *imports])
        for i, (pair, args) in enumerate(
            [("I32,U8", "::<I32>"), ("I32,I32", "::<U8>"), ("I32,I32", ""), ("I32,I32", "::<I32,I32>")]
        ):
            ops = io.linux_function(
                "relay", "bad", sig(pair)[3:], "{ base::same" + args + "(item, value, other) }"
            )
            err = apply(c, start, "bad" + str(i), [REL, *ops], succeeds=False)
            assert err["code"] in ("ValidationFailed", "InvalidArguments"), err
        forward = io.linux_function(
            "relay", "forward", sig("Bool,T"), "{ base::choose::<T>(item, value, other) }"
        )
        middle = apply(c, start, "forward", [REL, *forward])
        calls = []
        paths = [("relay", "forward", "base", "choose", ["T"], [0, 1, 2])]
        for name, pair, _ in CASES:
            owner, target = ("relay", "forward") if name == "choose" else ("base", name)
            calls.extend(
                io.linux_function(
                    "relay",
                    name,
                    sig(pair)[3:].replace("T", "I32"),
                    "{ " + owner + "::" + target + "::<I32>(item, value, other) }",
                )
            )
            paths.append(("relay", name, owner, target, ["I32"], [0, 1, 2]))
        stage = apply(c, middle, "all", [REL, *calls])
        states = {"base": ws["identities"], "relay": {**middle["identities"], **stage["identities"]}}
        proof = verify(c, stage)
        checks = proof["dependency_upgrade"]["checks"]
        current = publish(c, stage)
        pubs = {"base": pub, "relay": current}
        paths_on_disk = {n: clean_git_package(work / n, v) for n, v in pubs.items()}
    with session(server, work / "restore", store) as c:
        for name, path in paths_on_disk.items():
            restored = c.call("import_package", {"path": str(path)})
            assert restored["version_hash"] == pubs[name]["version_hash"]
        built = io.build(c, current, store == "sqlite")
        assert built["verification_status"] == "unchecked"
        edges = check_edges(c, states, pubs, checks, built["build_inputs"], paths)
        assert len({e["obligation"] for e in edges}) == 5
        program = "fn main() {"
        for name, _, _ in CASES:
            values = (
                [("Ok(true)", 9), ("Ok(false)", 4), ("Err(-3)", 9)]
                if name == "choose"
                else [("Ok(-3)", 9), ("Err(-3)", 4)]
            )
            for value, expected in values:
                program += f"assert_eq!(restored::{built['exports']['relay.'+name]}({value},9,4),{expected});"
        subprocess.run(
            [io.compile_witness(work, built, "O3" if store == "sqlite" else "O0", "proof", program + "}")],
            check=True,
            timeout=30,
        )
    broken = work / "broken"
    shutil.copytree(paths_on_disk["relay"], broken)
    receipt = broken / "verification_obligations.dump"
    receipt.write_bytes(receipt.read_bytes()[:-1])
    with session(server, work / "corrupt", store) as c:
        c.call("import_package", {"path": str(paths_on_disk["base"])})
        err = c.call("import_package", {"path": str(broken)}, succeeds=False)
        assert err["code"] == "ValidationFailed" and "invalid frame length" in err["message"], err
    return dict(versions={n: v["version_hash"] for n, v in pubs.items()}, edges=edges, rejected_query=query)


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("assertions required")
    with TemporaryDirectory() as d:
        results = [run(Path(sys.argv[1]).resolve(), Path(d) / store, store) for store in ("file", "sqlite")]
        assert results[0] == results[1]
        ledger = Path(__file__).resolve().parents[2] / "draft/reports/implementation-046-constraints.json"
        assert results[0] == json.loads(ledger.read_text()), results
        print("Both stores matched the exact five-edge constraint ledger")
