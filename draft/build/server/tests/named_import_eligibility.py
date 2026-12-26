"""Replay selected ADR-073 proof contexts absent from stored call_compatibility rows."""

import argparse
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor
from copy import deepcopy
import json
from pathlib import Path
import re
from tempfile import TemporaryDirectory

from bootstrap_current_unified_boundary_e2e import archived_function_rows, check_source_identities
from mcp_e2e import TestSession, connect_http, local, scope
from mcp_test_daemon import daemon
from named_dependencies import DRAFT, PROVIDERS, SELECTED, digest, nodes, proof_edges, selected
from unified_stdlib_byte_sequence_e2e import clean_git_package

BASE = json.loads((DRAFT / "reports/implementation-074-named-dependencies.json").read_bytes())
EXPECTED = DRAFT / "reports/implementation-074-import-eligibility.json"
PATHS = [p for p, x in BASE["selections"].items() if x["without_claim"]]
RUNTIME = "sha256:9c83722deecf7c41f9c24e87369bbba914d114a2a40b03c39997b54321252361"
ABORT = "sha256:f38a4a532d5b604cd8a3d35b61ee1d781a81f2b1fe4b28b134e3ebd433ff44cf"
EFFECTS = ["kernel_entry", "coroutine_switch", "coroutine_wait", "thread_switch", "thread_block"]
TARGETS = set(re.findall(r'\("([^"]+)", "([^"]+)"\)',
                         (DRAFT / "src/library/spg.rs").read_text().split("pub const BUILD_TARGETS:", 1)[1]
                         .split("];", 1)[0]))


VECTOR = {
    "stdlib.to_vec": ("<T>(value: CloneSequence<T>) -> Vector<T>", "clones_sequence(value)"),
    "stdlib.extend_from_slice": ("<T>(output: MutVector<T>, source: CloneSequence<T>) -> Unit",
                                 "appends_clones_in_order(output, source)"),
    "stdlib.push_value": ("<T>(output: MutVector<T>, value: T) -> Unit", "moves_to_vector_tail(output, value)"),
    "stdlib.append_bytes": ('(output: "&mut Allocation<U8>", input: Sequence<U8>) -> Bool',
                            "appends_bytes_within_capacity(output, input)"),
}


def mutations(client):
    # Keep the public requirements unchanged. First break the caller's
    # use of a proved provider, then break the provider's own implementation.
    for name in ("pipe_frame", "syscall_example_ops"):
        workspace = client.call("open_workspace", dict(package_name=name))
        t = client.call("inspect_spg", dict(package_name=name, mode="raw"))["tables"]
        if name == "pipe_frame":
            fn, = [v for v in t["functions"].values() if "pipe_result(" in v["canonicalBody"]]
            source = fn["canonicalBody"].replace("created != 0", "created == 0")
        else:
            interface, = [v for v in t["interfaces"].values() if v["name"] == "syscall_example_ops.pipe_result"]
            binding, = [v for v in t["bindings"].values() if v["interfaceHash"] == interface["interfaceHash"]]
            fn = t["functions"][binding["implHash"]]
            source = "{ return 0; }"
        binding, = [v for v in t["bindings"].values() if v["implHash"] == fn["implHash"]]
        signature = t["function_signatures"][fn["functionSignatureHash"]]["functionSignatureContent"]
        op = dict(op="put_function", id="changed", signature=signature, provided_contract=fn["providedContractHash"],
                  canonical_body=source, arch=fn["arch"], os=fn["os"])
        bind = dict(op="bind", interface=binding["interfaceHash"], implementation=local("changed"),
                    expected_implementation=fn["implHash"], arch=binding["arch"], os=binding["os"])
        edit = client.call("apply_change_set", dict(**scope(workspace), idempotency_key="wrong-" + name,
                                                    operations=[op, bind]))
        result = client.call("verify_workspace", scope(edit))
        assert not result["report"]["ok"] and result["report"]["report"]["status"] == "REJECTED"
        assert result["failures"] and result["dependency_upgrade"]["ok"]
        failure = client.call("commit_workspace", scope(edit), succeeds=False)
        assert failure["code"] == "VerificationFailed" and "REJECTED" in failure["message"]


