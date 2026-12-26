"""Verify the calculator and journal with exact published sequence and arithmetic providers."""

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
from check_linux_raw_write import providers
from check_linux_arithmetic import GROUPS, author as arithmetic
from check_linux_iterators import author as sequences

ENTRIES = {
    "balance_ops": ("0010-balance-transfer", 14, "(args: LaunchArgs) -> ExitStatus"),
    "calculator_ops": ("0003-calculator", 27, "() -> ExitStatus"),
}
STD = "18fbccda0a2f4c223144aa50397f0948d90263590afcaa12afe0af97680c2438"
BASE = "dabed8955d13840a7f6db0cbdd4929b6554ca43ad03da80134588afb1f946944"
TEMPLATES = json.loads((io.ROOT / "draft/src/library/canonical_ast/byte_output/numeric.json").read_bytes())

PUBLISHED = {
    "calculator_ops": "2d625062059689ddae8281b73d0e1bd4c54c28c03a41ac4aa0e10a14078e8af8",
    "balance_ops": "b4f3e7a1f908b699440282ecc60d7d24d39888233302ac755bbf55b4fe71ed88",
}


def extend(server, catalog, base, work):
    with session(server, work / "state") as c:
        providers(c, catalog)
        pubs = {name: arithmetic(c, name) for name in ENTRIES}
        old = c.call("import_package", dict(path=str(base)))
        assert old["version_hash"] == BASE
        pubs["stdlib"] = sequences(c, True)
        assert pubs["stdlib"]["version_hash"] == STD and pubs["stdlib"]["imports"] == old["imports"]
        for name, pub in pubs.items():
            io.clean_git_package(work / name, pub)


def restore(c, catalog, graph, pkg):
    providers(c, catalog)
    for name, version in [("stdlib", STD), (pkg, GROUPS[pkg][2])]:
        imported = c.call("import_package", dict(path=str(graph / name / "checkout" / name)))
        assert imported["version_hash"] == version


def author(c, pkg, *, stdlib=STD, source_controls=()):
    name, count, signature = ENTRIES[pkg]
    template = TEMPLATES[pkg]
    tables = {k: package_tables(c, k) for k in ("stdlib", pkg)}
    imports = {"stdlib": stdlib, pkg: GROUPS[pkg][2]}
    ws = io.apply(
        c,
        io.create(c, name),
        "imports",
        [dict(op="put_import", type="native_package", library=k, version=v) for k, v in imports.items()],
    )
    ws, _ = retain_types(c, ws, tables["stdlib"])
    process = [
        r
        for r in json.loads((io.ROOT / "draft/examples" / name / "contract_rules.json").read_bytes())
        if r["kind"] == "process_case"
    ]
    assert len(process) == count and {r["contractHash"] for r in process} == {template["contract"]}
    ops = [dict(io.PLAIN, id="process", rules=list(map(process_rule, process)))]
    expected = {"process": template["contract"]}
    contracts = {}
    for i, role in enumerate(template["calls"]):
        table = tables[role.split(".")[0]]
        (api,) = (a for a in table["interfaces"].values() if a["name"] == role)
        pin = api["publicContractHash"]
        if pin not in contracts:
            contracts[pin] = key = "contract" + str(i)
            rules = []
            for rule in table["contract_rules"].values():
                if rule["contractHash"] != pin:
                    continue
                decl = dict(kind=rule["kind"])
                if "predicate" in rule:
                    decl["predicate"] = rule["predicate"]["expression"]
                if "errorLabel" in rule:
                    decl["error_label"] = rule["errorLabel"]
                rules.append(decl)
            ops.append(dict(io.PLAIN, id=key, rules=rules))
            expected[key] = pin
        key = "provider" + str(i)
        expected[key] = api["interfaceHash"]
        ops.append(
            dict(
                op="put_interface",
                id=key,
                name=role,
                signature=table["function_signatures"][api["functionSignatureHash"]]["functionSignatureContent"],
                public_contract=io.local(contracts[pin]),
            )
        )
    ws = io.apply(c, ws, "prototypes", ops)
    assert ws["identities"] == expected
    print("retained", name, len(template["calls"]), flush=True)
    body = template["canonicalBody"]
    ops = entry(name, "main", signature, body, template["contract"])
    for i in [0, 2]:
        ops[i].update(io.TARGET)
    for i, (old, new) in enumerate(
        [
            *source_controls,
            ("checked_mul", "checked_add"),
            ("iter_mut", "iter"),
            ("and_then", "map"),
            ("96];", "16];") if pkg == "balance_ops" else ("capacity * 2usize", "capacity"),
        ]
    ):
        assert old in body
        err = io.apply(
            c, ws, "bad" + str(i), [dict(ops[0], canonical_body=body.replace(old, new)), *ops[1:]], succeeds=False
        )
        assert err["code"] in ("InvalidArguments", "ValidationFailed")
    staged = io.apply(c, ws, "entry", ops)
    print("staged", name, staged["identities"], flush=True)
    pending = c.call("verify_workspace", io.scope(staged))["report"]
    assert not pending["ok"] and pending["report"]["status"] == "PROCESS_CASES_PENDING"
    req = dict(io.scope(staged), run_process_cases=True)
    checked = c.call("verify_workspace", req)["report"]
    if not checked["ok"]:
        print(str(checked)[:1900], flush=True)
    check_process_rules(checked, {r["ruleHash"]: process_rule(r)["predicate"] for r in process})
    subject = checked["report"]["stdio_entry"][staged["identities"]["main"]]
    assert subject["status"] == "CHECKED_CONDITIONAL" and subject["stdlib"]["version_hash"] == stdlib
    assert set(subject["numeric"]["providers"]) == set(template["calls"][2:])
    for role, proof in subject["numeric"]["providers"].items():
        table = tables[role.split(".")[0]]
        (api,) = (key for key, value in table["interfaces"].items() if value["name"] == role)
        bindings = [
            b
            for b in table["bindings"].values()
            if b["interfaceHash"] == api
            and (b.get("arch", ""), b.get("os", "")) in (("", ""), ("x86_64", "linux"))
        ]
        assert len(bindings) == 1 and bindings[0]["implHash"] == proof["implementation"], role
    print("passed", count, flush=True)
    pub = c.call("commit_workspace", req)
    assert pub["imports"] == {k + ":native_package": v for k, v in imports.items()}
    assert pub["version_hash"] == PUBLISHED[pkg]
    print(name, pub["version_hash"], flush=True)
    return pub


