"""Replay the wave 9 product by owner path, with isolated provider selections."""

import argparse
from tempfile import TemporaryDirectory
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from pathlib import Path

from mcp_e2e import TestSession, connect_http, scope
from mcp_test_daemon import daemon
from named_catalog_inventory import DRAFT, fields, independent_decoder, table
from named_dependencies import (SELECTED, SELECTIONS, expected_rows, archived_function_rows, check_source_identities,
                                clean_git_package, compare, digest, groups, nodes, proof_edges, selected)
from named_import_eligibility import TARGETS, caller_evidence, context, rules, verify_kind

WAVE = "592e70e697c42d737c25815aaab7ce29c4d7c653"


def inventory(draft):
    wave = json.loads((draft / "reports/implementation-073-075-integration-wave9.json").read_bytes())["unified"]
    prior = {k for k in SELECTED if not k.startswith("build/")}
    assert prior <= wave.keys() and sum(SELECTED[k]["rows"] for k in SELECTED.keys() - prior) == 23
    extra = wave.keys() - prior
    assert len(prior) == 25 and len(extra) == 12
    data = {}
    decode = independent_decoder()
    for path, item in wave.items():
        root = draft / path
        record, = table(root, "versions", decode)
        version = fields(record, (1, 2))[0].decode()
        imports = {}
        for raw in table(root, "imports", decode):
            if b"native_package" in raw:
                name, kind, pin = fields(raw, (1, 2, 3))
            else:
                name, kind = fields(raw, (1, 2))
                pin = None
            imports[name.decode() + ":" + kind.decode()] = pin.decode() if pin else None
        functions = sha256((root / "functions.dump").read_bytes()).hexdigest()
        if path in prior:
            old = SELECTED[path]
            assert (version, imports, functions) == (old["version"], old["imports"], old["functions_dump"]), path
        data[path] = dict(version=version, imports=imports, functions=functions, rows=item["rows"])
    assert sum(data[k]["rows"] for k in extra) == 117
    return data


def families(data):
    sets = {k: v for k, v in groups().items() if all(p in data for p in v)}
    for path in sorted(data.keys() - SELECTED.keys()):
        if "linux-descriptor-bootstrap" in path:
            group = "descriptor-bootstrap"
        elif "linux-descriptors" in path:
            group = "descriptor"
        else:
            group = "linux-syscall-examples"
        sets.setdefault(group, []).append(path)
    assert sorted(p for paths in sets.values() for p in paths) == sorted(data)
    return sets


def resolve(data, group, pin):
    options = [path for path, item in data.items() if item["version"] == pin]
    if len(options) > 1:
        options = [p for p in options if ("linux-descriptor" in p) == group.startswith("descriptor")]
    path, = options
    return path


def capture(binary, draft, directory, group, paths, data, store):
    work = directory / group / store
    work.mkdir(parents=True)
    state = work / "state"
    with daemon(binary, "--state-store", store, "--state-dir", state, shutdown_timeout=180) as (url, token), \
            connect_http(url, token=token, timeout=1800) as connection:
        client = TestSession(connection, state)
        restored = {}
        assert not client.call("inspect_spg", {})["packages"]

        def load(path):
            name = Path(path).name
            if name in restored:
                assert restored[name] == path
                return
            item = data[path]
            for pin in item["imports"].values():
                if pin:
                    load(resolve(data, group, pin))
            root = clean_git_package(work / name, dict(package_name=name, package_path=draft / path))
            result = client.call("import_package", dict(path=str(root)))
            assert (result["version_hash"], result["imports"]) == (item["version"], item["imports"])
            restored[name] = path
            if path not in paths:
                return
            raw = client.call("inspect_spg", dict(package_name=name, mode="raw", include_record_graph=True))
            assert (raw["version_hash"], raw["imports"]) == (item["version"], item["imports"])
            check_source_identities(raw["tables"], raw["manifest"], archived_function_rows(root))
            (work / (name + ".json")).write_text(json.dumps(raw, separators=(",", ":")))
            print(store, path, len(raw["tables"]["functions"]), flush=True)
            if group != "darwin" and name != "libm":
                ws = client.call("open_workspace", dict(package_name=name))
                report = client.call("verify_workspace", scope(ws))
                (work / (name + ".verify")).write_text(json.dumps(report, separators=(",", ":")))
                print(store, path, report["report"]["report"]["status"], flush=True)

        for path in paths:
            load(path)


