"""ADR-054 discovery and a checked caller across two maintained stdlib versions."""
import argparse
from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack, contextmanager
import json
from threading import Barrier
from unittest.mock import patch
import os
from pathlib import Path
import sys

from maintained_parameter_search_e2e import CATALOG, DRAFT, session
from mcp_e2e import TestSession, connect_http
from mcp_test_daemon import daemon
from unified_first_block_e2e import package_tables
from unified_parameter_discovery import LINUX, TOOL, create, exact, local, named, publish, query, scope, verify
from unified_record_mutation import run_native_witness
from unified_size_spelling_e2e import apply, public_function

sys.path.insert(0, str(DRAFT.parent / "tools/bootstrap"))
from current_linux_examples import extend

OPS = "syscall_example_ops"
CLIENT = dict(package_name="client")
TRIPLE = [exact("I64")] * 3
FILTER = dict(runtime_profile="auto", only_features=["lang.type.i64"])


def pin(name, version):
    return dict(op="put_import", library=name, type="native_package", version=version)


def refusal(c, selection, params, **options):
    return c.call(TOOL, dict(scope=selection, parameters=params, target=LINUX, **options), succeeds=False)


def author(c, provider, std):
    ws = apply(c, create(c, "client"), "pins", [pin(OPS, provider), pin("stdlib", std)])
    rows = query(c, scope(ws), TRIPLE, **FILTER)["matches"]
    assert [r["interface_name"] for r in rows] == [OPS + "." + k for k in ("advance", "copy_result", "wait_result")]
    assert all(r["binding_version"] == provider and r["eligibility"]["required_features"] == ["lang.type.i64"]
               for r in rows)
    selected = rows[1]
    assert not query(c, scope(ws), TRIPLE, runtime_profile="auto", only_features=[])["matches"]
    mixed = [exact("I64"), exact("Bool"), exact("I64")]
    result = query(c, scope(ws), mixed)
    assert result == query(c, scope(ws), mixed[1:] + mixed[:1])
    match, = result["matches"]
    assert match["interface_name"] == OPS + ".pipe_result"
    assert match["function_signature_content"] == "(passed: Bool, output_closed: I64, input_closed: I64) -> I64"
    assert not query(c, scope(ws), [exact("Bool"), exact("Bool"), exact("I64")])["matches"]
    signature = selected["function_signature_content"]
    name = selected["interface_name"]
    tables = package_tables(c, OPS)
    rule, = [r for r in tables["contract_rules"].values() if r["contractHash"] == selected["contract_hash"]]
    assert rule["kind"] == "ensures"
    requirement = [
        dict(op="put_contract", id="post", rules=[dict(kind="ensures", predicate=rule["predicate"]["expression"])]),
        dict(op="put_interface", id="require", name=name, signature=signature, public_contract=local("post")),
    ]
    held = apply(c, ws, "retain", requirement)
    assert held["identities"]["require"] == selected["interface_hash"]
    assert held["identities"]["post"] == selected["contract_hash"]
    order = [p.split(":")[0] for p in signature[1:signature.index(")")].split(", ")]
    assert order == ["transfer", "output_closed", "input_closed"]

    def forward(operands):
        body = "{ return " + name.replace(".", "::") + "(" + ", ".join(operands) + "); }"
        fn, api, binding = public_function("client", "ordered", signature, body)
        fn["provided_contract"] = api["public_contract"] = selected["contract_hash"]
        return [fn, api, binding]

    wrong = apply(c, held, "wrong", forward(order[::-1]))
    assert not c.call("verify_workspace", scope(wrong))["report"]["ok"]
    assert c.call("commit_workspace", scope(wrong), succeeds=False)["code"] == "VerificationFailed"
    correct = apply(c, create(c, "client"), "pins", [pin(OPS, provider), pin("stdlib", std)])
    correct = apply(c, correct, "retain", requirement)
    draft = apply(c, correct, "ordered", forward(order))
    assert verify(c, draft)["report"]["report"]["status"] == "VERIFIED"
    return publish(c, draft)


def records(c):
    std = package_tables(c, "stdlib")
    types = {v["canonicalDeclaration"]["name"]: k for k, v in std["structures"].items()}
    desc = {"struct_impl_hash": types["stdlib.File"]}
    handles = query(c, CLIENT, [named("stdlib.File")])
    assert handles == query(c, CLIENT, [exact(desc)])
    assert len(handles["matches"]) == 2
    for mode, name in (("exclusive", "stdlib.File.dispose"), ("value", "stdlib.io.close")):
        row, = query(c, CLIENT, [named("stdlib.File", mode)])["matches"]
        assert row["interface_name"] == name
    assert not query(c, CLIENT, [named("stdlib.File", "shared")])["matches"]
    assert not query(c, CLIENT, [exact({"struct_impl_hash": "f"*64})])["matches"]
    assert not query(c, CLIENT, [exact(desc)], runtime_profile="auto")["matches"]
    assert not query(c, CLIENT, [exact(desc)], target="linux-i686")["matches"]
    assert not query(c, CLIENT, [exact(desc)], target=None)["matches"]