def observe(root, pkg, binary):
    name, count, _ = ENTRIES[pkg]
    cases = [
        r["predicate"]["process"]
        for r in json.loads((io.ROOT / "draft/examples" / name / "contract_rules.json").read_bytes())
        if r["kind"] == "process_case"
    ]
    assert len(cases) == count
    with open("/dev/full", "wb") as full:
        for case in cases:
            sink = case["stdoutSink"]
            assert sink in ("capture", "full")
            result = subprocess.run(
                [binary, *map(bytes.fromhex, case.get("args", []))],
                input=bytes.fromhex(case["stdin"]),
                stdout=full if sink == "full" else subprocess.PIPE,
                stderr=subprocess.PIPE,
                timeout=10,
            )
            assert result.stderr == bytes.fromhex(case["stderr"]["hexBytes"]), (case["id"], result)
            if sink == "capture":
                assert result.stdout == bytes.fromhex(case["stdout"]["hexBytes"]), (case["id"], result)
            expected = case["exit"]
            assert result.returncode > 0 if expected.get("nonzero") else result.returncode == expected["code"], (
                case["id"],
                result,
            )
    if pkg == "calculator_ops":
        observer = root / "deny.so"
        fixture = io.ROOT / "draft/build/server/tests/fixtures/bootstrap_launcher_reservation_fault.rs"
        subprocess.run(
            ["rustc", "--edition=2021", "--crate-type=cdylib", fixture, "-o", observer], check=True, timeout=30
        )
        record = b" " * 4096 + b"1 + 2\n"
        ok = subprocess.run([binary], input=record, capture_output=True, timeout=10)
        assert (ok.returncode, ok.stdout, ok.stderr) == (0, b"3\n", b""), ok
        failed = subprocess.run(
            [binary],
            input=record,
            env=dict(os.environ, LD_PRELOAD=str(observer), LLMLANG_TEST_DENY_BYTES="8192"),
            capture_output=True,
            timeout=10,
        )
        assert (failed.returncode, failed.stdout, failed.stderr) == (
            1,
            b"",
            b"launcher reservation denied\n",
        ), failed
    print(name, count, "cold native process cases passed")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "catalog", "graph", "work"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--extend", type=Path)
    parser.add_argument("--helper", choices=ENTRIES)
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires Python assertions")
    server, catalog, graph, work = [getattr(args, k).resolve() for k in ("server", "catalog", "graph", "work")]
    if args.extend:
        extend(server, catalog, args.extend.resolve(), graph)
    for pkg in [args.helper] if args.helper else ENTRIES:
        root = work / pkg
        with session(server, root / "author") as c:
            restore(c, catalog, graph, pkg)
            pub = author(c, pkg)
        path = io.clean_git_package(root, pub)
        with session(server, root / "cold") as c:
            restore(c, catalog, graph, pkg)
            restored = c.call("import_package", dict(path=str(path)))
            assert restored["version_hash"] == pub["version_hash"] and restored["imports"] == pub["imports"]
            artifact = io.build(c, pub, False)["artifact"]
            print("cold", pkg, artifact, flush=True)
            observe(root, pkg, artifact)


if __name__ == "__main__":
    main()
