"""Compare the selected named wire projections with ordinary MCP dependency inspection."""

import argparse
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import re
from tempfile import TemporaryDirectory

from bootstrap_current_unified_boundary_e2e import archived_function_rows, check_source_identities
from mcp_e2e import TestSession, connect_http
from mcp_test_daemon import daemon
from named_catalog_inventory import DRAFT, REPORT, fields, independent_decoder, table
from named_cross_codec import EXPECTED as CROSS, encode, expected_rows
from unified_profile_named_e2e import inventory
from unified_stdlib_byte_sequence_e2e import clean_git_package

SELECTIONS = json.loads(REPORT.read_bytes())["selections"]
SELECTED = {path: item for path, item in SELECTIONS.items() if item["group"] != "labeled"}
PROVIDERS = {item["version"]: path for path, item in SELECTED.items()}


def groups():
    families = {name: [p.relative_to(DRAFT).as_posix() for p, _ in items.values()]
                for name, items in inventory().items()}
    seen = {path for family in families.values() for path in family}
    families["bootstrap"] = []
    for path in sorted(SELECTED.keys() - seen):
        if path.endswith(("bootstrap_scalar_stdio", "bootstrap_spg_framing")):
            families[Path(path).name] = [path]
        else:
            families["bootstrap"].append(path)
    assert len(SELECTED) == len(PROVIDERS) == sum(map(len, families.values())) == 29
    return families


def capture(binary, directory, group, paths, store):
    work = directory / group / store
    state = work / "state"
    work.mkdir(parents=True)
    with daemon(binary, "--state-store", store, "--state-dir", state, shutdown_timeout=180) as (url, token), \
            connect_http(url, token=token, timeout=1200) as connection:
        client = TestSession(connection, state)
        assert not client.call("inspect_spg", {})["packages"]
        restored = {}

        def load(path):
            item = SELECTED[path]
            name = Path(path).name
            if name in restored:
                assert restored[name] == item["version"]
                return
            for slot, pin in item["imports"].items():
                if pin is not None:
                    assert Path(PROVIDERS[pin]).name + ":native_package" == slot
                    load(PROVIDERS[pin])
            root = clean_git_package(work / name, dict(package_name=name, package_path=DRAFT / path))
            assert sha256((root / "functions.dump").read_bytes()).hexdigest() == item["functions_dump"]
            if name == "bootstrap_scalar_stdio":
                pub = reauthor_stdio(client, root)
            else:
                pub = client.call("import_package", dict(path=str(root)))
            assert (pub["version_hash"], pub["imports"]) == (item["version"], item["imports"])
            restored[name] = pub["version_hash"]
            if path not in paths:
                return
            raw = client.call("inspect_spg", dict(package_name=name, mode="raw", include_record_graph=True))
            assert raw["version_hash"] == item["version"] and raw["imports"] == item["imports"]
            check_source_identities(raw["tables"], raw["manifest"], archived_function_rows(root))
            (work / (name + ".json")).write_text(json.dumps(raw, separators=(",", ":")))
            if name == "completion_work":
                controls(client, raw)
            print(store, path, len(raw["record_graph"]["edges"]), raw.get("record_graph_error", ""), flush=True)

        for path in paths:
            load(path)


def restore(binary, directory):
    with ThreadPoolExecutor(max_workers=4) as pool:
        jobs = [pool.submit(capture, binary, directory, group, paths, store)
                for group, paths in groups().items() for store in ("file", "sqlite")]
        for job in jobs:
            job.result()


def nodes(value, path=()):
    if isinstance(value, dict):
        yield path, value
        for field, child in sorted(value.items()):
            yield from nodes(child, path + (field,))
    elif isinstance(value, list):
        for i, child in enumerate(value):
            yield from nodes(child, path + (i,))


def digest(value):
    return sha256(encode(value)).hexdigest()


def selected(raw):
    return raw["tables"]["versions"][raw["version_hash"]]["selectedManifest"]


