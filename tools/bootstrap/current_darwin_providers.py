"""Publish and restore Darwin metadata without building or executing Darwin code."""

import argparse
import re
from collections import Counter
from pathlib import Path

import regenerate_size_roster as roster
import darwin_file_local
from current_core_providers import CORE, REPORT as CORE_REPORT, SOURCES, VERSIONS, io, read, save, package_tables, catalog
from unified_cycle_e2e import publish, verify
from unified_size_spelling_e2e import digest
from bootstrap_current_unified_boundary_e2e import archived_function_rows, check_source_identities

ROOT = CORE.parent / "darwin"
OLD = roster.DRAFT / "packages/darwin_io"
TARGET = dict(arch="aarch64", os="macos")
SLOT = dict(library="System", type="shared_library_only")


def contract(pin, rows):
    rules = []
    for r in rows:
        if r["contractHash"] != pin:
            continue
        predicate = r.get("predicate", {})
        rule = dict(kind=r["kind"])
        if "foreignAbi" in predicate:
            keys = {"pointerOnly": "pointer_only", "variadicAfter": "variadic_after"}
            rule["predicate"] = {keys[k]: v for k, v in predicate["foreignAbi"].items()}
        elif predicate:
            rule["predicate"] = predicate["expression"]
        if "errorLabel" in r:
            rule["error_label"] = r["errorLabel"]
        rules.append(rule)
    return dict(op="put_contract", id="c" + pin[:16], rules=rules)


def declarations(client):
    roster.check_evidence(OLD, roster.EVIDENCE)
    signatures = {s["functionSignatureHash"]: s["functionSignatureContent"]
                  for s in read(OLD / "function_signatures.json")}
    functions = {f["implHash"]: f for f in read(OLD / "functions.json")}
    interfaces = {i["interfaceHash"]: i for i in read(OLD / "interfaces.json")}
    ops = [dict(op="put_import", **SLOT)]
    for c in read(OLD / "contracts.json"):
        ops.append(contract(c["contractHash"], read(OLD / "contract_rules.json")))
    for b in read(OLD / "bindings.json"):
        f = functions[b["implHash"]]
        assert all(row[k] == v for row in (b, f) for k, v in TARGET.items())
        api = interfaces[b["interfaceHash"]]
        foreign = f["canonicalBody"]["foreign"]
        assert foreign["importHash"] == roster.SYSTEM
        fn, interface, link = io.public_function("darwin_io", api["name"].split(".")[1],
            signatures[f["functionSignatureHash"]], {"foreign": dict(**SLOT, symbol=foreign["symbol"], callingConvention="C")})
        fn["provided_contract"] = io.local("c" + f["providedContractHash"][:16])
        interface["public_contract"] = io.local("c" + api["publicContractHash"][:16])
        ops.extend([fn | TARGET, interface, link | TARGET])
    staged = io.apply(client, io.create(client, "darwin_io"), "system", ops)
    proof = verify(client, staged)["report"]["report"]
    pub = publish(client, staged)
    assert proof["status"] == "NO_OBLIGATIONS"
    assert pub["version_hash"] == roster.DECLARATIONS and pub["imports"] == roster.SHARED
    assert len(roster.declarations(client, Path(pub["package_path"]))) == 10
    return pub


def portable_ops(core):
    ops, contracts, selected = [], set(), set()
    for b in core["bindings"].values():
        if b["arch"] or b["os"]:
            continue
        src = core["functions"][b["implHash"]]
        api = core["interfaces"][b["interfaceHash"]]
        name = api["name"].split(".")[1]
        selected.add(b["implHash"])
        signature = core["function_signatures"][src["functionSignatureHash"]]["functionSignatureContent"]
        fn, interface, link = io.public_function("stdlib", name, signature, src["canonicalBody"])
        for obj, key, pin in [(fn, "provided_contract", src["providedContractHash"]),
                              (interface, "public_contract", api["publicContractHash"])]:
            obj[key] = io.local("c" + pin[:16])
            contracts.add(pin)
        ops.extend([fn, interface, link])
    assert len(selected) == 21
    return [contract(pin, core["contract_rules"].values()) for pin in sorted(contracts)] + ops