def stale_history(c, state, cursor):
    # Substitute a complete, correctly indexed verification history. Neither
    # the client binding nor the provider VersionHash covers these tables.
    base = state / "packages"
    provider = base / OPS / "@unified"
    source = base / "stdlib" / "@unified"
    original = {p: p.read_bytes() for p in provider.glob("verification_*")}
    assert len(original) == 4
    try:
        for path, content in original.items():
            replacement = (source / path.name).read_bytes()
            assert replacement != content
            path.write_bytes(replacement)
        for options in ({}, FILTER, dict(cursor=cursor)):
            error = refusal(c, CLIENT, TRIPLE, **options)
            assert error["code"] == "ValidationFailed" and OPS in error["message"], error
            assert "differs from the restored catalog" in error["message"], error
    finally:
        for path, content in original.items():
            path.write_bytes(content)


def wrong_layout(c, state):
    # These two files agree with each other but describe a different target.
    root = state / "packages/stdlib/@unified"
    source = DRAFT / "packages/profiles/darwin/stdlib"
    original = {p: p.read_bytes() for p in root.glob("structure_layouts.*")}
    assert len(original) == 2
    try:
        for path, content in original.items():
            replacement = (source / path.name).read_bytes()
            assert replacement != content
            path.write_bytes(replacement)
        for options in ({}, dict(runtime_profile="auto")):
            error = refusal(c, CLIENT, [named("stdlib.File")], **options)
            assert error["code"] == "ValidationFailed" and "stdlib" in error["message"], error
    finally:
        for path, content in original.items():
            path.write_bytes(content)


def warm_continuation(c, state, cursor):
    # No stat tuple, old sidecar or previously verified page authorizes
    # skipping reads. Keep the same inode, length and timestamps.
    provider = state / "packages" / OPS / "@unified"
    expected = query(c, CLIENT, TRIPLE, cursor=cursor)
    for filename in ("package.pb", "manifest.pb", "bindings.index.pb",
                     "verification_runs.dump", "function_features.pb"):
        path = provider / filename
        data = path.read_bytes()
        stat = path.stat()
        altered = bytearray(data)
        altered[16 if filename.endswith(".dump") else 0] ^= 0xff
        try:
            path.write_bytes(altered)
            os.utime(path, ns=(stat.st_atime_ns, stat.st_mtime_ns))
            error = refusal(c, CLIENT, TRIPLE, cursor=cursor)
            assert error["code"] == "ValidationFailed" and OPS in error["message"], error
        finally:
            path.write_bytes(data)
        assert query(c, CLIENT, TRIPLE, cursor=cursor) == expected

    for filename in ("unexpected.dump", "bindings.index.json", "package.json"):
        extra = provider / filename
        extra.touch(exist_ok=False)
        try:
            assert refusal(c, CLIENT, TRIPLE, cursor=cursor)["code"] == "ValidationFailed"
        finally:
            extra.unlink()

    for filename in ("bindings.index.pb", "function_features.pb"):
        path = provider / filename
        saved = path.with_suffix(".saved")
        path.rename(saved)
        try:
            if filename == "function_features.pb":
                assert query(c, CLIENT, TRIPLE, cursor=cursor) == expected
                assert not path.exists()
            else:
                assert refusal(c, CLIENT, TRIPLE, cursor=cursor)["code"] == "ValidationFailed"
        finally:
            saved.rename(path)


def damage(c, state):
    for owner, file, params in (
        (OPS, "verification_runs.dump", TRIPLE),
        (OPS, "bindings.dump", TRIPLE),
        ("client", "verification_obligations.dump", TRIPLE),
        ("stdlib", "structure_layouts.dump", [named("stdlib.File")]),
        ("stdlib", "function_features.pb", [exact("U8"), exact("ByteSlice")]),
    ):
        path = state / "packages" / owner / "@unified" / file
        original = path.read_bytes()
        try:
            path.write_bytes(original + b"x")
            for options in ({}, dict(runtime_profile="auto")):
                error = refusal(c, CLIENT, params, **options)
                assert error["code"] == "ValidationFailed" and owner in error["message"], error
        finally:
            path.write_bytes(original)


@contextmanager
def clients(binary, state, store):
    with daemon(binary, "--state-store", store, "--state-dir", state,
                startup_timeout=300, shutdown_timeout=180) as (url, token), ExitStack() as stack:
        yield [TestSession(stack.enter_context(connect_http(url, token=token, timeout=900)), state)
               for _ in range(4)]


