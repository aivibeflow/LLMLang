"""Publish local control flow for Linux examples without executing foreign operations."""

import argparse
from copy import deepcopy
import json
from pathlib import Path
import subprocess

from check_syscall_examples import (
    PACKAGE,
    ROOT,
    STEPS,
    VERSIONS,
    group,
    io,
    operations,
    session,
    entry,
    package_tables,
    verify,
)

FLOW = "syscall_entry_flow"
ARITY = "copy_arity"
# Inputs are observations. Positive statuses or counts never grant permission to issue a call.
FUNCTIONS = {
    "echo_prefix": (
        "(count: I64, sent: I64, written: I64) -> I64",
        """{
        let limit = syscall_example_ops::read_window(count, 8192);
        return 'echo: {
            if limit <= 0 { break 'echo limit; }
            syscall_example_ops::advance(sent, limit, written)
        };
        }""",
        "(count == -4 and result == -4) or (count == 0 and result == 0) or ((count < 0 and count != -4 or count > 8192) and result == -1) or (count > 0 and count <= 8192 and (result == -1 or (sent >= 0 and result >= sent and result <= count)))",
    ),
    "copy_exit": (
        "(transfer: I64, output_closed: I64, input_closed: I64) -> I32",
        """{
        let result = syscall_example_ops::copy_result(transfer, output_closed, input_closed);
        return if result != 0 { 1i32 } else { 0i32 };
        }""",
        "(transfer == 0 and output_closed >= 0 and input_closed == 0 and result == 0) or ((transfer != 0 or output_closed < 0 or input_closed != 0) and result == 1)",
    ),
    "diagnostic_bytes": (
        "(raw: I64) -> I64",
        """{
        let errno = syscall_example_ops::diagnostic_errno(raw);
        return 'diagnostic: {
            if errno == 0 { break 'diagnostic 0; }
            if errno < 10 { break 'diagnostic 24; }
            if errno < 100 { break 'diagnostic 25; }
            if errno < 1000 { break 'diagnostic 26; }
            27
        };
        }""",
        "((raw < -4095 or raw >= 0) and result == 0) or (raw >= -4095 and raw <= -1000 and result == 27) or (raw >= -999 and raw <= -100 and result == 26) or (raw >= -99 and raw <= -10 and result == 25) or (raw >= -9 and raw <= -1 and result == 24)",
    ),
    "pipe_exit": (
        "(initial: I64, written: I64, ready: I64, events: I64, count: I64, byte: I64, output_closed: I64, input_closed: I64) -> I32",
        """{
        let passed = syscall_example_ops::pipe_exchange(initial, written, ready, events, count, byte);
        let status = syscall_example_ops::pipe_result(passed, output_closed, input_closed);
        return if status == 0 { 0i32 } else { 1i32 };
        }""",
        "((result == 0) == (initial == 0 and written == 1 and ready == 1 and events != quotient(events, 2) * 2 and count == 1 and byte == 120 and output_closed == 0 and input_closed == 0)) and (result == 0 or result == 1)",
    ),
    "wait_step": (
        "(child: I64, waited: I64, status: I64) -> I64",
        """{
        return 'wait: {
            if child < 0 { break 'wait 1; }
            if child == 0 { break 'wait -2; }
            syscall_example_ops::wait_result(child, waited, status)
        };
        }""",
        "(child < 0 and result == 1) or (child == 0 and result == -2) or (child > 0 and ((waited == -4 and result == -1) or (waited != -4 and result >= 0 and result <= 255)))",
    ),
    "tcp_exit": (
        "(exchanged: Bool, server: I64, client: I64, listener: I64) -> I32",
        """{
        let status = syscall_example_ops::tcp_result(exchanged, server, client, listener);
        return if status == 0 { 0i32 } else { 1i32 };
        }""",
        "(exchanged and server >= 0 and client >= 0 and listener >= 0 and result == 0) or ((not exchanged or server < 0 or client < 0 or listener < 0) and result == 1)",
    ),
}


