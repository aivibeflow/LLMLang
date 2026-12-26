"""Author the current hosted task and scoped atomic sources through ordinary MCP."""
import argparse
import json
import os
import shutil
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from atomic_builtins import hosted_thread_wrappers, wrappers
from completion_wait_e2e import wait_operations
from host_threads_target import PUBLICATION_BODY, PUBLICATION_NAME, PUBLICATION_PREDICATE, build_start_fault
from mcp_e2e import local, scope
from unified_completion_work_e2e import contents
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply, digest, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package

TASK = set("""task_yield task_cancel_new task_cancel task_completion task_completion_is_ready
task_completion_wait task_completion_wait_for task_completion_wait_yield_for task_run_cancellable_pair_i64""".split())
ATOMIC = {"atomic_new_i64", "atomic_load_i64", "atomic_store_i64", "thread_run_scoped_i64"}
TARGET = {"arch": "x86_64", "os": "linux"}
PLAIN = {"op": "put_contract", "id": "plain", "rules": []}
VERSION = {"op": "set_version", "version": "1", "expected_version": None}
PROVIDERS = {n: (s, b) for n, s, b in [*hosted_thread_wrappers(), *wrappers()] if n in TASK | ATOMIC}


def definition(package, name, signature, source):
    ops = public_function(package, name, signature, source)
    for item in [ops[0], ops[2]]:
        item.update(TARGET)
    return ops


def setup(runtime, names):
    return [VERSION, PLAIN, {"op": "put_import", "type": "native_package", "library": "builtin",
                            "version": runtime["version_hash"]},
            *[definition("builtin", n, *PROVIDERS[n])[1] for n in sorted(names)]]


def stage(client, name, ops, *, succeeds=True):
    w = create(client, name)
    if name != "builtin":
        index = next(i for i, op in enumerate(ops) if op["op"] == "put_function")
        w = apply(client, w, "setup", ops[:index])
        ids = w["identities"]
        ops = ops[index:]
        for op in ops:
            for k in ("public_contract", "provided_contract"):
                if k in op:
                    op[k] = ids[op[k]["local"]]
    w = apply(client, w, name, ops, succeeds=succeeds)
    return w


def author(client, name, ops):
    w = stage(client, name, ops)
    checked = verify(client, w)
    report = checked["report"]["report"]
    print(name, report["status"], len(report["primitive_boundaries"]), flush=True)
    pub = publish(client, w)
    print(name, pub["version_hash"], flush=True)
    return pub, checked


def waits(runtime):
    ops = setup(runtime, TASK)
    for op in wait_operations():
        if op["op"] == "put_function":
            ops.extend(definition("waits", op["id"], op["signature"], op["canonical_body"]))
    ops.append({"op": "set_entry_point", "implementation": local("main"), "expected_implementation": None})
    return ops


def atomic(runtime, name=PUBLICATION_NAME, body=PUBLICATION_BODY):
    ops = setup(runtime, ATOMIC)
    ops.append({"op": "put_contract", "id": "guarantee", "rules": [{"kind": "ensures", "predicate": PUBLICATION_PREDICATE}]})
    probe = definition(name, "probe", "() -> I64", body)
    probe[0]["provided_contract"] = probe[1]["public_contract"] = local("guarantee")
    return ops + probe


ROOT = Path(__file__).resolve().parent / "fixtures" / "hosted_typed"