def io_shapes():
    types = []
    old = roster.DRAFT / "packages/stdlib"
    for c in read(old / "constants.json"):
        types.append(dict(op="put_enum", id=c["name"].split(".")[1], name=c["name"], copy_policy="copyable",
                          variants=[{"payload": [], **v} for v in c["canonicalDeclaration"]["enumeration"]["variants"]]))
    for r in read(old / "structures.json"):
        decl = r["canonicalDeclaration"]
        if decl["name"] == "stdlib.DecimalDigits" or decl.get("resource", {}).get("profile") == "linux_file_descriptor":
            continue
        def field(f):
            kind = f["kind"]
            return dict(name=f["name"], type=kind["scalar"] if "scalar" in kind else
                        dict(constant_hash=kind["constantHash"]))
        op = dict(op="put_structure", name=decl["name"], id=decl["name"].split(".")[1],
                  parents=[], copy_policy=decl["copyPolicy"], fields=list(map(field, decl["fields"])))
        if "resource" in decl:
            op.update(resource=decl["resource"], cleanup=decl["cleanup"])
        types.append(op)
    return types


ABI = dict(abi="macos-aarch64-c", version=1)


def layouts(tables):
    # Independent descriptor vectors. FileAccess, IoError and creation mode
    # have a U32 discriminant, and transferred is U64.
    vectors = {
        "stdlib.File": ([0, 4], 8, 4, [], 0),
        "stdlib.OpenOptions": ([0, 4, 8, 9], 12, 4, [], 2),
        "stdlib.TransferError": ([0, 8], 16, 8, [dict(offset=4, size=4)], 0),
    }
    assert len(tables["structure_layouts"]) == len(tables["structure_types"]) == len(vectors)
    result = {}
    for pin, row in tables["structures"].items():
        name = row["canonicalDeclaration"]["name"]
        offsets, size, alignment, padding, trailing = vectors[name]
        geometry = dict(field_offsets=offsets, size=size, alignment=alignment, internal_padding=padding,
                        trailing_padding=trailing, array_stride=size)
        layout = digest("llmlang-structure-layout/v2", [pin, ABI, geometry])
        nominal = digest("llmlang-structure-type/v3", [layout])
        descriptor = dict(fieldOffsets=list(map(str, offsets)), size=str(size), alignment=str(alignment),
                          arrayStride=str(size), trailingPadding=str(trailing))
        if padding:
            descriptor["internalPadding"] = [dict(offset="4", size="4")]
        assert tables["structure_layouts"][layout] == dict(layoutHash=layout, structImplHash=pin,
            targetAbiProfile=dict(ABI, version="1"), layoutDescriptor=descriptor)
        assert tables["structure_types"][nominal] == dict(typeHash=nominal, layoutHash=layout)
        result[name] = dict(layout=layout, type=nominal, geometry=geometry)
    return result