def controls(binary, draft, directory, store):
    from mcp_e2e import local

    work = directory / "controls" / store
    work.mkdir(parents=True)
    state = work / "state"
    with daemon(binary, "--state-store", store, "--state-dir", state, shutdown_timeout=180) as (url, token), \
            connect_http(url, token=token, timeout=1800) as connection:
        c = TestSession(connection, state)
        base = draft / "packages/profiles/linux-syscall-examples"
        for name in ("syscall_example_ops", "child_frame", "stream_frame"):
            root = clean_git_package(work / name, dict(package_name=name, package_path=base / name))
            c.call("import_package", dict(path=str(root)))
            if name == "syscall_example_ops":
                continue
            ws = c.call("open_workspace", dict(package_name=name))
            raw = c.call("inspect_spg", dict(package_name=name, mode="raw"))
            t = raw["tables"]
            fn, = [f for f in t["functions"].values() if "syscall_example_ops::" in f["canonicalBody"]]
            binding, = [b for b in t["bindings"].values() if b["implHash"] == fn["implHash"]]
            text = fn["canonicalBody"]
            op = dict(op="put_function", id="modified", provided_contract=fn["providedContractHash"],
                      arch=fn["arch"], os=fn["os"],
                      signature=t["function_signatures"][fn["functionSignatureHash"]]["functionSignatureContent"])
            bad = dict(op, canonical_body=text.replace("syscall_example_ops::", "missing_provider::"))
            err = c.call("apply_change_set", dict(**scope(ws), operations=[bad],
                                                  idempotency_key="absent-" + name), succeeds=False)
            assert err["code"] == "ValidationFailed"
            op["canonical_body"] = text.replace("child, child, word", "child, child, 0").replace(
                "advance(start, 19, raw)", "advance(start, 19, 1)")
            assert op["canonical_body"] != text
            bind = dict(op="bind", implementation=local("modified"), interface=binding["interfaceHash"],
                        expected_implementation=fn["implHash"], arch=binding["arch"], os=binding["os"])
            edit = c.call("apply_change_set", dict(**scope(ws), operations=[op, bind], idempotency_key="wrong-" + name))
            result = c.call("verify_workspace", scope(edit))
            print(store, name, result["report"]["report"]["status"], result["dependency_upgrade"]["ok"], flush=True)
            assert not result["report"]["ok"] and result["dependency_upgrade"]["ok"]
            assert result["report"]["report"]["status"] in ("REJECTED", "UNKNOWN")
            assert c.call("commit_workspace", scope(edit), succeeds=False)["code"] == "VerificationFailed"


RUNTIME = "sha256:2a8236a3a2287c20cf48f0be3920038c8ccfcaf7cc20c2eda9f1fe253e2331f2"
ABORT = "sha256:fca03d6827807e57d507df1470a680f20b4a807322fcbba878a95ea4296a1885"
SYSCALL = "sha256:fab60e662e8842c534c61edd44d5b8f329dd67664ae46eef62f6950c27eeea4a"


def closure(data, roots, path, group):
    # The same version can occur in both the descriptor and stock catalog.
    # A version-indexed map is safe only after fixing the owner's graph.
    providers = {}

    def visit(p):
        raw = roots[p][0]
        version = data[p]["version"]
        assert raw["version_hash"] == version and raw["imports"] == data[p]["imports"]
        if version in providers:
            assert providers[version] is raw
            return
        providers[version] = raw
        for pin in raw["imports"].values():
            if pin:
                visit(resolve(data, group, pin))

    visit(path)
    return providers


def release(report, raw, caller, ref, version, callee):
    cleanup = report["file_cleanup"][caller]
    assert cleanup["required_release"] == ref
    assert cleanup["retained_import"]["version"] == version
    assert cleanup["ownership"]["consumes_before_callback"] is True
    provider = cleanup["provider"]
    assert provider["status"] == "CONDITIONAL"
    assert provider["caller_body_hash"] == raw["tables"]["functions"][caller]["bodyHash"]
    proof = provider["call_compatibility"]
    assert proof["status"] == "CHECKED_CONDITIONAL"
    claim = raw["tables"]["verification_obligations"][proof["obligation_hash"]]
    assert claim["verificationContextHash"] == proof["row"]["verification_context_hash"]
    assert (claim["callerImplHash"], claim["calleeImplHash"], claim["callerRequiredContractHash"]) == (
        caller, callee, ref["required_contract_hash"])
    return digest(cleanup)