def refusals(client, runtime, rows):
    errors = {}
    w = client.call("open_workspace", {"package_name": "waits"})
    funcs = {op["id"]: op for op in wait_operations() if op["op"] == "put_function"}
    plain = next(iter(rows.values()))["providedContractHash"]
    for label, name, before, after in [
        ("double_use", "main", "&second, moved", "&second, cold"),
        ("abandoned", "main", "&second, moved", "&second, waits::producer()"),
        ("wrong_capture", "main", "waits::producer()", "waits::producer(&first)"),
        ("escape", "main", "let moved = cold;", "let moved = &cold;"),
        ("blocking", "observe", "task_completion_wait_for", "task_completion_block_for"),
        ("unpolled", "producer", ".await", ""),
        ("reawait", "producer", ".await", ".await.await"),
        ("invalid_cancel", "cancel_waiter", "task_cancel(waiter)", "task_cancel(&view)"),
    ]:
        op = funcs[name]
        body = op["canonical_body"].replace(before, after)
        assert body != op["canonical_body"]
        errors[label] = apply(client, w, label, [dict(op, **TARGET, provided_contract=plain,
                                        canonical_body=body)], succeeds=False)
    prior = verify(client, w)["scheduling_projection"]
    tables = client.call("inspect_spg", {"package_name": "waits", "mode": "raw"})["tables"]
    api, = (key for key, r in tables["interfaces"].items() if r["name"] == "waits.producer")
    old, = (r["implHash"] for r in tables["bindings"].values() if r["interfaceHash"] == api)
    main, = (key for key, r in prior["functions"].items() if r["submitted"])
    producer = funcs["producer"]
    changed = apply(client, w, "new_worker", [
        dict(producer, **TARGET, provided_contract=plain,
             canonical_body=producer["canonical_body"].replace("19i64", "18i64")),
        {"op": "bind", **TARGET, "interface": api, "implementation": local("producer"),
         "expected_implementation": old},
    ])
    updated = verify(client, changed)["scheduling_projection"]
    submitted = {pin for _, pin in updated["functions"][main]["submitted"]}
    assert prior["context"] != updated["context"] and old not in submitted
    assert changed["identities"]["producer"] in submitted
    provider = client.call("open_workspace", {"package_name": "builtin"})
    signature, source = PROVIDERS["task_completion_wait_for"]
    for label, sig, body, os_name in [
        ("wrong_target", signature, source, "macos"),
        ("wrong_result", signature.replace("Bool", "Unit"), source, "linux"),
        ("operand_order", signature, source.replace("completion, timeout_ms", "timeout_ms, completion"), "linux"),
    ]:
        op = definition("builtin", "changed", sig, body)[0]
        errors[label] = apply(client, provider, label, [dict(op, os=os_name, provided_contract=plain)], succeeds=False)
    current = client.call("open_workspace", {"package_name": PUBLICATION_NAME})
    probe = definition(PUBLICATION_NAME, "bad", "() -> I64", PUBLICATION_BODY)[0]
    for label, before, after in [("order", "Acquire", "Release"), ("moved", "||", "move ||"),
                                  ("start", "Err(_)", "Err(code)")]:
        errors[label] = apply(client, current, label, [dict(probe, provided_contract=plain,
                                     canonical_body=PUBLICATION_BODY.replace(before, after))], succeeds=False)
    changed = PUBLICATION_BODY.replace("Acquire", "Relaxed").replace("Release", "Relaxed")
    w = stage(client, "relaxed", atomic(runtime, "relaxed", changed))
    failed = client.call("verify_workspace", scope(w))["report"]
    assert not failed["ok"] and 2 in failed["report"]["concurrency_checks"][0]["possible_results"], failed
    errors["relaxed"] = client.call("commit_workspace", scope(w), succeeds=False)
    assert errors["relaxed"]["code"] == "VerificationFailed"
    errors["relaxed"] = {k: errors["relaxed"][k] for k in ("code", "message")}
    return errors


def native(client, work, name, version):
    request = {"package_name": name, "expected_version_hash": version, "target": "linux-x86_64"}
    client.call("build_package", dict(request, expected_version_hash="0" * 64), succeeds=False)
    client.call("build_package", dict(request, target="macos-aarch64"), succeeds=False)
    for level in (0, 3):
        built = client.call("build_package", dict(request, optimize=bool(level)))
        assert built["verification_status"] == "unchecked" and built["version_hash"] == version
        print(name, level, "unchecked", flush=True)
        if name == "waits":
            subprocess.run([built["artifact"]], check=True, timeout=10)
        else:
            probe = built["exports"][name + ".probe"]
            source = work / "publication.rs"
            source.write_text(f"""fn main() {{
                if std::env::args_os().nth(1).is_some() {{
                    assert_eq!(llmlang_native::{probe}(), -1);
                }} else {{
                    for _ in 0..64 {{ assert!([0,1,3].contains(&llmlang_native::{probe}())); }}
                }}
            }}""")
            binary = work / "publication"
            subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "--extern",
                            f"llmlang_native={built['artifact']}", source, "-o", binary], check=True, timeout=30)
            subprocess.run([binary], check=True, timeout=10)
            subprocess.run([binary, "expect-failure"], check=True, timeout=10,
                           env={**os.environ, "LD_PRELOAD": str(build_start_fault(work))})


