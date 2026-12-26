"""Probe only the local typed portions of the historical Linux applications."""

import argparse
import json
from pathlib import Path
import subprocess

from check_syscall_examples import (
    DRAFT, ROOT, VERSIONS, PACKAGE, io, group, session, refusal, verify, package_tables,
)
from syscall_entry_flow import ARITY, FLOW, FUNCTIONS, arity_ops, function, requirements, inspect_requirements
from bootstrap_current_unified_boundary_e2e import wire_spans


def identities(c, pub):
    rows = package_tables(c, pub["package_name"])
    archived = group.archived_function_rows(Path(pub["package_path"]))
    raw = (Path(pub["package_path"]) / "manifest.pb").read_bytes()
    _, version, registry = [raw[a:b].decode() for a, b in wire_spans(raw, (1, 2, 3))]
    manifest = dict(language_version=version, language_component_registry_digest=registry)
    group.check_source_identities(rows, manifest, archived)
    return {pin: (row["bodyHash"], row["canonicalBody"]) for pin, row in rows["functions"].items()}


def dispatch(c, optimize):
    ops = arity_ops()
    rule, main = ops[:2]
    first = 'if &args[0][..] == b"a" { return 4; }'
    second = 'if &args[1][..] == b"b" { return 5; }'
    source = main["canonical_body"].replace("return 0;", f"{first} {second} return 0;")
    main["canonical_body"] = source
    # Replace the original successful two-path case with an overlapping
    # match. Each additional pair reaches just one of the two guards.
    both, = (r["predicate"] for r in rule["rules"] if r["predicate"]["args"] == ["61", "62"])
    both["exit"] = 4
    cases = [(["61", "63"], 4), (["", "62"], 5)]
    for args, status in cases:
        rule["rules"].append(dict(kind="process_case", predicate=dict(
            rule["rules"][0]["predicate"], id=f"ordered-{len(rule['rules'])}", args=args, exit=status)))
    w = io.create(c, ARITY)
    malformed = [
        source.replace("args[0]", "args[2]"),
        source.replace("args[1]", "other[1]"),
        source.replace("[..]", "[1..]"),
        source.replace("return 4;", "return 4; return 1;"),
        source.replace("return 5;", "return args;"),
    ]
    for i, bad in enumerate(malformed):
        refusal(c, w, f"guard-{i}", [rule, dict(main, canonical_body=bad)])
    w = io.apply(c, w, "ordered", ops)
    args = dict(io.scope(w), run_process_cases=True)
    r = c.call("verify_workspace", args)["report"]
    assert r["ok"] and r["report"]["status"] == "TESTED", r
    pub = c.call("commit_workspace", args)
    rows = identities(c, pub)
    ((pin, (_, text)),) = rows.items()
    assert pin == "f25753ba142f7763cc9009fdcb274360a9cce5d6654d6f742bf1a3d79c6cf4b2"
    assert "match slice::len(args)" in text and text.index("args[0]") < text.index("args[1]")
    other = source.replace(f"{first} {second}", f"{second} {first}")
    for label, body in (("same", text), ("other", other)):
        variant = [rule, dict(main, canonical_body=body), dict(ops[2], name=label + ".main"), *ops[3:]]
        staged = io.apply(c, io.create(c, label), label, variant)
        assert (staged["identities"]["main"] == pin) == (label == "same")
        if label == "other":
            req = dict(io.scope(staged), run_process_cases=True)
            result = c.call("verify_workspace", req)["report"]
            assert not result["ok"] and any(r["status"] == "FAILED" for r in result["report"]["process_cases"])
            assert c.call("commit_workspace", req, succeeds=False)["code"] == "VerificationFailed"
    built = io.build(c, pub, optimize)
    assert built["verification_status"] == "unchecked"
    for case in rule["rules"]:
        p = case["predicate"]
        out = subprocess.run([built["artifact"], *map(bytes.fromhex, p["args"])], capture_output=True, timeout=10)
        assert (out.returncode, out.stdout, out.stderr) == (p["exit"], b"", b"")
    print("ordered", pub["version_hash"], pin, len(rule["rules"]), flush=True)
    return rows