def requirements():
    yield dict(op="put_import", type="native_package", library=PACKAGE, version=VERSIONS[PACKAGE])
    for role in STEPS:
        rule, _, api, _ = operations(role)
        yield rule
        yield api


def function(name):
    sig, source, post = FUNCTIONS[name]
    fn, api, bind = (io.public_function if name == "diagnostic_bytes" else io.linux_function)(
        FLOW, name, sig, source
    )
    rule = dict(io.PLAIN, id="post_" + name, rules=[dict(kind="ensures", predicate=post)])
    fn["provided_contract"] = api["public_contract"] = io.local(rule["id"])
    return [rule, fn, api, bind]


# The original Copy task rejects the wrong arity before conversion. A zero
# here only means the preflight can hand control to pathname conversion.
COPY = group.DRAFT / "examples/0005-syscall-copy"
CASES = [([], 2), (["61"], 2), (["61", "62"], 0), (["", "ff"], 0), (["61", "62", "63"], 2)]


def arity_ops():
    (original,) = json.loads((COPY / "functions.json").read_bytes())
    (signature,) = json.loads((COPY / "function_signatures.json").read_bytes())
    assert signature["functionSignatureHash"] == original["functionSignatureHash"]
    preflight = original["canonicalBody"].split("let source =", 1)[0].strip()
    assert preflight.split() == "{ if slice::len(args) != 2 { return 2; }".split()
    rules = [
        dict(
            kind="process_case",
            predicate=dict(
                id=f"arity-{i}",
                requirements=["two-path-arguments"],
                args=args,
                stdin="",
                stdout="",
                stderr="",
                stdout_sink="capture",
                exit=status,
            ),
        )
        for i, (args, status) in enumerate(CASES)
    ]
    main = entry(
        ARITY, "main", signature["functionSignatureContent"], preflight + " return 0; }", io.local("process")
    )
    for index in (0, 2):
        main[index].update(io.TARGET)
    return [dict(io.PLAIN, id="process", rules=rules), *main]


def author_arity(c):
    ws = io.apply(c, io.create(c, ARITY), "arity", arity_ops())
    pending = c.call("verify_workspace", io.scope(ws))["report"]
    assert not pending["ok"] and pending["report"]["status"] == "PROCESS_CASES_PENDING"
    args = dict(io.scope(ws), run_process_cases=True)
    result = c.call("verify_workspace", args)["report"]
    print(result["report"]["status"])
    assert result["ok"] and result["report"]["status"] == "TESTED"
    return c.call("commit_workspace", args)


def author_flow(c):
    w = io.apply(c, io.create(c, FLOW), "provider", list(requirements()))
    staged = io.apply(c, w, "flow", [op for k in FUNCTIONS for op in function(k)])
    # Use the proved local length and require exact agreement with the
    # formatter's reported extent before returning a descriptor intent.
    ids = staged["identities"]
    fn, api, bind = io.linux_function(
        FLOW,
        "diagnostic_fd",
        "(raw: I64, used: I64) -> I64",
        f"""{{
        let expected = call("{ids['diagnostic_bytes']}", "{ids['post_diagnostic_bytes']}", raw);
        return 'emit: {{
            if expected == 0 {{ break 'emit -1; }}
            if used != expected {{ break 'emit -1; }}
            2
        }};
    }}""",
    )
    condition = "(result == -1 or result == 2) and ((result == 2) == ((raw >= -4095 and raw <= -1000 and used == 27) or (raw >= -999 and raw <= -100 and used == 26) or (raw >= -99 and raw <= -10 and used == 25) or (raw >= -9 and raw <= -1 and used == 24)))"
    rule = dict(io.PLAIN, id="post_fd", rules=[dict(kind="ensures", predicate=condition)])
    fn["provided_contract"] = api["public_contract"] = io.local("post_fd")
    staged = io.apply(c, staged, "intent", [rule, fn, api, bind])
    r = verify(c, staged)["report"]["report"]
    print(r["status"], r["boogie_summary"])
    return io.publish(c, staged)


