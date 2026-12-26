"""Exercise the selected Linux numeric operations through isolated public MCP stores."""
import argparse
import json
from copy import deepcopy
from pathlib import Path

import current_linux_examples as app
import check_descriptor_consumers as descriptors
from verification_maintained_cache import session

io = app.io
ROLES = {"balance_ops": "status", "calculator_ops": "add"}


def check_roles(c):
    # Reproduce the complete reviewed role set from the actual publications.
    expected = json.loads((app.DRAFT / "src/server/numeric_roles.json").read_bytes())
    calls = {name for template in app.numeric.TEMPLATES.values() for name in template["calls"]}
    assert expected.keys() == calls and len(calls) == 26
    for package in ("stdlib", *ROLES):
        table = app.package_tables(c, package)
        for name in calls:
            if name.split(".")[0] != package:
                continue
            api, = (a for a in table["interfaces"].values() if a["name"] == name)
            row, = (b for b in table["bindings"].values() if b["interfaceHash"] == api["interfaceHash"])
            assert row["implHash"] == expected[name]
            function = table["functions"][expected[name]]
            assert function["functionSignatureHash"] == api["functionSignatureHash"]
            assert function["providedContractHash"] == api["publicContractHash"]
            assert (row["arch"], row["os"]) == (function["arch"], function["os"])


def observe(state, work):
    """Run the stored process and calculator reservation oracles on each O0 artifact."""
    for pkg, (name, _, _) in app.numeric.ENTRIES.items():
        artifact = state / "artifacts" / f"{name}-{app.VERSIONS[name]}-linux-x86_64"
        out = work / name
        out.mkdir(parents=True)
        app.numeric.observe(out, pkg, artifact)


def core(binary, root, store):
    root.mkdir(parents=True)
    graph = {}
    for name in app.VERSIONS:
        if name in (app.HELLO, app.raw.NAME):
            continue
        base = app.BASE if name in app.raw.BASE else app.PROGRAMS if name[0].isdigit() else app.PROVIDERS
        graph[name] = dict(app.selected(name), package_path=base / name)
    with session(binary, root / "state", store) as (c, _):
        app.restore(c, graph)
        check_roles(c)
        app.repin_core(c, graph)
        check_roles(c)
    replay(binary, root / "state", store, app.search.CORE_VERSION, root / "proofs.json")
    observe(root / "state", root / "observed")


def replay(binary, state, store, version, output, expected=None):
    with session(binary, state, store) as (c, _):
        check_roles(c)
        proofs = {}
        for pkg, (name, _, _) in app.numeric.ENTRIES.items():
            proof = app.check_entry(c, name, app.package_tables(c, name), version)
            proofs[pkg] = proof
            print(name, "restart", proof["query_hash"], flush=True)
        if expected is not None:
            assert proofs == expected
        output.write_text(json.dumps(proofs, sort_keys=True, indent=2) + "\n")