def members(raw):
    version = raw["version_hash"]
    selection = selected(raw)
    for field, table in (("implementations", "functions"), ("interfaces", "interfaces"),
                         ("structures", "structures"), ("constants", "constants")):
        for key in selection[field]:
            yield table, key
    for request in selection["contract_requests"]:
        yield "contracts", request["contract_hash"]
    for binding in selection["bindings"]:
        key = ":".join([version, binding["interface_hash"], binding["arch"], binding["os"]])
        assert raw["tables"]["bindings"][key]["implHash"] == binding["impl_hash"]
        yield "bindings", key
    for item in selection["imports"]:
        yield "imports", item["library"] + ":" + item["type"]
    for item in selection["structure_bindings"]:
        target = item["target_abi_profile"]
        yield "structure_bindings", f'{version}:{item["structure_name"]}:{target["abi"]}:{target["version"]}'
        yield "structure_types", item["type_hash"]
    assert not selection["static_variables"] and not selection["exports"]


def inspect_body(row, raw, providers, counts, sites, direct, packages, cold):
    tables = raw["tables"]
    pin = row["implHash"]
    ast = row["semanticBody"]
    edges = {("Signature", "function_signatures", row["functionSignatureHash"]),
             ("ProvidedContract", "contracts", row["providedContractHash"])}
    if "foreign" in ast:
        f = ast["foreign"]
        edges.add(("Import", "imports", f['library'] + ":" + f['type']))
        counts["foreign"] += 1
    body = ast.get("body", {})
    if "process_contract" in body:
        assert body["process_contract"] == row["providedContractHash"]
    if body.get("kind") in ("ordinary_run_frame", "scoped_file_buffer", "ordinary_compiler_launcher"):
        version = raw["imports"]["stdlib:native_package"]
        imports = providers[version]["imports"]
        inputs = digest(["llmlang-dependent-provider-inputs/v1", version, imports])
        if "provider_inputs" in body:
            assert (body["provider_version"], body["provider_inputs"]) == (version, inputs)
        elif "stdlib" in body:
            assert body["stdlib"] == dict(version_hash=version, provider_inputs_hash=inputs)
        else:
            assert body["bootstrap_source_token_profile"]["providers"] == {
                "builtin": imports["builtin:native_package"], "stdlib": version}
        counts["explicit_provider_context"] += 1
    # Classify exact nominal tokens by membership in independently selected
    # tables, without duplicating production's per-operation field paths.
    tokens = set()
    for _, obj in nodes(ast):
        for field, child in obj.items():
            for token in child if isinstance(child, list) else [child]:
                if isinstance(token, str):
                    if re.fullmatch("[a-f0-9]{64}", token):
                        tokens.add(token)
                    if field in ("parameters", "result", "ty"):
                        tokens.update(re.findall(r"Record_([a-f0-9]{64})", token))
    for table, relation in (("structures", "Structure"), ("constants", "Constant"),
                            ("structure_types", "StructureType")):
        for key in tables[table]:
            if key in tokens:
                edges.add((relation, table, key))
    local, imported = {}, {}
    for path, node in nodes(ast):
        if set(node) == {"impl_hash", "required_contract_hash"}:
            owner = ast
            for step in path[:-1]:
                owner = owner[step]
            callee, required = node["impl_hash"], node["required_contract_hash"]
            direct.add((pin, callee, required))
            edges.update([("Callee", "functions", callee), ("RequiredContract", "contracts", required)])
            local[callee] = required
            counts[owner["kind"]] += 1
            sites.append((pin, path, node, digest(owner)))
        if "package_slot" in node:
            owner = ast
            for step in path[:-1]:
                owner = owner[step]
            slot = node["package_slot"] + ":native_package"
            version = raw["imports"][slot]
            provider = providers[version]
            interface = node["required_interface_hash"]
            required = node["required_contract_hash"]
            signature = node["function_signature_hash"]
            name = node["qualified_interface"]
            prototype = dict(name=name, interfaceHash=interface, publicContractHash=required,
                             functionSignatureHash=signature)
            assert tables["interfaces"][interface] == provider["tables"]["interfaces"][interface] == prototype
            bindings = [b for b in selected(provider)["bindings"] if b["interface_hash"] == interface]
            assert bindings and interface in selected(provider)["interfaces"]
            for binding in bindings:
                target = provider["tables"]["functions"][binding["impl_hash"]]
                assert binding["impl_hash"] in selected(provider)["implementations"]
                assert target["functionSignatureHash"] == signature
                assert (target["arch"], target["os"]) == (binding["arch"], binding["os"])
            if "implementation" in owner:
                assert owner["implementation"] in {b["impl_hash"] for b in bindings}
                counts["provider_implementation"] += 1
            for binding in bindings:
                packages[pin, binding["impl_hash"], required] = name
            imported[name] = interface
            edges.update([("Import", "imports", slot), ("Interface", "interfaces", interface),
                          ("RequiredContract", "contracts", required),
                          ("Signature", "function_signatures", signature)])
            counts[owner["kind"]] += 1
            sites.append((pin, path, node, digest(owner), version, bindings))
        if node.get("kind") == "primitive_call":
            counts["primitive"] += 1
            sites.append((pin, path, node["reference"], digest(node)))
        assert node.get("kind") not in ("callback_call", "indirect_call")
    if body.get("kind") == "checked_stream_dispatch":
        used = set()
        for i, (start, _, op) in enumerate(body["steps"]):
            if isinstance(op, dict) and ("Direct" in op or "Import" in op):
                key, = op
                target = op[key]
                if key == "Direct":
                    used.add(target)
                binding = (local if key == "Direct" else imported)[target]
                assert 0 <= start <= i
                sites.append((pin, i, target, binding, digest(body["steps"][start:i+1])))
                counts["dispatch_" + key] += 1
        assert used == local.keys()
    if body.get("kind") == "hosted_execution":
        for path, node in nodes(body["statements"]):
            if node.get("kind") == "cold":
                name = node["operation"]
                interface, = [v for v in tables["interfaces"].values() if v["name"] == name]
                binding, = [v for v in selected(raw)["bindings"] if v["interface_hash"] == interface["interfaceHash"]]
                worker = tables["functions"][binding["impl_hash"]]
                assert (binding["arch"], binding["os"]) == ("x86_64", "linux")
                assert worker["functionSignatureHash"] == interface["functionSignatureHash"]
                assert worker["providedContractHash"] == interface["publicContractHash"]
                task = worker["semanticBody"]["body"]
                assert task["mode"] == "task" and len(task["parameters"]) == len(node["arguments"])
                sites.append((pin, path, interface, binding, digest(node)))
                cold.add((pin, binding["impl_hash"], interface["publicContractHash"]))
                counts["cold"] += 1
            elif node.get("kind") in ("call", "await"):
                sites.append((pin, path, imported[node["operation"]], digest(node)))
                counts["hosted_" + node["kind"]] += 1
    return edges