PIN = {
    FLOW: "fa962602e203f0cfd73dd1ba107de6790990bd61f28a51d2bdc83c30d3494936",
    ARITY: "160792bfe8f4d31bd2328f29ac6cbd32cae7ca46be68aec92834a5e389d0cd86",
}
IMPORTS = {PACKAGE + ":native_package": VERSIONS[PACKAGE]}


def linked(work, builds, level):
    data = b""
    for name, mode in (("libc", "formatter"), (FLOW, "control")):
        built = builds[name]
        uses = [
            f"use restored::{symbol} as {role.split('.')[-1]};" for role, symbol in built["exports"].items()
        ]
        source = work / (mode + ".rs")
        source.write_text(
            "\n".join(uses) + "\n" + Path(__file__).with_name("syscall_entry_witness.rs").read_text()
        )
        executable = source.with_suffix("")
        subprocess.run(
            [
                "rustc",
                "--edition=2021",
                "--cfg",
                mode,
                "--extern",
                "restored=" + built["artifact"],
                "-C",
                f"opt-level={level}",
                str(source),
                "-o",
                str(executable),
            ],
            check=True,
            timeout=45,
        )
        data = subprocess.run([executable], input=data, capture_output=True, timeout=10, check=True).stdout


def negative(c):
    from check_syscall_examples import refusal

    w = io.create(c, FLOW)
    imports = list(requirements())
    wrong = deepcopy(imports)
    wrong[0]["version"] = VERSIONS["libc"]
    err = io.apply(c, w, "wrong-provider", wrong, succeeds=False)
    assert err["code"] == "MissingDependency", err
    w = io.apply(c, w, "requirements", imports)
    for name, old, new in [
        ("echo_prefix", "break 'echo", "break 'outer"),
        ("echo_prefix", "break 'echo limit;", "return limit; break 'echo limit;"),
        ("copy_exit", "else { 0i32 }", ""),
        ("pipe_exit", "{ 0i32 }", "{ true }"),
        ("tcp_exit", "{ 0i32 }", "{ 1i32; 0i32 }"),
    ]:
        ops = function(name)
        assert old in ops[1]["canonical_body"]
        ops[1]["canonical_body"] = ops[1]["canonical_body"].replace(old, new)
        refusal(c, w, "invalid-" + name + str(len(new)), ops)
    ops = function("diagnostic_bytes")
    ops[1]["canonical_body"] = ops[1]["canonical_body"].replace(
        "break 'diagnostic 24", "break 'diagnostic 25"
    )
    bad = io.apply(c, w, "wrong-length", ops)
    r = c.call("verify_workspace", io.scope(bad))["report"]
    assert not r["ok"]
    assert c.call("commit_workspace", io.scope(bad), succeeds=False)["code"] == "VerificationFailed"

    w = io.create(c, ARITY)
    for label, old, new in (
        ("mismatched", "len(args)", "len(argv)"),
        ("side-effect", "return 2;", "return 2; return 0;"),
        ("extra", "return 0;", "return 0; return 1;"),
        ("overflow", "return 0;", "return 2147483648;"),
    ):
        ops = arity_ops()
        ops[1]["canonical_body"] = ops[1]["canonical_body"].replace(old, new)
        refusal(c, w, label, ops)
    ops = arity_ops()
    ops[0]["rules"] = [dict(kind="ensures", predicate="result == 0")]
    refusal(c, w, "wrong-rule", ops)
    ops = arity_ops()
    ops[0]["rules"][0]["predicate"]["exit"] = 1
    bad = io.apply(c, w, "wrong-process-expectation", ops)
    req = dict(io.scope(bad), run_process_cases=True)
    r = c.call("verify_workspace", req)["report"]
    assert not r["ok"] and any(case["status"] == "FAILED" for case in r["report"]["process_cases"])
    assert c.call("commit_workspace", req, succeeds=False)["code"] == "VerificationFailed"