def search(binary, root, store):
    """Keep the larger descriptor provider and add the maintained iterator search."""
    root.mkdir(parents=True)
    with session(binary, root / "state", store) as (c, _):
        for name in ("builtin", "syscalls", "stdlib", *ROLES, *descriptors.NUMBERS):
            descriptors.checked(c, descriptors.publication(name))
        tables = {name: app.package_tables(c, name) for name in descriptors.NUMBERS}
        std = app.search.stage(c)
        assert std["version_hash"] == app.search.VERSION
        assert std["imports"] == descriptors.imports("stdlib")
        check_roles(c)
        proofs = {}
        for name, pkg in descriptors.NUMBERS.items():
            ws = c.call("open_workspace", dict(package_name=name))
            op = dict(op="put_import", type="native_package", library="stdlib", version=app.search.VERSION)
            ws = io.apply(c, ws, "position-iter", [op])
            proof = app.check_entry(c, name, tables[name], app.search.VERSION, ws)
            assert proof["stdlib"]["imports"] == std["imports"]
            expected = app.search.active.catalog.identity(
                ["llmlang-dependent-provider-inputs/v1", app.search.VERSION, std["imports"]]
            ).removeprefix("sha256:")
            for role, provider in proof["numeric"]["providers"].items():
                if role.startswith("stdlib."):
                    assert provider["binding"]["provider_inputs_hash"] == expected
            pub = c.call("commit_workspace", dict(io.scope(ws), run_process_cases=True))
            assert pub["version_hash"] == app.VERSIONS[name]
            assert pub["imports"] == app.selected(name)["imports"]
            built = io.build(c, pub, False)
            assert built["verification_status"] == "unchecked"
            # Both graphs use the same direct stdlib version. Only change its
            # transitive syscall selection in the expected native inputs.
            stale = deepcopy(built["build_inputs"])
            dep, = (d for d in stale["resolved_dependencies"] if d["library"] == "syscalls")
            assert dep["version_hash"] != app.raw.BASE["syscalls"]
            dep["version_hash"] = app.raw.BASE["syscalls"]
            app.search.active.catalog.refuse(c, pub, expected_build_inputs=stale)
            proofs[pkg] = proof
            print(name, "descriptor search", proof["query_hash"], flush=True)
    replay(binary, root / "state", store, app.search.VERSION, root / "proofs.json", proofs)
    observe(root / "state", root / "observed")


def provider(c, pkg, mode):
    role = ROLES[pkg]
    table = app.package_tables(c, pkg)
    api, = (a for a in table["interfaces"].values() if a["name"] == pkg + "." + role)
    old, = (b["implHash"] for b in table["bindings"].values() if b["interfaceHash"] == api["interfaceHash"])
    src, pins, _ = app.arithmetic.GROUPS[pkg]
    functions = json.loads((app.DRAFT / src / "functions.json").read_bytes())
    body = next(x["canonicalBody"] for x in functions if x["implHash"] == pins[role])
    sig = table["function_signatures"][api["functionSignatureHash"]]["functionSignatureContent"]
    rules = []
    for row in table["contract_rules"].values():
        if row["contractHash"] != api["publicContractHash"]:
            continue
        rule = dict(kind=row["kind"])
        if "predicate" in row:
            rule["predicate"] = row["predicate"]["expression"]
        if "errorLabel" in row:
            rule["error_label"] = row["errorLabel"]
        rules.append(rule)
    if mode == "wrong":
        rules.append(dict(kind="requires", predicate="left > 0" if role == "add" else "amount > 0"))
    elif mode == "equivalent":
        rules.append(dict(kind="ensures", predicate="result == result"))
    else:
        assert mode == "different-body"
        changed = body.replace("left + right", "right + left").replace("amount > source", "source < amount")
        assert changed != body
        body = changed
    ws = c.call("open_workspace", dict(package_name=pkg))
    ws = io.apply(c, ws, mode, [
        dict(io.PLAIN, id="rule", rules=rules),
        dict(op="put_function", id="next", signature=sig, canonical_body=body, provided_contract=io.local("rule")),
        dict(op="bind", interface=api["interfaceHash"], implementation=io.local("next"), expected_implementation=old),
    ])
    result = c.call("verify_workspace", io.scope(ws))["report"]
    if mode == "wrong":
        assert not result["ok"] and result["report"]["status"] == "REJECTED"
        failure = c.call("commit_workspace", io.scope(ws), succeeds=False)
        assert failure["code"] == "VerificationFailed"
        return
    assert result["ok"] and result["report"]["status"] == "VERIFIED", result
    pub = c.call("commit_workspace", io.scope(ws))
    assert pub["version_hash"] != app.VERSIONS[pkg]
    print(pkg, mode, pub["version_hash"], flush=True)
    return pub, ws["identities"], api