def replay(binary, directory, path, store):
    work = directory / Path(path).parent.name / Path(path).name / store
    work.mkdir(parents=True)
    state = work / "state"
    with daemon(binary, "--state-store", store, "--state-dir", state, shutdown_timeout=180) as (url, token), \
            connect_http(url, token=token, timeout=1500) as connection:
        client = TestSession(connection, state)
        loaded = {}

        def load(p):
            item = SELECTED[p]
            if item["version"] in loaded:
                return
            for version in item["imports"].values():
                if version:
                    load(PROVIDERS[version])
            name = Path(p).name
            root = clean_git_package(work / name, dict(package_name=name, package_path=DRAFT / p))
            pub = client.call("import_package", dict(path=str(root)))
            assert (pub["version_hash"], pub["imports"]) == (item["version"], item["imports"])
            raw = client.call("inspect_spg", dict(package_name=name, mode="raw"))
            check_source_identities(raw["tables"], raw["manifest"], archived_function_rows(root))
            assert digest(selected(raw)) == BASE["selections"][p]["manifest"]
            loaded[item["version"]] = raw

        load(path)
        workspace = client.call("open_workspace", dict(package_name=Path(path).name))
        verified = client.call("verify_workspace", scope(workspace))
        receipt = audit(path, loaded, verified)
        negative_receipts(path, loaded, verified)
        if Path(path).name == "pipe_frame":
            mutations(client)
        print(path, store, receipt["status"], flush=True)
        return receipt


def context(raw, providers, check):
    fields = dict(check)
    actual = fields.pop("verification_context_hash")
    for key in ("previous_imports", "previous_version", "candidate_function_signature_hash", "status"):
        fields.pop(key)
    m = raw["manifest"]
    assert actual == digest(["llmlang-dependency-verification/v3", m["language_version"],
                             m["language_component_registry_digest"], providers, fields])
    return actual


def verify_kind(check, report, provider, *, abort=ABORT, runtime=RUNTIME):
    name, proof = check["qualified_interface"], check["implementation_proof"]
    caller, impl = check["caller_impl_hash"], check["impl_hash"]
    contract = check["required_contract_hash"]
    if name == "builtin.trap":
        assert check["refinement_proof"] == "identical_empty_contract"
        assert proof == dict(backend="primitive_registry", primitive_contract_hash=abort)
        assert check["assumptions"] == [abort]
        boundary, = [b for b in report["primitive_boundaries"] if b["implementation_hash"] == impl]
        assert boundary["status"] == "ASSUMED" and boundary["primitive_contract_hash"] == abort
        assert boundary["target"] == check["target"] == dict(arch="x86_64", os="linux")
        assert boundary["primitive_runtime_digest"] == runtime
        assert boundary["primitive_contract"] == dict(primitive="builtin__trap", requires=[],
            effects=["terminate_process"], outcomes=[dict(kind="aborts_process")], provided_contract_hash=contract)
        assert any((e["caller_impl_hash"], e["callee_impl_hash"], e["caller_required_contract_hash"])
                   == (caller, impl, contract) for e in boundary["calls"])
        return "assumed_abort"
    if name.startswith("syscall_example_ops."):
        assert check["refinement_proof"] == "identical_scalar_contract_ir"
        assert proof["backend"] == "Boogie" and proof["tools"] and not check["assumptions"]
        effects = check["source_effects"]
        assert effects["scheduling_scope"] == "typed_scalar_source"
        assert effects["excluded_source_effects"] == EFFECTS
        assert effects["publication_inputs"][check["package_slot"]] == dict(
            version_hash=provider["version_hash"], imports=provider["imports"])
        identity, = [key for key, row in report["identities"].items() if row["implementation_hash"] == caller]
        item, = [row for row in report["checks"] if row["function"] == identity]
        assert item["body"] == item["refinement"] == "verified"
        return "scalar"
    prototype, predicate = VECTOR[name]
    signature = provider["tables"]["function_signatures"][check["function_signature_hash"]]
    assert signature["functionSignatureContent"] == prototype
    assert check["refinement_proof"] == "identical_sequence_contract" and proof["backend"] == "Z3"
    assumptions = [abort] if name == "stdlib.to_vec" else []
    assert check["assumptions"] == assumptions
    assert sorted(c["kind"] for c in proof["checks"]) == ["body_conformance", "public_refinement"]
    rule, = [r for r in provider["tables"]["contract_rules"].values() if r["contractHash"] == contract]
    for evidence in proof["checks"]:
        assert evidence["status"] == "VERIFIED" and evidence["implementation_hash"] == impl
        assert evidence["contract_hash"] == contract and evidence["rule_hash"] == rule["ruleHash"]
        assert evidence["predicate"] == rule["predicate"]["expression"] == predicate
        assert evidence.get("primitive_assumptions", []) == assumptions
    return "sequence_with_abort" if assumptions else "sequence"