def call_references(node):
    if isinstance(node, dict):
        if node.get("kind") == "package_call":
            yield node["reference"]
        for value in node.values():
            yield from call_references(value)
    if isinstance(node, list):
        for value in node:
            yield from call_references(value)


def inspect_requirements(tables):
    flow, provider = tables[FLOW], tables[PACKAGE]
    refs = [r for fn in flow["functions"].values() for r in call_references(fn["semanticBody"])]
    assert len(refs) == len(STEPS)
    assert {r["qualified_interface"] for r in refs} == {PACKAGE + "." + name for name in STEPS}
    for r in refs:
        key = r["required_interface_hash"]
        api = provider["interfaces"][key]
        assert r["package_slot"] == PACKAGE and r["qualified_interface"] == api["name"]
        assert r["required_contract_hash"] == api["publicContractHash"]
        assert r["function_signature_hash"] == api["functionSignatureHash"]
        assert flow["interfaces"][key] == api


def inspect_flow(tables):
    inspect_requirements(tables)
    flow = tables[FLOW]

    def implementation(name):
        (api,) = (x for x in flow["interfaces"].values() if x["name"] == FLOW + "." + name)
        (binding,) = (b for b in flow["bindings"].values() if b["interfaceHash"] == api["interfaceHash"])
        return binding["implHash"]

    (edge,) = (e for e in flow["verification_obligations"].values() if e["kind"] == "call_compatibility")
    assert edge["callerImplHash"] == implementation("diagnostic_fd")
    assert edge["calleeImplHash"] == implementation("diagnostic_bytes")
    assert (
        edge["callerRequiredContractHash"]
        == flow["functions"][edge["calleeImplHash"]]["providedContractHash"]
    )


def staged_identities(c, flat):
    arity = arity_ops()
    copy = function("copy_exit")
    diagnostic = function("diagnostic_bytes")
    if flat:
        arity[1]["canonical_body"] = "{ match slice::len(args) { 2 => return 0, _ => return 2, } }"
        copy[1]["canonical_body"] = """{
        let result = syscall_example_ops::copy_result(transfer, output_closed, input_closed);
        if result != 0 { return 1i32; } else { return 0i32; }
        }"""
        diagnostic[1]["canonical_body"] = """{
        let errno = syscall_example_ops::diagnostic_errno(raw);
        if errno == 0 { return 0; }
        if errno < 10 { return 24; }
        if errno < 100 { return 25; }
        if errno < 1000 { return 26; }
        return 27;
        }"""
    c.call("import_package", dict(path=str(ROOT / PACKAGE)))
    return [
        io.apply(c, io.create(c, name), "identity", ops)["identities"]
        for name, ops in [(FLOW, [*requirements(), *copy, *diagnostic]), (ARITY, arity)]
    ]


def author(server, work):
    with session(server, work / "flat") as c:
        flat = staged_identities(c, True)
    with session(server, work / "guards") as c:
        assert flat == staged_identities(c, False)
    with session(server, work / "negative") as c:
        c.call("import_package", dict(path=str(ROOT / PACKAGE)))
        negative(c)
        assert {r["name"] for r in c.call("inspect_spg", {})["packages"]} == {PACKAGE}
    with session(server, work / "author") as c:
        c.call("import_package", dict(path=str(ROOT / PACKAGE)))
        for pub in (author_flow(c), author_arity(c)):
            name = pub["package_name"]
            assert pub["version_hash"] == PIN[name]
            assert pub["imports"] == (IMPORTS if name == FLOW else {})
            assert group.semantic_files(Path(pub["package_path"])) == group.semantic_files(ROOT / name)


def checkouts(work):
    graph = {}
    for name, version in (VERSIONS | PIN).items():
        pub = dict(
            package_name=name,
            version_hash=version,
            imports=IMPORTS if name == FLOW else {},
            package_path=ROOT / name,
        )
        path = io.clean_git_package(work / "git" / name, pub)
        assert io.archive_files(path) == io.archive_files(ROOT / name)
        graph[name] = dict(pub, package_path=path)
    return graph