def proof_edges(raw):
    for item in raw["tables"]["verification_obligations"].values():
        if item["kind"] == "call_compatibility":
            yield item["callerImplHash"], item["calleeImplHash"], item["callerRequiredContractHash"]


def closure(raw, providers):
    # Inspection starts at every stored local caller, including unbound rows.
    calls = defaultdict(set)
    pending = [raw]
    seen = set()
    while pending:
        owner = pending.pop()
        if owner["version_hash"] in seen:
            continue
        seen.add(owner["version_hash"])
        pending.extend(providers[v] for v in owner["imports"].values() if v)
        for edge in proof_edges(owner):
            calls[edge[0]].add(edge)
    result = set()
    pending = list(raw["tables"]["functions"])
    while pending:
        for edge in calls.pop(pending.pop(), ()):
            result.add(edge)
            pending.append(edge[1])
    return result


def compare(raw, providers):
    version = raw["version_hash"]
    tables = raw["tables"]
    edges = defaultdict(set)
    for edge in raw["record_graph"]["edges"]:
        src, dst = edge["source"], edge["target"]
        if src["key"] not in tables[src["table"]]:
            continue
        if dst["key"] not in tables[dst["table"]]:
            assert src["table"] == "verification_obligations" and edge["relation"] == "Callee"
        edges[src["table"], src["key"]].add((edge["relation"], dst["table"], dst["key"]))
    assert edges["versions", version] == {("SelectedMember", *m) for m in members(raw)}
    counts = Counter()
    sites, direct, packages, cold = [], set(), {}, set()
    for pin, row in sorted(tables["functions"].items()):
        expected = inspect_body(row, raw, providers, counts, sites, direct, packages, cold)
        actual = edges["functions", pin]
        assert expected == actual, (raw["name"], pin, expected ^ actual)
    for key, row in tables["function_signatures"].items():
        text = row["functionSignatureContent"]
        expected = {(rel, table, k) for rel, table in [("Structure", "structures"), ("Constant", "constants")]
                    for k in tables[table] if k in text}
        assert expected == edges["function_signatures", key], (key, text)
    for key, row in tables["structure_types"].items():
        assert ("StructureLayout", "structure_layouts", row["layoutHash"]) in edges["structure_types", key]
    imported = set(packages)
    claims = set(proof_edges(raw))
    assert cold | direct <= claims
    assert claims <= direct | imported | cold, (raw["name"], claims - direct - imported - cold)
    inspected = {(c["caller"], c["callee"], c["required_contract_hash"]) for c in raw["call_graph"]["edges"]}
    assert inspected == closure(raw, providers)
    for key, row in tables["verification_obligations"].items():
        targets = {("Caller", "functions", row["callerImplHash"])}
        if row["kind"] == "public_refinement":
            targets.add(("PublicContract", "contracts", row["publicContractHash"]))
        if row["kind"] == "call_compatibility":
            targets.add(("Callee", "functions", row["calleeImplHash"]))
            targets.add(("RequiredContract", "contracts", row["callerRequiredContractHash"]))
        assert targets == edges["verification_obligations", key]
    for key, row in tables["verification_runs"].items():
        assert edges["verification_runs", key] == {("Obligation", "verification_obligations", row["obligationHash"])}
    unselected = sorted(tables["functions"].keys() - set(selected(raw)["implementations"]))
    return dict(version=version, unselected=unselected, rows=len(tables["functions"]),
                selected=len(selected(raw)["implementations"]),
                manifest=digest(selected(raw)), sites=digest(sites), counts=counts,
                declarations=len(tables["static_variables"]), layouts=len(tables["structure_types"]),
                obligation_kinds=Counter(r["kind"] for r in tables["verification_obligations"].values()),
                relations=Counter(r for (t, _), refs in edges.items() if t == "functions" for r, _, _ in refs),
                graph=digest(sorted((src, sorted(refs)) for src, refs in edges.items()
                                    if refs and src[0] != "verification_runs")),
                direct=len(direct), cold=len(cold), imported=len(imported), claims=len(claims), closure=len(inspected),
                without_claim=len(imported - claims),
                without_claim_by_name=Counter(packages[k] for k in imported - claims),
                obligations=digest(tables["verification_obligations"]),
                statuses=Counter(r["status"] for r in tables["verification_runs"].values()))