def repeated(c):
    (row,) = json.loads((DRAFT / "examples/0006-syscall-pipe-poll/functions.json").read_bytes())
    prefix, rest = row["canonicalBody"].split("if unsafe", 1)
    assert "pipe2(" in rest
    source = prefix + "return fds[0]; }"
    name = "pipe_initializer"
    fn, api, bind = io.linux_function(name, "initial", "() -> I32", source)
    rule = dict(io.PLAIN, rules=[dict(kind="ensures", predicate="result == -1")])
    w = io.create(c, name)

    def value(elements, label):
        return dict(fn, id=label, canonical_body=source.replace("-1_i32; 2", elements))

    for i, bad in enumerate(["-1_u32; 2", "-2147483649i32; 2", "-read(); 2", "-1_i32; 0", "-1_i32; 257"]):
        refusal(c, w, f"repeat-{i}", [rule, value(bad, "bad")])
    w = io.apply(c, w, "repeat", [rule, fn, api, bind, value("-1i32, -1i32", "expanded")])
    assert w["identities"]["initial"] == w["identities"]["expanded"]
    r = verify(c, w)["report"]["report"]
    assert r["status"] == "VERIFIED" and r["boogie_summary"]["verified"] == 2
    print("repeat", r["status"], r.get("boogie_summary"), flush=True)
    pub = c.call("commit_workspace", io.scope(w))
    rows = identities(c, pub)
    ((pin, (_, text)),) = rows.items()
    assert pin == "78719fac602b35f522b88b3a2a6058d6f457298a287a566b060562ea264419b5"
    assert "let mut fds = [-1i32, -1i32]" in text
    wrong = value("0i32; 2", "initial")
    invalid = io.apply(c, io.create(c, "wrong_init"), "changed", [
        rule, wrong, dict(api, name="wrong_init.initial"), bind])
    assert invalid["identities"]["initial"] not in rows
    assert not c.call("verify_workspace", io.scope(invalid))["report"]["ok"]
    assert c.call("commit_workspace", io.scope(invalid), succeeds=False)["code"] == "VerificationFailed"
    return rows


def mixed(c):
    for name in (PACKAGE, "libc"):
        p = c.call("import_package", dict(path=str(ROOT / name)))
        assert p["version_hash"] == VERSIONS[name]
    t = package_tables(c, "libc")
    (api,) = (a for a in t["interfaces"].values() if a["name"] == "libc.errno_message")
    sig = t["function_signatures"][api["functionSignatureHash"]]["functionSignatureContent"]
    rules = [dict(kind=r["kind"], predicate=r["predicate"]["expression"])
             for r in t["contract_rules"].values() if r["contractHash"] == api["publicContractHash"]]
    w = io.apply(c, io.create(c, FLOW), "imports", [
        *requirements(), dict(op="put_import", type="native_package", library="libc", version=VERSIONS["libc"]),
        dict(io.PLAIN, rules=rules),
        dict(op="put_interface", id="errno", name=api["name"], signature=sig, public_contract=io.local("plain")),
    ])
    assert w["identities"]["errno"] == api["interfaceHash"]
    rule, fn = function("echo_prefix")[:2]
    overload = dict(op="put_interface", id="other", name=PACKAGE + ".read_window",
                    signature=sig, public_contract=w["identities"]["plain"])
    err = refusal(c, w, "ambiguous", [overload, rule, fn])
    assert "ambiguous" in err["message"], err
    for label, path in [("missing", "syscall_example_ops::missing"), ("consumed", "libc::errno_message")]:
        bad = fn["canonical_body"].replace("syscall_example_ops::read_window", path)
        err = refusal(c, w, label, [rule, dict(fn, canonical_body=bad)])
        reason = "missing qualified package interface" if label == "missing" else "unsupported scalar signature type"
        assert reason in err["message"], err
    w = io.apply(c, w, "selected", [op for k in FUNCTIONS for op in function(k)])
    r = verify(c, w)["report"]["report"]
    assert r["status"] == "VERIFIED" and r["boogie_summary"]["verified"] == 12
    print("selected", r["status"], r.get("boogie_summary"), flush=True)
    pub = c.call("commit_workspace", io.scope(w))
    rows = identities(c, pub)
    assert pub["imports"] == {name + ":native_package": VERSIONS[name] for name in (PACKAGE, "libc")}
    inspect_requirements({key: package_tables(c, key) for key in (FLOW, PACKAGE)})
    expected = group.archived_function_rows(ROOT / FLOW)
    assert len(rows) == len(FUNCTIONS)
    for pin, (body, text) in rows.items():
        assert (body, text) == (expected[pin][1], expected[pin][-1])
    return rows


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("work", type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires assertions")
    args.work.mkdir(parents=True)
    for store in ("file", "sqlite"):
        with session(args.server.resolve(), args.work.resolve() / store, store) as c:
            rows = [dispatch(c, store == "sqlite"), repeated(c), mixed(c)]
            if store == "file":
                previous = rows
            else:
                assert rows == previous
            print(store, list(map(len, rows)), flush=True)