def probe(client, requests):
    ws = client.call("open_workspace", {"package_name": "stdlib"})
    tables = package_tables(client, "stdlib")
    provider = package_tables(client, "darwin_io")
    manifest = client.call("inspect_spg", dict(package_name="stdlib", mode="raw"))["manifest"]
    bindings = {r["interfaceHash"]: r["implHash"] for r in provider["bindings"].values()}
    geometry = layouts(tables)
    current = {v["canonicalDeclaration"]["name"]: k for k, v in tables["structures"].items()}
    old = roster.DRAFT / "packages/stdlib"
    alias = {v["structImplHash"]: current[v["canonicalDeclaration"]["name"]] for v in read(old / "structures.json")
             if v["canonicalDeclaration"]["name"] in current
             and v["canonicalDeclaration"].get("resource", {}).get("profile") != "linux_file_descriptor"}
    file = current["stdlib.File"]
    for key, abi, message in [
            ("version", dict(ABI, version=2), "unsupported exact layout target ABI profile"),
            ("linux", io.LINUX_ABI, "resource profile does not match exact layout target ABI")]:
        ops = io.record_layout(file)
        ops[0]["target_abi_profile"] = abi
        error = io.apply(client, ws, key, ops, succeeds=False)
        assert error["message"] == message, error
    selection = dict(op="bind_structure_type", name="stdlib.File", target_abi_profile=ABI,
                     chosen_type=layouts(tables)["stdlib.File"]["type"], expected_type=None)
    error = io.apply(client, ws, "cleanup", [selection], succeeds=False)
    assert error["message"] == "File structure selection requires its exact Linux descriptor layout", error
    ops = [dict(op="put_import", library="darwin_io", type="native_package", version=roster.DECLARATIONS)]
    ops += [contract(k, provider["contract_rules"].values()) for k in provider["contracts"]]
    for api in provider["interfaces"].values():
        sig = provider["function_signatures"][api["functionSignatureHash"]]["functionSignatureContent"]
        ops.append(dict(op="put_interface", id="d" + api["interfaceHash"][:16], name=api["name"],
                        signature=sig, public_contract=io.local("c" + api["publicContractHash"][:16])))
    ops.append(dict(op="put_contract", id="prefix", rules=[dict(kind="ensures", predicate="read_writes_prefix(dst)")]))
    stale = dict(ops[0], version="0" * 64)
    wrong = io.apply(client, ws, "stale-darwin", [stale], succeeds=False)
    failure, = wrong["verification"]["dependency_upgrade"]["failures"]
    assert wrong["code"] == "MissingDependency" and failure["active_version"] == roster.DECLARATIONS
    assert failure["active_imports"] == roster.SHARED and failure["candidate_version"] == stale["version"]
    staged = io.apply(client, ws, "darwin-providers", ops)
    assert staged["identities"]["prefix"] == next(f["providedContractHash"] for f in
        read(old / "functions.json") if f["os"] == "macos" and f["providedContractHash"].startswith("e32822e5"))
    functions = {v["implHash"]: v for v in read(old / "functions.json")}
    signatures = {v["functionSignatureHash"]: v["functionSignatureContent"] for v in read(old / "function_signatures.json")}
    interfaces = {v["interfaceHash"]: v for v in read(old / "interfaces.json")}
    refused = {}
    for b in read(old / "bindings.json"):
        if b["os"] != "macos":
            continue
        f = functions[b["implHash"]]
        assert all(row[k] == v for row in (b, f) for k, v in TARGET.items())
        api = interfaces[b["interfaceHash"]]
        name = api["name"].split(".")[-1]
        signature, body = signatures[f["functionSignatureHash"]], f["canonicalBody"]
        for before, after in alias.items():
            signature, body = signature.replace(before, after), body.replace(before, after)
        fn, interface, link = io.public_function("stdlib", name, signature, body.replace("Usize", "USize"))
        interface["name"] = api["name"]
        fn["provided_contract"] = interface["public_contract"] = f["providedContractHash"]
        assert f["providedContractHash"] == api["publicContractHash"]
        refused[name] = io.apply(client, staged, "probe-" + name, [fn | TARGET, interface, link | TARGET], succeeds=False)
        row = refused[name]
        assert row["code"] == "InvalidArguments", row
        evidence = row.pop("verification")["darwin_file"]
        assert evidence["status"] == "REQUIRES_PROOF"
        request = evidence["request"]
        requests[name] = request
        assert evidence["source_digest"] == catalog.fingerprint(["llmlang-darwin-file-source/v1",
            manifest["language_version"], manifest["language_component_registry_digest"], request])
        assert request["operation"] == name and request["contract"] == f["providedContractHash"]
        assert request["profile"] == ABI and request["requirements"]
        assert "".join(request["named"].split()) == "".join(fn["canonical_body"].split())
        calls = request["providers"]
        assert {c["qualified_interface"] for c in calls} == {
            "darwin_io." + role for role in re.findall(r"darwin_io\s*::\s*(\w+)", body)}
        assert request["import"] == (dict(library="darwin_io", type="native_package", version=roster.DECLARATIONS)
                                     if calls else None)
        pins = {}
        for ref in calls:
            key = ref["required_interface_hash"]
            retained = provider["interfaces"][key]
            assert ref["package_slot"] == "darwin_io" and ref["qualified_interface"] == retained["name"]
            assert ref["required_contract_hash"] == retained["publicContractHash"]
            assert ref["function_signature_hash"] == retained["functionSignatureHash"]
            pins[retained["name"]] = bindings[key]
        records = ["stdlib.File"]
        if name == "open":
            records.append("stdlib.OpenOptions")
        if name in ("read_exact", "write_all"):
            records.append("stdlib.TransferError")
        assert request["records"] == [dict(record=current[n], layout=geometry[n]["layout"],
                                            type=geometry[n]["type"]) for n in records]
        row.update(labeled=b["implHash"], providers=pins, source_digest=evidence["source_digest"],
                   status=evidence["status"], requirements=request["requirements"])
        changed = fn["canonical_body"].replace("{", "{ return; ", 1)
        rejected = io.apply(client, staged, "mutate-" + name, [dict(fn | TARGET, canonical_body=changed)], succeeds=False)
        assert rejected == dict(code="ValidationFailed", message="changed Darwin File operation body"), rejected
        if name == "dispose":
            fresh = client.call("open_workspace", dict(package_name="stdlib"))
            missing = io.apply(client, fresh, "missing-provider", [fn | TARGET], succeeds=False)
            assert "exact darwin_io version pin" in missing["message"], missing
            # Replacing close_descriptor by the empty contract changes the
            # required interface even though the C prototype still matches.
            weaker = [dict(op, public_contract=io.local("c" + f["providedContractHash"][:16]))
                      if op.get("name") == "darwin_io.close" else op for op in ops]
            weakened = io.apply(client, fresh, "weaker-provider", [*weaker, fn | TARGET], succeeds=False)
            assert weakened["message"] == "Darwin File provider signature or effect contract differs", weakened
        if name == "read":
            plain = next(k for k in tables["contracts"] if k.startswith("64c40369"))
            rejected = io.apply(client, staged, "drop-prefix", [dict(fn | TARGET, provided_contract=plain)], succeeds=False)
            assert rejected["message"] == "Darwin File operation has a different provided contract", rejected
    assert package_tables(client, "stdlib") == tables
    assert len(refused) == 11
    return dict(selection=error, stale=wrong, candidates=refused)