def stdio_contexts(raw):
    current = {r["callerImplHash"]: r for r in raw["tables"]["verification_obligations"].values()}
    changes = {}
    root = DRAFT / "packages/bootstrap_scalar_stdio"
    for wire in table(root, "verification_obligations", independent_decoder()):
        old, kind, caller, callee, contract, context = [
            f.decode() for f in fields(wire, (2, 3, 4, 5, 8, 9))]
        row = current.pop(caller)
        assert kind == row["kind"] == "call_compatibility"
        assert (callee, contract) == (row["calleeImplHash"], row["callerRequiredContractHash"])
        op = raw["tables"]["functions"][caller]["semanticBody"]["body"]["kind"]
        assert (old == row["obligationHash"]) == (context == row["verificationContextHash"])
        changes[op] = dict(caller=caller, callee=callee, required=contract, archived_context=context,
                           archived_obligation=old, fresh_context=row["verificationContextHash"],
                           fresh_obligation=row["obligationHash"])
    assert not current and len(changes) == 4
    return changes


def audit(directory, store):
    providers = {}
    for group, paths in groups().items():
        for path in paths:
            raw = json.loads((directory / group / store / (Path(path).name + ".json")).read_bytes())
            item = SELECTED[path]
            assert raw["version_hash"] == item["version"] and raw["imports"] == item["imports"]
            providers[item["version"]] = raw
    stream = sha256()
    for wire in expected_rows(dict(selections=SELECTIONS)):
        row = providers[SELECTED[wire["path"]]["version"]]["tables"]["functions"][wire["pin"]]
        assert row["canonicalBody"] == wire["source"]
        stream.update(encode(dict(wire, canonical=encode(row["semanticBody"]).decode())) + b"\n")
    assert stream.hexdigest() == json.loads(CROSS.read_bytes())["replay"], stream.hexdigest()
    roots = {PROVIDERS[v]: compare(raw, providers) for v, raw in providers.items()}
    assert sum(x["rows"] for x in roots.values()) == 440
    totals = {}
    for key in ("counts", "relations", "statuses", "without_claim_by_name", "obligation_kinds"):
        totals[key] = sum((item[key] for item in roots.values()), Counter())
    for key in ("rows", "selected", "declarations", "layouts", "direct", "cold",
                "imported", "claims", "closure", "without_claim"):
        totals[key] = sum(item[key] for item in roots.values())
    stdio = providers[SELECTED["packages/bootstrap_scalar_stdio"]["version"]]
    return dict(replay=stream.hexdigest(), selections=roots, totals=totals,
                stdio_contexts=stdio_contexts(stdio))