def exercise(c, pkg):
    name, count, signature = app.numeric.ENTRIES[pkg]
    table = app.package_tables(c, name)
    prior = app.check_entry(c, name, table, app.numeric.STD)
    template = app.numeric.TEMPLATES[pkg]
    ws = c.call("open_workspace", dict(package_name=name))
    for i, (old, new) in enumerate([("checked_mul", "checked_add"), ("iter_mut", "iter")]):
        body = template["canonicalBody"].replace(old, new)
        assert body != template["canonicalBody"]
        op = dict(op="put_function", id="mutant", signature=signature, canonical_body=body,
                  provided_contract=template["contract"], **io.TARGET)
        failure = io.apply(c, ws, f"operand{i}", [op], succeeds=False)
        assert failure["code"] in ("ValidationFailed", "InvalidArguments")
    provider(c, pkg, "wrong")
    pub, ids, api = provider(c, pkg, "equivalent")
    assert ids["rule"] != api["publicContractHash"]
    pin = dict(op="put_import", type="native_package", library=pkg, version=pub["version_hash"])
    ws = c.call("open_workspace", dict(package_name=name))
    stale = io.apply(c, ws, "old", [dict(pin, version=app.VERSIONS[pkg])], succeeds=False)
    assert stale["code"] == "MissingDependency"
    ws = io.apply(c, ws, "helper", [pin])
    proof = app.check_entry(c, name, table, app.numeric.STD, ws)
    assert prior["query_hash"] != proof["query_hash"]
    assert prior["native"]["query_hash"] != proof["native"]["query_hash"]
    selected = proof["numeric"]["providers"][pkg + "." + ROLES[pkg]]
    assert selected["implementation"] == ids["next"]
    assert selected["provided_contract_hash"] == ids["rule"]
    assert selected["binding"]["interface"]["required_contract_hash"] == api["publicContractHash"]
    assert selected["binding"]["provider_inputs_hash"] == app.search.active.catalog.identity(
        ["llmlang-dependent-provider-inputs/v1", pub["version_hash"], pub["imports"]]
    ).removeprefix("sha256:")
    assert selected["scalar_refinement"]["implementation_proof"]["backend"] == "Boogie"
    new = c.call("commit_workspace", dict(io.scope(ws), run_process_cases=True))
    assert new["version_hash"] == app.VERSIONS[name] and new["imports"][pkg + ":native_package"] == pin["version"]
    built = io.build(c, new, False)
    assert built["verification_status"] == "unchecked"
    print(name, count, proof["query_hash"], selected["scalar_refinement"]["implementation_proof"]["query_hash"], flush=True)
    return proof


def run(binary, root, store):
    root.mkdir(parents=True)
    state = root / "state"
    proofs = {}
    with session(binary, state, store) as (c, _):
        for name in ("builtin", "syscalls", "stdlib", *ROLES, *descriptors.NUMBERS):
            descriptors.checked(c, descriptors.publication(name))
        check_roles(c)
        for pkg in ROLES:
            proofs[pkg] = exercise(c, pkg)
    observe(state, root / "observed")
    with session(binary, state, store) as (c, _):
        for pkg, proof in proofs.items():
            name = app.numeric.ENTRIES[pkg][0]
            assert app.check_entry(c, name, app.package_tables(c, name), app.numeric.STD) == proof
            pub, _, _ = provider(c, pkg, "different-body")
            ws = c.call("open_workspace", dict(package_name=name))
            pin = dict(op="put_import", type="native_package", library=pkg, version=pub["version_hash"])
            error = io.apply(c, ws, "wrong-body", [pin], succeeds=False)
            assert error["code"] == "ValidationFailed" and "unreviewed numeric provider" in error["message"], error
            assert c.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})["revision"] == ws["revision"]
    (root / "proofs.json").write_text(json.dumps(proofs, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("store", choices=("file", "sqlite"))
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--core", action="store_true")
    group.add_argument("--search", action="store_true")
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    target = core if args.core else search if args.search else run
    target(args.binary.resolve(), args.work.resolve(), args.store)