STD = "6831691c6ed2f47d0d2e9b5b39b488f43ab0ef19b7e435f14dd7960050e54d41"
REPORT = CORE_REPORT.with_name("darwin_publication.json")
PACKAGES = {"darwin_io": (roster.DECLARATIONS, roster.SHARED), "stdlib": (STD, {})}


def regenerate(server, work, store):
    # Keep the Linux graph in its own daemon. Copy only unscoped named functions.
    with io.session(server, work / "core") as client:
        for name in ("builtin", "syscalls", "stdlib"):
            assert io.archive_files(SOURCES[name]) == read(CORE_REPORT)[name]["files"]
            pub = client.call("import_package", dict(path=str(SOURCES[name])))
            assert pub["version_hash"] == VERSIONS[name]
        core = package_tables(client, "stdlib")
    with io.session(server, work / "author", store) as client:
        provider = declarations(client)
        staged = io.apply(client, io.create(client, "stdlib"), "portable", portable_ops(core))
        shapes = io_shapes()
        staged = io.apply(client, staged, "enums", shapes[:5])
        staged = io.apply(client, staged, "structures", shapes[5:])
        records = staged["identities"]
        for name in ("File", "OpenOptions", "TransferError"):
            ops = io.record_layout(records[name])
            ops[0]["target_abi_profile"] = ABI
            staged = io.apply(client, staged, "layout-" + name, ops)
        assert verify(client, staged)["report"]["report"]["status"] == "VERIFIED"
        pub = publish(client, staged)
        assert pub["version_hash"] == STD and pub["imports"] == {}
        for item in (provider, pub):
            assert catalog.semantics(Path(item["package_path"])) == catalog.semantics(ROOT / item["package_name"])