def caller_evidence(tables, report, pin, kind, *, abort=ABORT):
    contract = tables["functions"][pin]["providedContractHash"]
    if kind == "scalar":
        return "scalar"
    if contract == "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509":
        assert not any(r["contractHash"] == contract for r in tables["contract_rules"].values())
        assert not any(r["callerImplHash"] == pin and r["kind"] in ("body_conformance", "public_refinement")
                       for r in tables["verification_obligations"].values())
        return "empty_contract"
    evidence = [r for r in report["sequence_checks"] if r["implementation_hash"] == pin
                and r["contract_hash"] == contract and r["kind"] in ("body_conformance", "public_refinement")]
    assert {r["kind"] for r in evidence} == {"body_conformance", "public_refinement"}
    assert all(r["status"] == "VERIFIED" for r in evidence)
    if kind == "assumed_abort":
        assert all(r["primitive_assumptions"] == [abort] for r in evidence)
    return "sequence"


def rules(tables, contract):
    return sorted(digest(r) for r in tables["contract_rules"].values() if r["contractHash"] == contract)


def audit(path, loaded, verified):
    raw = loaded[SELECTED[path]["version"]]
    assert digest(selected(raw)) == BASE["selections"][path]["manifest"]
    t = raw["tables"]
    gate = verified["dependency_upgrade"]
    assert gate["ok"] and not gate["failures"] and verified["report"]["ok"]
    report = verified["report"]["report"]
    checks = defaultdict(list)
    for c in gate["checks"]:
        if c["caller_package"] == raw["name"]:
            checks[c["caller_impl_hash"], c["call_site"]].append(c)
    claims = set(proof_edges(raw))
    entries = {}
    for pin, fn in sorted(t["functions"].items()):
        for steps, node in nodes(fn["semanticBody"]):
            if node.get("kind") != "package_call":
                continue
            ref = node["reference"]
            slot = ref["package_slot"]
            version = raw["imports"][slot + ":native_package"]
            provider = loaded[version]
            interface = ref["required_interface_hash"]
            binding, = [b for b in selected(provider)["bindings"] if b["interface_hash"] == interface]
            impl = binding["impl_hash"]
            contract = ref["required_contract_hash"]
            triple = pin, impl, contract
            if triple in claims:
                continue
            name = ref["qualified_interface"]
            signature = ref["function_signature_hash"]
            pt = provider["tables"]
            assert t["interfaces"][interface] == pt["interfaces"][interface] == dict(
                name=name, functionSignatureHash=signature, publicContractHash=contract, interfaceHash=interface)
            assert t["function_signatures"][signature] == pt["function_signatures"][signature]
            assert pt["functions"][impl]["functionSignatureHash"] == signature
            assert pt["functions"][impl]["providedContractHash"] == contract
            assert gate["providers"][slot] == dict(version_hash=version, imports=provider["imports"])

            assert t["contracts"][contract] == pt["contracts"][contract] and rules(t, contract) == rules(pt, contract)
            pointer = "/canonical_body/" + "/".join(map(str, steps))
            candidates = checks[pin, pointer]
            scope = fn["arch"], fn["os"]
            targets = TARGETS if scope == ("", "") else {scope}
            assert {(c["target"]["arch"], c["target"]["os"]) for c in candidates} == targets
            assert len(candidates) == len(targets)
            for c in candidates:
                assert c["status"] == "VERIFIED" and c["obligation"] == "dependency_compatibility"
                assert all(c[k] == v for k, v in ref.items())
                assert c["impl_hash"] == impl and c["candidate_version"] == version
                assert c["candidate_imports"] == provider["imports"] and c["candidate_interface_hash"] == interface
                assert c["provided_contract_hash"] == c["candidate_contract_hash"] == contract
                assert c["candidate_function_signature_hash"] == signature
                assert c["binding_scope"] == [binding["arch"], binding["os"]]
                assert re.fullmatch("[a-f0-9]{64}", c["callable_boundary_hash"])
                kind = verify_kind(c, report, provider)
                record = entries.setdefault(triple, dict(name=name, kind=kind, interface=interface,
                    signature=signature, provider=version, boundary=c["callable_boundary_hash"],
                    assumptions=c["assumptions"], sites=[]))
                assert record["kind"] == kind and record["boundary"] == c["callable_boundary_hash"]
                record["sites"].append((pointer, c["target"], context(raw, gate["providers"], c)))
    baseline = BASE["selections"][path]
    assert len(entries) == baseline["without_claim"]
    assert Counter(x["name"] for x in entries.values()) == baseline["without_claim_by_name"]
    rows = []
    for (pin, impl, contract), record in sorted(entries.items()):
        sites = record.pop("sites")
        rows.append(dict(caller=pin, implementation=impl, required=contract, **record,
                         caller_evidence=caller_evidence(t, report, pin, record["kind"]),
                         occurrences=len(set(s[0] for s in sites)), checks=len(sites), contexts=digest(sites)))
    return dict(version=raw["version_hash"], status=report["status"], rows=rows)