def correspondence(report, raw, c):
    pin = c["caller_impl_hash"]
    proof = c["implementation_proof"]
    assert c["assumptions"] == [SYSCALL] and proof["primitive_contract_hash"] == SYSCALL
    boundary, = [b for b in report["primitive_boundaries"] if b["implementation_hash"] == c["impl_hash"]]
    assert boundary["status"] == "ASSUMED" and boundary["primitive_contract_hash"] == SYSCALL
    assert boundary["primitive_runtime_digest"] == RUNTIME and boundary["target"] == c["target"]
    transfer = report["ordinary_transfers"][pin]
    assert transfer["implementation_hash"] == pin and transfer["primitive_contract_hash"] == SYSCALL
    relation = transfer["correspondence"]
    assert proof["correspondence_query_hash"] == relation["query_hash"]
    claim = raw["tables"]["verification_obligations"][transfer["obligation_hash"]]
    assert claim["verificationContextHash"] == relation["verification_context_hash"]
    if "conditional_transfer" in relation:
        loan = c["loan_frame"]
        frame = relation["conditional_transfer"]
        requires = "exclusive_writable_range" if frame["requires_writable_buffer"] else "initialized_readable_range"
        assert loan["entry_loan"] == dict(buffer_parameter=frame["buffer_parameter"],
                                          extent_parameter=frame["count_parameter"], requires=requires)
        assert loan["catalog_digest"] == relation["catalog_digest"]
        assert loan["transfer"] == relation["conditional_transfer"]
        assert loan["correspondence_query_hash"] == relation["query_hash"]


def adapter(report, c):
    proof = c["implementation_proof"]
    if "binding" in proof:
        entry = report["stdio_entry"][c["caller_impl_hash"]]
        assert entry["status"] == "CHECKED_CONDITIONAL"
        assert entry["numeric"]["providers"][c["qualified_interface"]] == proof
        assert proof["implementation"] == c["impl_hash"]
        assert c["assumptions"] == ["sha256:" + proof["catalog_digest"]]
        return "numeric_io"
    rows = [row for row in report["syscall_checks"] if row["implementation_hash"] == c["caller_impl_hash"]]
    assert rows and all(row["errno_adapter"] == proof for row in rows)
    assert proof["selector"] == ["non_null_task", "fallback_non_null_thread"]
    assert proof["status"] == "CHECKED_CONDITIONAL"
    if "caller_premises" in (proof["bounds"] or {}):
        assert proof["bounds"]["caller_premises"] == ["exclusive_current_errno_slot", "no_intervening_slot_change"]
    calls = proof["calls"]
    assert any(row["callee_impl_hash"] == c["impl_hash"] and
               row["required_contract_hash"] == c["required_contract_hash"] and
               row["binding"]["interface"]["version_hash"] == c["candidate_version"] for row in calls)
    assumptions = []
    for row, call in zip(proof["providers"], calls, strict=True):
        if "catalog_digest" in row:
            assert row["status"] == "CONDITIONAL"
            assumptions.append("sha256:" + row["catalog_digest"])
        else:
            assert row["status"] == "ASSUMED" and row["primitive_runtime_digest"] == RUNTIME
            assert row["implementation_hash"] == call["callee_impl_hash"] and row["target"] == c["target"]
            assumptions.append(row["primitive_contract_hash"])
    assert assumptions == proof["assumptions"] == c["assumptions"]
    return "errno_adapter"