def replay(server, work, store):
    result = {}
    with io.session(server, work / store) as client:
        assert client.call("inspect_spg", {})["packages"] == []
        for name, (version, imports) in PACKAGES.items():
            path = io.clean_git_package(work / store / ("git-" + name),
                                        dict(package_name=name, package_path=ROOT / name))
            pub = client.call("import_package", dict(path=str(path)))
            assert pub["version_hash"] == version and pub["imports"] == imports
            raw = client.call("inspect_spg", dict(package_name=name, mode="raw"))
            tables = raw["tables"]
            check_source_identities(tables, raw["manifest"], archived_function_rows(path))
            ws = client.call("open_workspace", dict(package_name=name))
            proof = verify(client, ws)["report"]["report"]
            runs = tables["verification_runs"].values()
            item = dict(version=version, imports=imports, files=io.archive_files(path),
                        verification=proof["status"], runs=Counter(r["status"] for r in runs),
                        obligations=Counter(o["kind"] for o in tables["verification_obligations"].values()),
                        proofs={k: catalog.fingerprint(v) for k, v in proof.items() if v and
                                (k.endswith("_checks") or k in ("checks", "no_behavioral_obligations"))})
            result[name] = item
            if name == "darwin_io":
                assert proof["status"] == "NO_OBLIGATIONS" and not runs and not item["obligations"]
                item["declarations"] = roster.declarations(client, path)
                assert sorted(tables["contract_rules"].values(), key=lambda r: r["ruleHash"]) == sorted(
                    read(OLD / "contract_rules.json"), key=lambda r: r["ruleHash"])
                continue
            core = read(CORE_REPORT)["stdlib"]["functions"]
            selected = {pin for pin, r in core.items() if r["scope"] == ["", ""]}
            assert len(selected) == 21 and tables["functions"].keys() == selected
            assert all(b["versionHash"] == STD and not b["arch"] and not b["os"] for b in tables["bindings"].values())
            assert not tables["structure_bindings"]
            item["layouts"] = layouts(tables)
            item["profile"] = ABI
            item["structures"] = {v["canonicalDeclaration"]["name"]: k for k, v in tables["structures"].items()}
            assert len(item["structures"]) == 3 and len(tables["constants"]) == 5
            assert proof["status"] == "VERIFIED" and all(r["status"] == "VERIFIED" for r in runs)
            assert {r["obligationHash"] for r in runs} == tables["verification_obligations"].keys()
            built = io.build(client, dict(pub, package_name=name), False)
            inputs = built["build_inputs"]
            assert not inputs["resolved_dependencies"] and not inputs["imports"] and not inputs["native_resolutions"]
            assert {b["impl_hash"] for b in inputs["bindings"]} == selected
            item["linux"] = dict(inputs=catalog.fingerprint(inputs), status=built["verification_status"])
        requests = {}
        result["refusals"] = probe(client, requests)
        # Run after the portable build, without adding a production dependency.
        result["local_lemmas"] = darwin_file_local.exercise(
            server, client, work / store, store, requests, result["refusals"]["candidates"])
    print(store, result["stdlib"]["obligations"], result["stdlib"]["runs"], flush=True)
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("--regenerate", action="store_true")
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires Python assertions")
    server = args.server.resolve(strict=True)
    work = args.work.resolve()
    work.mkdir()
    roster.check_evidence(OLD, roster.EVIDENCE)
    for group, field, value in (("abi_proofs", "abi", "linux-x86_64-sysv"),
                                ("system_linkages", "linkage", "static")):
        stale = read(roster.EVIDENCE)
        stale[group][0][field] = value
        path = work / (group + ".json")
        roster.save(path, stale)
        try:
            roster.check_evidence(OLD, path)
        except AssertionError:
            continue
        raise AssertionError("accepted stale Darwin evidence")
    if args.regenerate:
        for backend in ("file", "sqlite"):
            regenerate(server, work / ("regenerate-" + backend), backend)
    receipt = replay(server, work, "file")
    save(work / "receipt.json", receipt)
    assert receipt == replay(server, work, "sqlite")
    assert receipt == read(REPORT)