def negative_receipts(path, loaded, verified):
    # Standalone checker controls, separate from the MCP source mutations.
    gate = verified["dependency_upgrade"]
    raw = loaded[SELECTED[path]["version"]]
    names = BASE["selections"][path]["without_claim_by_name"]
    sample = next(c for c in gate["checks"] if c["qualified_interface"] in names
                  and c["caller_package"] == raw["name"])

    def reject(fn):
        try:
            fn()
        except AssertionError:
            return
        raise AssertionError("modified verification evidence accepted")

    for field, replacement in (("candidate_version", "ff" * 32), ("callable_boundary_hash", "fe" * 32),
                               ("call_site", "/wrong"), ("target", {"arch": "wrong", "os": "linux"}),
                               ("provided_contract_hash", "fd" * 32)):
        reject(lambda: context(raw, gate["providers"], {**sample, field: replacement}))
    stale = deepcopy(sample)
    if stale["implementation_proof"]["backend"] == "Z3":
        stale["implementation_proof"]["checks"].pop()
    elif stale["implementation_proof"]["backend"] == "Boogie":
        stale["source_effects"]["excluded_source_effects"].pop()
    else:
        stale["assumptions"] = []
    reject(lambda: verify_kind(stale, verified["report"]["report"], loaded[stale["candidate_version"]]))


def summary(receipts):
    all_rows = [row for receipt in receipts.values() for row in receipt["rows"]]
    assert len(all_rows) == BASE["totals"]["without_claim"] == 141
    groups = {}
    for path, receipt in sorted(receipts.items()):
        by_name = {}
        for name in sorted({r["name"] for r in receipt["rows"]}):
            rows = [r for r in receipt["rows"] if r["name"] == name]
            varying = ("caller", "caller_evidence", "contexts", "occurrences", "checks")
            binding = {k: v for k, v in rows[0].items() if k not in varying}
            assert all(all(r[k] == v for k, v in binding.items()) for r in rows)
            by_name[name] = dict(**binding, triples=len(rows), occurrences=sum(r["occurrences"] for r in rows),
                                 checks=sum(r["checks"] for r in rows), receipt=digest(rows))
        groups[path] = dict(version=receipt["version"], status=receipt["status"], providers=by_name)
    return dict(roots=groups, primitive_runtime=RUNTIME, receipt=digest(receipts),
                triples=Counter(r["kind"] for r in all_rows),
                callers=Counter(r["caller_evidence"] for r in all_rows),
                occurrences=sum(r["occurrences"] for r in all_rows), checks=sum(r["checks"] for r in all_rows))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--details", type=Path, help="save every triple and its ordered context digest")
    args = parser.parse_args()
    with TemporaryDirectory() as directory, ThreadPoolExecutor(4) as pool:
        jobs = {(path, store): pool.submit(replay, args.binary.resolve(), Path(directory), path, store)
                for path in PATHS for store in ("file", "sqlite")}
        receipts = {}
        for path in PATHS:
            receipts[path] = jobs[path, "file"].result()
            assert receipts[path] == jobs[path, "sqlite"].result()
        if args.details:
            args.details.write_text(json.dumps(receipts, sort_keys=True, indent=2) + "\n")
        actual = summary(receipts)
        assert actual == json.loads(EXPECTED.read_bytes())
        print(actual["receipt"], actual["triples"])


if __name__ == "__main__":
    main()
