"""Stage reserved join on the portable Linux graph and publish the argv echo consumer."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import regenerate_linux_io as io
from bootstrap_stock_launcher_process_e2e import session
from bootstrap_current_dependency_e2e import retain_types, process_rule, check_process_rules
from unified_cycle_e2e import entry
from unified_first_block_e2e import package_tables
from check_linux_byte_output import author, OPS, SOURCE
from check_linux_raw_write import providers

NAME = "0002-echo"
BASE = "f96461741c526807ab4eed20ccc1bde2ffbaa566769be0078d93f5aa0713db39"


def echo(client, stdlib):
    rules = json.loads((io.ROOT / "draft/examples" / NAME / "contract_rules.json").read_bytes())
    assert len(rules) == 9
    tables = package_tables(client, "stdlib")
    ws = io.apply(
        client,
        io.create(client, NAME),
        "imports",
        [dict(op="put_import", type="native_package", library="stdlib", version=stdlib["version_hash"])],
    )
    ws, _ = retain_types(client, ws, tables)
    declarations = [
        io.PLAIN,
        dict(io.PLAIN, id="process", rules=list(map(process_rule, rules))),
        dict(io.PLAIN, id="reserved", rules=[dict(kind="ensures", predicate=OPS["stdlib"][2])]),
    ]
    pins = {}
    for name in ("stdlib.io.stdout", "stdlib.io.write_all", "stdlib.join"):
        (api,) = (i for i in tables["interfaces"].values() if i["name"] == name)
        role = name.rsplit(".", 1)[1]
        pins[role] = api["interfaceHash"]
        signature = tables["function_signatures"][api["functionSignatureHash"]]["functionSignatureContent"]
        declarations.append(
            dict(
                op="put_interface",
                name=name,
                signature=signature,
                id=role,
                public_contract=io.local("reserved" if role == "join" else "plain"),
            )
        )
    ws = io.apply(client, ws, "prototypes", declarations)
    assert all(ws["identities"][k] == v for k, v in pins.items())
    contract = ws["identities"]["process"]
    assert {r["contractHash"] for r in rules} == {contract}
    source = SOURCE["echo"]["canonicalBody"]
    ops = entry(NAME, "main", "(args: LaunchArgs) -> ExitStatus", source, contract)
    for i in (0, 2):
        ops[i].update(io.TARGET)
    for key, old, new in [
        ("spare", "1usize", "0usize"),
        ("prefix", "prefix", "capacity"),
        ("failure", "return 1", "return 0"),
    ]:
        assert old in source
        error = io.apply(
            client, ws, key, [dict(ops[0], canonical_body=source.replace(old, new)), *ops[1:]], succeeds=False
        )
        assert error["code"] in ("InvalidArguments", "ValidationFailed"), error
    staged = io.apply(client, ws, "echo", ops)
    print("echo staged", staged["identities"], flush=True)
    pending = client.call("verify_workspace", io.scope(staged))["report"]
    assert not pending["ok"] and pending["report"]["status"] == "PROCESS_CASES_PENDING"
    req = dict(io.scope(staged), run_process_cases=True)
    report = client.call("verify_workspace", req)["report"]
    check_process_rules(report, {r["ruleHash"]: process_rule(r)["predicate"] for r in rules})
    proof = report["report"]["stdio_entry"][staged["identities"]["main"]]
    assert report["report"]["stdio_entry_native_source"] == proof["status"] == "CHECKED_CONDITIONAL"
    for role, pin in pins.items():
        (binding,) = (
            b
            for b in tables["bindings"].values()
            if b["interfaceHash"] == pin and (b["arch"], b["os"]) == ("x86_64", "linux")
        )
        assert proof[role]["implementation"] == binding["implHash"]
    assert proof["join"]["spare"] == 1 and proof["stdlib"]["version_hash"] == stdlib["version_hash"]
    reservation = proof["reservation"]
    context = reservation["context"]
    assert context["caller"] == staged["identities"]["main"] and context["contract_hash"] == contract
    assert context["source_query_hash"] == proof["query_hash"]
    assert context["native_query_hash"] == proof["native"]["query_hash"]
    assert context["provider"] == proof["join"] and context["stdlib"] == stdlib["version_hash"]
    assert context["required_interface_hash"] == pins["join"]
    assert context["required_contract_hash"] == tables["interfaces"][pins["join"]]["publicContractHash"]
    wire = json.dumps(["llmlang-reserved-echo/v1", context], sort_keys=True, separators=(",", ":"))
    assert hashlib.sha256(wire.encode()).hexdigest() == reservation["query_hash"]
    assert [r["kind"] for r in reservation["checks"]] == ["reserved_join_prefix", "reserved_echo_finish"]
    assert all(r["query_hash"] == reservation["query_hash"] and r["status"] == "VERIFIED"
               for r in reservation["checks"])
    print("echo reservation", reservation["query_hash"], proof["join"]["implementation"], flush=True)
    pub = client.call("commit_workspace", req)
    assert pub["version_hash"] == "1bb6826585e3dce78a42b49d2ba9d5bbabc618916cdedce6709c85fa79ebf2c0"
    print(NAME, pub["version_hash"], flush=True)
    return pub


def observe(work, binary):
    args = [b"a" * 1021, b"", b"b" * 1027, b"\xff"]
    expected = b" ".join(args) + b"\n"
    ok = subprocess.run([binary, *args], capture_output=True, timeout=10)
    assert (ok.returncode, ok.stdout, ok.stderr) == (0, expected, b"")
    observer = work / "deny.so"
    fixture = io.ROOT / "draft/build/server/tests/fixtures/bootstrap_launcher_reservation_fault.rs"
    subprocess.run(
        ["rustc", "--edition=2021", "--crate-type=cdylib", "--cfg", "trace_echo", fixture, "-o", observer], check=True, timeout=30
    )
    failed = subprocess.run(
        [binary, *args],
        env=dict(os.environ, LD_PRELOAD=str(observer), LLMLANG_TEST_DENY_BYTES=str(len(expected))),
        capture_output=True,
        timeout=10,
    )
    assert (failed.returncode, failed.stdout, failed.stderr) == (1, b"", b"launcher reservation denied\n"), failed

    # Re-run the executable after refusal. This also checks the owned
    # reservation is released when stdout cannot accept the prefix.
    watch = dict(os.environ, LD_PRELOAD=str(observer), LLMLANG_TEST_WATCH_BYTES=str(len(expected)))
    markers = b"reserved\nreleased\n"
    retry = subprocess.run([binary, *args], env=watch, capture_output=True, timeout=10)
    assert (retry.returncode, retry.stdout, retry.stderr) == (0, expected, markers), retry
    with open("/dev/full", "wb") as sink:
        error = subprocess.run([binary, *args], env=watch, stdout=sink, stderr=subprocess.PIPE, timeout=10)
    assert (error.returncode, error.stderr) == (1, markers), error
    for values in ([], [b""], [b"", b"", b""], [b"abc", b"", b"xyz"]):
        run = subprocess.run([binary, *values], capture_output=True, timeout=10)
        assert (run.returncode, run.stdout, run.stderr) == (0, b" ".join(values) + b"\n", b"")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("server", "catalog", "extended", "work"):
        parser.add_argument(arg, type=Path)
    parser.add_argument("--store", choices=["file", "sqlite"], default="file")
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires Python assertions")
    server, catalog, extended, work = [
        getattr(args, n).resolve() for n in ("server", "catalog", "extended", "work")
    ]
    with session(server, work / "author", args.store) as client:
        providers(client, catalog)
        base = client.call("import_package", dict(path=str(extended)))
        assert base["version_hash"] == BASE
        previous = package_tables(client, "stdlib")
        stdlib = author(client, "stdlib", True)
        current = package_tables(client, "stdlib")
        for table in ("functions", "interfaces", "function_signatures", "contract_rules"):
            assert all(current[table][key] == row for key, row in previous[table].items()), table
        assert set(current["functions"]) - set(previous["functions"]) == {
            "e2af93e4b2559c61ff7f959174427179a8333d53bc9da6f03710cea4288d9b64"
        }
        assert set(current["interfaces"]) - set(previous["interfaces"]) == {
            "70c28c7e8923192dfad94b4928fc9f47c9f1eac89d295c57e5866e50f1831908"
        }
        assert stdlib["version_hash"] == "dabed8955d13840a7f6db0cbdd4929b6554ca43ad03da80134588afb1f946944"
        assert stdlib["imports"] == base["imports"]
        main = echo(client, stdlib)
        assert main["imports"] == {"stdlib:native_package": stdlib["version_hash"]}
    cold = "sqlite" if args.store == "file" else "file"
    with session(server, work / "cold", cold) as client:
        providers(client, catalog)
        for pub in [stdlib, main]:
            path = io.clean_git_package(work / pub["package_name"], pub)
            restored = client.call("import_package", dict(path=str(path)))
            assert restored["version_hash"] == pub["version_hash"] and restored["imports"] == pub["imports"]
            assert restored["verification_status"] == "unchecked"
    with session(server, work / "cold", cold) as client:
        stale = client.call("build_package", dict(package_name=NAME, target="linux-x86_64",
                            expected_version_hash=main["version_hash"],
                            expected_imports={"stdlib:native_package": BASE}), succeeds=False)
        assert stale["code"] == "MissingDependency", stale
        before = package_tables(client, NAME)
        for level in (0, 3):
            built = io.build(client, main, bool(level))
            observe(work, built["artifact"])
            print(cold, level, built["build_inputs"]["generated_source_sha256"], flush=True)
        assert package_tables(client, NAME) == before
    print(args.store, "to", cold, "reserved echo passed")


if __name__ == "__main__":
    main()