def reauthor_stdio(client, root):
    from bootstrap_current_stdio_preflight_e2e import NAMES, author_forwards
    refusal = client.call("import_package", dict(path=str(root)), succeeds=False)
    assert refusal["message"] == "call obligations disagree with the resolved source", refusal
    provider = client.call("inspect_spg", dict(package_name="stdlib", mode="raw"))
    sources = [row[-1] for row in archived_function_rows(root).values()]
    current = {name: next(text for text in sources if f":: {name} (" in text) for name in NAMES}
    publication = dict(version_hash=provider["version_hash"],
                       build_inputs={"O0": {"bindings": selected(provider)["bindings"]}})
    pub, _ = author_forwards(client, publication, provider["tables"], current)
    return pub


def controls(client, raw):
    from mcp_e2e import scope
    tables = raw["tables"]
    pin, = [k for k, v in tables["functions"].items() if 'call("' in v["canonicalBody"]]
    fn = tables["functions"][pin]
    body = fn["canonicalBody"]
    signature = tables["function_signatures"][fn["functionSignatureHash"]]["functionSignatureContent"]
    workspace = client.call("open_workspace", dict(package_name=raw["name"]))
    fake = "fe" * 32

    def stage(label, source, succeeds):
        op = dict(op="put_function", id="caller", signature=signature,
                  provided_contract=fn["providedContractHash"], canonical_body=source,
                  arch=fn["arch"], os=fn["os"])
        return client.call("apply_change_set", dict(**scope(workspace), idempotency_key=label,
                                                    operations=[op]), succeeds=succeeds)

    reference, = [v for _, v in nodes(fn["semanticBody"]) if "impl_hash" in v]
    for field, key in reference.items():
        error = stage(field, body.replace(key, fake), False)
        assert error["code"] == "ValidationFailed", error
    error = stage("indirect", body.replace("call(", "unknown_callback("), False)
    assert error["code"] == "ValidationFailed", error
    decoy = f'/* Record_{fake} call("{fake}", "{fake}") */'
    result = stage("comment", "{" + decoy + body[1:], True)
    assert result["identities"] == {"caller": pin}
    assert result["revision"] == workspace["revision"] + 1


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        directory = Path(tmp)
        restore(args.binary.resolve(), directory)
        summary = audit(directory, "file")
        assert summary == audit(directory, "sqlite")
        print(json.dumps(summary["totals"], sort_keys=True, indent=2))
        expected = DRAFT / "reports/implementation-074-named-dependencies.json"
        assert summary == json.loads(expected.read_bytes())


if __name__ == "__main__":
    main()