def sites(raw, providers, verified, summary):
    if verified is None:
        assert summary["imported"] == 0
        return dict(status="stored_only")
    report = verified["report"]["report"]
    gate = verified["dependency_upgrade"]
    assert gate["ok"] and not gate["failures"]
    candidates = defaultdict(list)
    for c in gate["checks"]:
        if c["caller_package"] == raw["name"]:
            candidates[c["caller_impl_hash"], c["call_site"]].append(c)
    tables = raw["tables"]
    claims = set(proof_edges(raw))
    kinds, callers, receipts = {}, {}, []
    for pin, fn in sorted(tables["functions"].items()):
        for steps, node in nodes(fn["semanticBody"]):
            if "package_slot" not in node:
                continue
            slot = node["package_slot"]
            version = raw["imports"][slot + ":native_package"]
            provider = providers[version]
            pt = provider["tables"]
            interface = node["required_interface_hash"]
            binding, = [b for b in selected(provider)["bindings"] if b["interface_hash"] == interface]
            callee, required = binding["impl_hash"], node["required_contract_hash"]
            triple = pin, callee, required
            assert rules(tables, required) == rules(pt, required)
            if steps[-1] == "close":
                assert triple in claims
                kinds[triple] = "conditional_release"
                receipts.append(release(report, raw, pin, node, version, callee))
                continue
            assert steps[-1] == "reference"
            pointer = "/canonical_body/" + "/".join(map(str, steps[:-1]))
            matches = candidates.pop((pin, pointer))
            target = fn["arch"], fn["os"]
            targets = TARGETS if target == ("", "") else {target}
            assert {(c["target"]["arch"], c["target"]["os"]) for c in matches} == targets
            assert len(matches) == len(targets)
            for c in matches:
                assert all(c[key] == value for key, value in node.items())
                assert c["status"] == "VERIFIED" and c["obligation"] == "dependency_compatibility"
                assert c["candidate_version"] == version and c["candidate_imports"] == provider["imports"]
                assert gate["providers"][slot] == dict(version_hash=version, imports=provider["imports"])
                assert c["candidate_interface_hash"] == interface and c["impl_hash"] == callee
                assert c["candidate_contract_hash"] == required
                assert c["provided_contract_hash"] == pt["functions"][callee]["providedContractHash"]
                assert c["candidate_function_signature_hash"] == node["function_signature_hash"]
                assert c["binding_scope"] == [binding["arch"], binding["os"]]
                assert len(c["callable_boundary_hash"]) == 64
                receipts.append(context(raw, gate["providers"], c))
                if triple not in claims:
                    kind = verify_kind(c, report, provider, abort=ABORT, runtime=RUNTIME)
                    callers[triple] = caller_evidence(tables, report, pin, kind, abort=ABORT)
                elif "provider_inputs_hash" in c:
                    assert c["provider_inputs_hash"] == digest(["llmlang-dependent-provider-inputs/v1",
                                                              version, provider["imports"]])
                    assert c["refinement_proof"] == "identical_exact_contract"
                    kind = "selected_io"
                else:
                    proof = c["implementation_proof"]
                    kind = proof["backend"] if "backend" in proof else adapter(report, c)
                    if node["qualified_interface"] == "builtin.syscall":
                        correspondence(report, raw, c)
                    if c["assumptions"]:
                        kind += "_conditional"
                assert kinds.setdefault(triple, kind) == kind
    assert not candidates
    assert len(kinds) == summary["imported"] and len(callers) == summary["without_claim"]
    assert {caller for caller, _, _ in kinds} <= set(selected(raw)["implementations"])
    historical = defaultdict(set)
    for run in tables["verification_runs"].values():
        claim = tables["verification_obligations"][run["obligationHash"]]
        if claim["kind"] == "call_compatibility":
            historical[claim["callerImplHash"], claim["calleeImplHash"],
                       claim["callerRequiredContractHash"]].add(run["status"])
    outcomes = Counter("+".join(sorted(historical[t])) or "no_run" for t in kinds if t in claims)
    assert sum(outcomes.values()) == len(kinds) - len(callers)
    return dict(stored_call_outcomes=outcomes, status=report["status"], ok=verified["report"]["ok"], checks=len(receipts),
                contexts=digest(receipts), kinds=Counter(kinds.values()), callers=Counter(callers.values()))


def callbacks(tables):
    rows = []
    for pin, fn in sorted(tables["functions"].items()):
        for _, node in nodes(fn["semanticBody"]):
            if "callback" not in node:
                continue
            assert node["kind"] == "sequence_provider"
            signature = tables["function_signatures"][fn["functionSignatureHash"]]["functionSignatureContent"]
            assert node["signature"] == signature
            assert node["callback"].replace(" ", "") in signature.replace(" ", "")
            rows.append([pin, node["operation"], node["callback"], digest(node["semantics"])])
    return rows


def totals(roots):
    result = {}
    for key in ("counts", "relations", "statuses", "without_claim_by_name", "obligation_kinds"):
        result[key] = sum((item[key] for item in roots.values()), Counter())
    for key in ("rows", "selected", "foreign", "declarations", "layouts", "direct", "cold",
                "imported", "claims", "closure", "without_claim"):
        result[key] = sum(item[key] for item in roots.values())
    checks = [item["current"] for item in roots.values()]
    result["statuses_by_root"] = Counter(item["status"] for item in checks)
    result["callback_signatures"] = sum(len(item["callbacks"]) for item in roots.values())
    result["contexts"] = sum(item.get("checks", 0) for item in checks)
    for key in ("kinds", "callers", "stored_call_outcomes"):
        result[key] = sum((item.get(key, Counter()) for item in checks), Counter())
    return result