def read_during_commit(writer, readers, cursor, operation, replacing):
    # Independent HTTP sessions share the daemon's serialized service. Release
    # three requests alongside the actual commit, accepting either serial order.
    requests = [dict(scope=CLIENT, parameters=TRIPLE, target=LINUX, **extra)
                for extra in ({}, dict(cursor=cursor), FILTER)]
    gate = Barrier(len(readers) + 1, timeout=60)

    def observe(index):
        result = readers[index].client.call_tool(TOOL, requests[index])
        if result.get("isError"):
            return (result.get("structuredContent") or json.loads(result["content"][0]["text"]))["code"]
        return result["structuredContent"]

    def race(index):
        gate.wait()
        return observe(index)

    call = writer.call
    observations = []

    def commit(name, args, **options):
        if name != "commit_workspace":
            return call(name, args, **options)
        before = [observe(i) for i in range(len(readers))]
        with ThreadPoolExecutor(max_workers=len(readers)) as pool:
            tasks = [pool.submit(race, i) for i in range(len(readers))]
            gate.wait()
            result = call(name, args, **options)
            during = [task.result() for task in tasks]
        after = [observe(i) for i in range(len(readers))]
        missing, valid = (after, before) if replacing else (before, after)
        assert missing == ["MissingDependency"] * 3, missing
        assert len(valid[0]["matches"]) == 5 and valid[2]["matches"]
        if replacing:
            assert valid[1]["matches"] == valid[0]["matches"][1:]
        else:
            assert valid[1] == "InvalidArguments"
        for old, seen, new in zip(before, during, after):
            assert seen in (old, new), (old, seen, new)
            observations.append("before" if seen == old else "after")
        return result

    with patch.object(writer, "call", commit):
        publication = operation()
    assert len(observations) == 3
    print("provider" if replacing else "client", observations, flush=True)
    return publication


def replay(binary, directory, store):
    directory.mkdir(parents=True)
    state = directory / "state"
    with clients(binary, state, store) as sessions:
        c, *readers = sessions
        versions = {}
        for path in CATALOG["profiles"]["linux-framing"][:3] + ["packages/profiles/linux-syscall-examples/" + OPS]:
            pub = c.call("import_package", dict(path=str(DRAFT / path)))
            assert pub["version_hash"] == CATALOG["pins"][path]
            versions[pub["package_name"]] = pub["version_hash"]
        print(store, "providers restored", flush=True)
        client = author(c, versions[OPS], versions["stdlib"])
        print(store, "caller committed", client["version_hash"], flush=True)
        records(c)
        original = query(c, CLIENT, TRIPLE)
        assert len(original["matches"]) == 5
        cursor = query(c, CLIENT, TRIPLE, limit=1)["next_cursor"]
        assert query(c, CLIENT, TRIPLE, cursor=cursor)["matches"] == original["matches"][1:]
        assert refusal(c, CLIENT, TRIPLE, cursor=cursor, **FILTER)["code"] == "InvalidArguments"
        warm_continuation(c, state, cursor)
        stale_history(c, state, cursor)
        wrong_layout(c, state)
        damage(c, state)
        assert query(c, CLIENT, TRIPLE) == original
        print(store, "damage refused", flush=True)
        changed = read_during_commit(c, readers, cursor, lambda: extend(c), replacing=True)
        version = changed["version_hash"]
        assert version == CATALOG["pins"]["packages/profiles/linux-examples/stdlib"]
        assert refusal(c, CLIENT, TRIPLE)["code"] == "MissingDependency"
        update = apply(c, c.call("open_workspace", CLIENT), "repin", [pin("stdlib", version)])
        verify(c, update)
        current = read_during_commit(c, readers, cursor, lambda: publish(c, update), replacing=False)
        assert current["version_hash"] == client["version_hash"] and current["imports"] != client["imports"]
        assert query(c, CLIENT, TRIPLE) == original
        error = refusal(c, CLIENT, TRIPLE, cursor=cursor)
        assert error["code"] == "InvalidArguments" and "cursor" in error["message"]
        records(c)
        print(store, "repin invalidated cursor", flush=True)
    with session(binary, state, store) as c:
        assert query(c, CLIENT, TRIPLE) == original
        assert refusal(c, CLIENT, TRIPLE, cursor=cursor)["code"] == "InvalidArguments"
        records(c)
        for level in (0, 3):
            built = c.call("build_package", dict(**CLIENT, target=LINUX, optimize=bool(level),
                           expected_version_hash=current["version_hash"], expected_imports=current["imports"]))
            symbol = built["exports"]["client.ordered"]
            run_native_witness(directory, built, level, "ordered", f"""
use llmlang_native::{symbol} as call;
fn main() {{
    for a in [i64::MIN, -1, 0, 1, i64::MAX] {{
        for b in [-7, 0, 2] {{
            for c in [-9, 0, 4] {{
                let expected = if a != 0 {{ a }} else if b < 0 {{ b }} else {{ c }};
                assert_eq!(call(a, b, c).unwrap(), expected);
            }}
        }}
    }}
}}
""")
            print(store, level, "45 ordered calls", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("--store", choices=["file", "sqlite"])
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires assertions")
    for store in [args.store] if args.store else ("file", "sqlite"):
        replay(args.server.resolve(), args.work.resolve() / store, store)