def exercise(binary, work, store):
    pubs, rows, receipts = {}, {}, {}
    with session(binary, work / "author", store) as client:
        ops = [VERSION, PLAIN]
        for n, (s, b) in PROVIDERS.items():
            ops.extend(definition("builtin", n, s, b))
        runtime, receipts["builtin"] = author(client, "builtin", ops)
        pubs["builtin"] = runtime
        for name, app in [("waits", waits(runtime)), (PUBLICATION_NAME, atomic(runtime))]:
            pubs[name], receipts[name] = author(client, name, app)
        assert {name: pub["version_hash"] for name, pub in pubs.items()} == {
            "builtin": "5867f173c6ee16a305f895a46d3814f26fc0a9299e9e3f3a75d7510f1cba206c",
            "waits": "7463df30bdebe269abfa19d0c869d1683db747f70876f0d2b011610c79522d16",
            PUBLICATION_NAME: "7c378792bc92ecdf3d701d062fe29e7fd11abb2edf852e1da05fd279a5f51c0b",
        }
        for name, pub in pubs.items():
            fixture = ROOT / name
            assert contents(pub["package_path"]) == contents(fixture)
            rows[name] = client.call("inspect_spg", {"package_name": name, "mode": "raw"})["tables"]["functions"]
            for row in rows[name].values():
                assert row["canonicalBody"]
                assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", row["semanticBody"])
            report = receipts[name]["report"]["report"]
            for boundary in report["primitive_boundaries"]:
                assert boundary["status"] == "ASSUMED"
                assert boundary["primitive_runtime_digest"] and boundary["primitive_contract_hash"]
                if name != "builtin":
                    assert boundary["calls"]
                    for call in boundary["calls"]:
                        assert call["verification_context_hash"] and call["obligation_hash"]
                        assert call["callee_impl_hash"] == boundary["implementation_hash"]
            if name != "builtin":
                assert receipts[name]["dependency_upgrade"]["ok"]
                for check in receipts[name]["dependency_upgrade"]["checks"]:
                    assert check["candidate_version"] == runtime["version_hash"]
                    assert check["implementation_proof"]["status"] == "ASSUMED"
                    assert check["assumptions"] and check["impl_hash"] in rows["builtin"]
        functions = receipts["waits"]["scheduling_projection"]["functions"]
        assert sorted(f["known_may_mask"] for f in functions.values()) == [2, 6, 6, 16]
        main, = (key for key, row in functions.items() if row["submitted"])
        assert {pin for _, pin in functions[main]["submitted"]} == set(functions) - {main}
        checks = receipts[PUBLICATION_NAME]["report"]["report"]["concurrency_checks"]
        assert len(checks) == 2
        for check in checks:
            assert check["possible_results"] == [-1, 0, 1, 3] and check["status"] == "VERIFIED"
            assert len(check["primitive_assumptions"]) == 4
        errors = refusals(client, runtime, rows["waits"])
    checkouts = {name: clean_git_package(work / name, dict(pub, package_path=str(ROOT / name)))
                 for name, pub in pubs.items()}
    with session(binary, work / "clean", store) as client:
        corrupt = work / "corrupt" / "waits"
        shutil.copytree(checkouts["waits"], corrupt)
        stored = corrupt / "functions.dump"
        data = stored.read_bytes()
        assert b"19i64" in data
        stored.write_bytes(data.replace(b"19i64", b"18i64", 1))
        for name, path in checkouts.items():
            if name == "waits":
                errors["stale_text"] = client.call("import_package", {"path": str(corrupt)}, succeeds=False)["code"]
            loaded = client.call("import_package", {"path": str(path)})
            assert loaded["version_hash"] == pubs[name]["version_hash"]
    with session(binary, work / "clean", store) as client:
        for name, pub in pubs.items():
            w = client.call("open_workspace", {"package_name": name})
            replay = verify(client, w)
            assert replay.get("scheduling_projection") == receipts[name].get("scheduling_projection")
            assert replay["report"]["report"]["primitive_boundaries"] == receipts[name]["report"]["report"]["primitive_boundaries"]
            assert client.call("inspect_spg", {"package_name": name, "mode": "raw"})["tables"]["functions"] == rows[name]
            if name != "builtin":
                native(client, work, name, pub["version_hash"])
    # The other registered timed wait has the same signature and contract.
    # Interface and operand agreement must not authorize a different primitive.
    with session(binary, work / "substitution", store) as client:
        ops = [VERSION, PLAIN]
        for n in sorted(TASK):
            actual = "task_completion_wait_yield_for" if n == "task_completion_wait_for" else n
            ops.extend(definition("builtin", n, *PROVIDERS[actual]))
        errors["substitution"] = stage(client, "builtin", ops, succeeds=False)
        assert "exact matching builtin wrapper" in errors["substitution"]["message"], errors
    return {"versions": {n: p["version_hash"] for n, p in pubs.items()}, "rows": rows,
            "errors": errors, "checks": checks, "scheduling": functions}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--evidence", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        result = {store: exercise(args.server.resolve(strict=True), Path(tmp) / store, store)
                  for store in ("file", "sqlite")}
        for key in result["file"]:
            assert result["file"][key] == result["sqlite"][key], key
        if args.evidence:
            args.evidence.write_text(json.dumps(result, indent=2) + "\n")