def replay(server, work, store, graph, prior=None):
    from check_syscall_examples import proofs

    receipts = {}
    with session(server, work / store, store) as c:
        group.restore(c, graph)
        tables = {k: package_tables(c, k) for k in graph}
        inspect_flow(tables)
        for k in VERSIONS:
            proofs(c, k, tables[k])
        w = c.call("open_workspace", dict(package_name=FLOW))
        r = verify(c, w)["report"]["report"]
        expected = set(tables[FLOW]["functions"])
        assert r["status"] == "VERIFIED" and len(r["checks"]) == len(expected) == 7
        assert {r["identities"][a["function"]]["implementation_hash"] for a in r["checks"]} == expected
        assert all(a["body"] == a["refinement"] == "verified" for a in r["checks"])
        w = c.call("open_workspace", dict(package_name=ARITY))
        result = c.call("verify_workspace", dict(io.scope(w), run_process_cases=True))["report"]
        assert result["ok"] and result["report"]["status"] == "TESTED"
        observed = result["report"]["process_cases"]
        assert len(observed) == len(CASES)
        assert {a["case"]["id"]: a["case"] for a in observed if a["status"] == "PASSED"} == {
            r["predicate"]["id"]: r["predicate"] for r in arity_ops()[0]["rules"]
        }
        for level in (0, 3):
            receipts[level] = {}
            builds = {}
            for k in (FLOW, ARITY, "libc", "linux_net"):
                b = io.build(c, graph[k], level == 3, prior[level][k] if prior else None)
                assert b["verification_status"] == "unchecked"
                inputs = b["build_inputs"]
                if level == 0:
                    group.check_source_identities(
                        tables[k], inputs, group.archived_function_rows(graph[k]["package_path"])
                    )
                    if k == FLOW:
                        stale = deepcopy(inputs)
                        stale["resolved_dependencies"][0]["version_hash"] = VERSIONS["libc"]
                        err = c.call(
                            "build_package",
                            dict(
                                package_name=k,
                                target="linux-x86_64",
                                expected_imports=IMPORTS,
                                expected_version_hash=PIN[k],
                                expected_build_inputs=stale,
                                optimize=False,
                            ),
                            succeeds=False,
                        )
                        assert (
                            err["code"] == "MissingDependency" and "recorded build inputs" in err["message"]
                        )
                declared = (
                    [dict(importer=FLOW, library=PACKAGE, version_hash=VERSIONS[PACKAGE], imports={})]
                    if k == FLOW
                    else []
                )
                assert inputs["resolved_dependencies"] == declared
                owners = [FLOW, PACKAGE] if k == FLOW else [k]
                selected = {
                    (n, r["interfaceHash"], r["implHash"])
                    for n in owners
                    for r in tables[n]["bindings"].values()
                }
                assert len(inputs["bindings"]) == len(selected)
                assert {
                    (r["package_name"], r["interface_hash"], r["impl_hash"]) for r in inputs["bindings"]
                } == selected
                receipts[level][k] = inputs
                builds[k] = b
            for args, status in CASES:
                run = subprocess.run(
                    [builds[ARITY]["artifact"], *map(bytes.fromhex, args)], capture_output=True, timeout=10
                )
                assert (run.returncode, run.stdout, run.stderr) == (status, b"", b"")
            folder = work / "native" / store / str(level)
            folder.mkdir(parents=True)
            linked(folder, builds, level)
            print(store, level, "passed", flush=True)
    assert prior is None or prior == receipts
    (work / (store + ".json")).write_text(json.dumps(receipts, sort_keys=True, indent=2) + "\n")
    return receipts


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("work", type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires Python assertions")
    work, server = args.work.resolve(), args.server.resolve()
    work.mkdir(parents=True)
    author(server, work)
    graph = checkouts(work)
    file_inputs = replay(server, work, "file", graph)
    replay(server, work, "sqlite", graph, file_inputs)


if __name__ == "__main__":
    main()
