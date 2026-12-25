"""Stage reserved join on the portable Linux graph and publish the argv echo consumer."""

import argparse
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
        ["rustc", "--edition=2021", "--crate-type=cdylib", fixture, "-o", observer], check=True, timeout=30
    )
    failed = subprocess.run(
        [binary, *args],
        env=dict(os.environ, LD_PRELOAD=str(observer), LLMLANG_TEST_DENY_BYTES=str(len(expected))),
        capture_output=True,
        timeout=10,
    )
    assert (failed.returncode, failed.stdout, failed.stderr) == (1, b"", b"launcher reservation denied\n"), failed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("server", "catalog", "extended", "work"):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires Python assertions")
    server, catalog, extended, work = [
        getattr(args, n).resolve() for n in ("server", "catalog", "extended", "work")
    ]
    with session(server, work / "author") as client:
        providers(client, catalog)
        base = client.call("import_package", dict(path=str(extended)))
        assert base["version_hash"] == BASE
        stdlib = author(client, "stdlib", True)
        assert stdlib["version_hash"] == "dabed8955d13840a7f6db0cbdd4929b6554ca43ad03da80134588afb1f946944"
        assert stdlib["imports"] == base["imports"]
        main = echo(client, stdlib)
        assert main["imports"] == {"stdlib:native_package": stdlib["version_hash"]}
    with session(server, work / "cold") as client:
        providers(client, catalog)
        for pub in [stdlib, main]:
            path = io.clean_git_package(work / pub["package_name"], pub)
            restored = client.call("import_package", dict(path=str(path)))
            assert restored["version_hash"] == pub["version_hash"] and restored["imports"] == pub["imports"]
        observe(work, io.build(client, main, False)["artifact"])
    print("echo cold File/O0 and reservation denial passed")


if __name__ == "__main__":
    main()