def refused(check, *args):
    try:
        check(*args)
    except AssertionError:
        return
    raise AssertionError("altered evidence accepted")


def negative(data, roots, summaries):
    # Deliberately change just one premise at a time in copies of the MCP receipts.
    path = "packages/profiles/linux-descriptors/syscalls"
    raw, verified = roots[path]
    gate = verified["dependency_upgrade"]
    c = next(x for x in gate["checks"] if "loan_frame" in x)
    for key in ("candidate_version", "required_contract_hash", "callable_boundary_hash", "caller_impl_hash"):
        refused(context, raw, gate["providers"], dict(c, **{key: "0" * 64}))
    refused(context, raw, gate["providers"], dict(c, target=dict(arch="aarch64", os="linux")))
    frame = dict(c["loan_frame"], entry_loan={})
    refused(correspondence, verified["report"]["report"], raw, dict(c, loan_frame=frame))
    path = "packages/profiles/linux-descriptors/stdlib"
    raw, verified = roots[path]
    providers = closure(data, roots, path, "descriptor")
    other, stale = roots["packages/profiles/linux-examples/stdlib"]
    assert raw["version_hash"] == other["version_hash"] and raw["imports"] != other["imports"]
    refused(sites, raw, providers, stale, summaries[path])
    report = verified["report"]["report"]
    cleanups = report["file_cleanup"]
    caller = next(iter(cleanups))
    bad = dict(cleanups[caller], ownership=dict(consumes_before_callback=False))
    change = dict(report, file_cleanup={**cleanups, caller: bad})
    refused(sites, raw, providers, dict(verified, report=dict(verified["report"], report=change)), summaries[path])


def audit(data, directory, store):
    roots, summaries = {}, {}
    sets = families(data)
    for group, paths in sets.items():
        for path in paths:
            base = directory / group / store / Path(path).name
            raw = json.loads(base.with_suffix(".json").read_bytes())
            assert len(raw["tables"]["functions"]) == data[path]["rows"]
            report = None
            if group != "darwin" and base.name != "libm":
                report = json.loads(base.with_suffix(".verify").read_bytes())
            roots[path] = raw, report
    for group, paths in sets.items():
        for path in paths:
            raw, verified = roots[path]
            providers = closure(data, roots, path, group)
            summary = compare(raw, providers)
            summary["current"] = sites(raw, providers, verified, summary)
            summary["callbacks"] = callbacks(raw["tables"])
            summary["foreign"] = sum("foreign" in row["semanticBody"] for row in raw["tables"]["functions"].values())
            summary["imports"] = raw["imports"]
            summary["functions"] = data[path]["functions"]
            summaries[path] = summary
    negative(data, roots, summaries)
    extra = {p: s for p, s in summaries.items() if p not in SELECTED}
    prior = {pin for p in roots if p in SELECTED for pin in roots[p][0]["tables"]["functions"]}
    more = {pin for p in extra for pin in roots[p][0]["tables"]["functions"]}
    fixtures = {row["pin"] for row in expected_rows(dict(selections=SELECTIONS))
                if row["path"].startswith("build/")}
    assert len(fixtures) == 23 and not fixtures & (prior | more)
    assert len(prior | more) == 350
    return dict(wave=WAVE, distinct=dict(previous=len(prior), additional_profiles=len(more),
                shared=len(prior & more), new=len(more - prior)), totals=totals(summaries),
                additional=totals(extra), selections=summaries)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("draft", type=Path)
    args = parser.parse_args()
    data = inventory(args.draft)
    with TemporaryDirectory() as tmp:
        directory = Path(tmp)
        stores = ("file", "sqlite")
        with ThreadPoolExecutor(4) as pool:
            jobs = [pool.submit(capture, args.binary, args.draft, directory, group, paths, data, store)
                    for group, paths in families(data).items() for store in stores]
            jobs.extend(pool.submit(controls, args.binary, args.draft, directory, store) for store in stores)
            for job in jobs:
                job.result()
        expected = DRAFT / "reports/implementation-074-wave9-dependencies.json"
        for store in stores:
            result = audit(data, directory, store)
            assert result == json.loads(expected.read_bytes()), store
            print(store, digest(result))


if __name__ == "__main__":
    main()
