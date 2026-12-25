"""Independent oracle for the registered constant-chain grammar. Run without -O."""
import copy
import hashlib
import json
from pathlib import Path
import re
import sys

CASES = ["full", "subset", "extra", "dangling", "incompatible", "dynamic"]
MANIFEST = dict(language_version="0.1.0.0.0", dependencies={},
                language_component_registry_digest="455f7cd2d2d7a113645df451b5b3bed3ddfe1d98099b71eabae516d4060c11e6")
SIGNATURE = hashlib.sha256(b"\0".join([
    b"llmlang-function-signature/v2", MANIFEST["language_version"].encode(),
    b"sha256:" + MANIFEST["language_component_registry_digest"].encode(), b"() -> I64"
])).hexdigest()


def enc(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def obj(key, **fields):
    return hashlib.sha256(b"llmlang-spg-content/v1\0" + enc(dict(key=key, content=fields))).hexdigest()


def digest(tag, fields):
    return hashlib.sha256(enc(["llmlang-verification-" + tag + "/v1", fields])).hexdigest()


def logical(row):
    return {re.sub("[A-Z]", lambda m: "_" + m[0].lower(), key): value for key, value in row.items()}


def exact(rows, expected):
    assert sorted(map(enc, rows)) == sorted(map(enc, expected))


def chain(value, case, previous=None):
    suffix = "_v2" if previous else ""
    ver = "2.0.0" if previous else "1.0.0"
    pred = f"result == {value}"
    rule = obj("llmlang-server-rule-v1", kind="ensures", predicate=pred)
    c = obj("llmlang-server-contract-v3", kind="function", state_signature=None,
            language_version=MANIFEST["language_version"], rules=[rule],
            language_component_registry_digest="sha256:" + MANIFEST["language_component_registry_digest"])
    public = obj("llmlang-server-interface-v1", name="main", public_contract_hash=c)
    ids = {"contract"+suffix: c, "public"+suffix: public}
    local = lambda name: {"local": name + suffix}
    ops = [dict(op="set_version", version=ver, expected_version="1.0.0" if previous else None),
           dict(op="put_contract", id="contract"+suffix, rules=[dict(kind="ensures", predicate=pred)])]
    rows, edges = [], []
    old = previous["ids"] if previous else {}
    for role, target in [("add", None), ("main", "add"), ("wrap", "main"), ("extra", "wrap")]:
        if role == "extra" and case != "extra" or role == "wrap" and case in ("subset", "dangling"):
            continue
        name = "extra" if role == "extra" else role + suffix
        if target:
            callee = ids[target + suffix]
            mismatch = case == "incompatible" and role == "wrap"
            req = old["contract"] if mismatch else c
            expr = dict(required_contract_hash=req if mismatch else local("contract"), arguments=[])
            if case == "dynamic" and role == "wrap":
                expr["dynamic_targets"] = [old["main"], local("main")]
            else:
                expr["callee_impl_hash"] = local(target)
            body = f'{{ return call("{callee}", "{req}"); }}'
        else:
            expr = ["i64", value]
            body = f"{{ return {value}; }}"
        op = dict(op="put_function", id=name, signature="() -> I64",
                  canonical_body=[["return", expr]], provided_contract=local("contract"))
        if role in old:
            original = next(f for f in previous["functions"] if f["impl_hash"] == old[role])
            op.update(previous=old[role], expected_hash=obj(old[role], **original))
        ops.append(op)
        if role == "wrap" and case == "dynamic":
            continue
        impl = obj("llmlang-server-implementation-v1", signature=dict(parameters=[], result="I64"),
                   body=body, provided_contract_hash=c)
        ids[name] = impl
        rows.append(dict(arch="", os="", function_signature_hash=SIGNATURE, canonical_body=body,
                         impl_hash=impl, provided_contract_hash=c))
        if target:
            edges.append(dict(caller=impl, callee=callee, required_contract_hash=req))
    extra = ops.pop() if case == "extra" else None
    ops.extend([dict(op="put_interface", id="public"+suffix, name="main", public_contract=local("contract")),
                dict(op="bind", interface=local("public"), implementation=local("main"),
                     expected_implementation=old.get("main"))])
    if case != "subset":
        ops.append(dict(op="set_entry_point", implementation=local("wrap"), expected_implementation=old.get("wrap")))
    if extra:
        ops.append(extra)
    return dict(ids=ids, ops=ops, functions=rows, edges=edges, version=ver,
                entry=ids.get("wrap"+suffix, old.get("wrap")), main=ids["main"+suffix],
                interface=dict(interfaceHash=public, publicContractHash=c, name="main"),
                rule=dict(contractHash=c, ruleHash=rule, kind="ensures", predicate=dict(expression=pred)))


def tables(t, chains, snapshot, runs=None):
    current = chains[-1]
    ver = current["version"]
    assert t["manifest"] == dict(MANIFEST, profile="llmlang.spg.tables.v15")
    assert t["package"] == dict(name="ordinary_caller_revision", snapshot_id=snapshot,
                                selection=dict(version=ver, entry_point=current["entry"]))
    assert t["function_signatures"] == [dict(functionSignatureHash=SIGNATURE, functionSignatureContent="() -> I64")]
    exact(map(logical, t["functions"]), [f for z in chains for f in z["functions"]])
    exact(t["contracts"], [dict(contractHash=z["rule"]["contractHash"], contractKind="function") for z in chains])
    exact(t["contract_rules"], [z["rule"] for z in chains])
    exact(t["interfaces"], [z["interface"] for z in chains])
    version = obj("llmlang-server-version-v1", version=ver)
    binding = dict(arch="", os="", impl_hash=current["main"], version_hash=version,
                   interface_hash=current["interface"]["interfaceHash"])
    assert list(map(logical, t["bindings"])) == [binding]
    bh = obj("llmlang-server-bindings-v3", bindings=[binding])
    assert t["versions"] == [dict(version=ver, versionHash=version, bindingHash=bh)]
    wanted = []
    for z in chains:
        c = z["rule"]["contractHash"]
        context = digest("context", dict(MANIFEST, caller_provided_contract_hash=c, callee_provided_contract_hash=c))
        for edge in z["edges"]:
            assert edge["required_contract_hash"] == c
            subject = dict(kind="call_compatibility", caller_impl_hash=edge["caller"],
                           callee_impl_hash=edge["callee"], caller_required_contract_hash=c,
                           verification_context_hash=context)
            wanted.append(dict(subject, obligation_hash=digest("obligation", subject)))
    exact([logical(o) for o in t["verification_obligations"] if o["kind"] == "call_compatibility"], wanted)
    for r in t["verification_runs"]:
        run = ["llmlang-verification-run/v2", r["obligationHash"], r["status"], r["toolchainDigest"], r["checkedAt"]]
        assert r["runId"] == hashlib.sha256(enc(run)).hexdigest()
    if runs is not None:
        selected = [r for r in t["verification_runs"] if r["runId"] in runs]
        assert len(set(runs)) == len(runs)
        exact([r["runId"] for r in selected], runs)
        exact([r["obligationHash"] for r in selected], [o["obligationHash"] for o in t["verification_obligations"]])
        assert all(r["status"] == "VERIFIED" for r in selected)
    return len(wanted)


def check(case, x):
    base = chain(37, "base")
    new = chain(38, case, base)
    b = x["base"]
    assert b["operations"] == base["ops"] and b["identities"] == base["ids"]
    tables(b["tables"], [base], b["snapshot"])
    before, after = x["before"], x["after"]
    assert before["git"] == after["git"] and not before["git"]["status"]
    assert before["pending"] is after["pending"] is None
    a = x["apply_change_set"]
    w = a["args"]["workspace_id"]
    assert a["args"] == dict(workspace_id=w, expected_revision=0, idempotency_key=case, operations=new["ops"])
    if case in ("dynamic", "dangling"):
        assert not a["ok"] and before == after and "commit_workspace" not in x
        assert a["result"]["code"] == ("MissingReference" if case == "dangling" else "ValidationFailed")
        return a["result"]["code"]
    edit = a["result"]
    assert a["ok"] and edit["identities"] == new["ids"] and edit["entry_point"] == new["entry"]
    assert edit["manifest"] == MANIFEST and edit["base_snapshot"] == b["snapshot"]
    assert edit["exports"] == [dict(arch="", os="", name="main", impl_hash=new["main"],
                                    interface_hash=new["ids"]["public_v2"])]
    exact(edit["affected_functions"], [base["ids"]["main"], base["ids"]["wrap"]])
    edges = base["edges"] + new["edges"]
    exact(x["edges"], edges)
    v, pub = x["verify_workspace"], x["commit_workspace"]
    assert v["ok"] and v["args"] == pub["args"] == dict(workspace_id=w, expected_revision=1)
    for row in [edit, v["result"]]:
        assert row["revision"] == 1 and row["workspace_id"] == w
    report = v["result"]["report"]["report"]
    exact(report["calls"], [dict(caller_impl_hash=e["caller"], callee_impl_hash=e["callee"],
                                 required_contract_hash=e["required_contract_hash"]) for e in edges])
    assert x["precommit"]["git"] == before["git"] and x["precommit"]["exports"] == before["exports"]
    if case == "incompatible":
        assert report["status"] == "REJECTED" and not pub["ok"] and pub["result"]["code"] == "VerificationFailed"
        assert before["exports"] == after["exports"] and "export" not in x
        assert x["precommit"]["catalog"] != after["catalog"]
        assert dict(implementation_hash=new["main"], provided_contract_hash=new["ids"]["contract_v2"],
                    required_or_public_contract_hash=base["ids"]["contract"]) in report["identities"].values()
        return "VerificationFailed"
    assert report["status"] == "VERIFIED" and pub["ok"] and pub["result"]["revision"] == 1
    assert before["exports"].items() < after["exports"].items()
    return tables(x["export"], [base, new], pub["result"]["snapshot_id"], v["result"]["run_ids"])


if __name__ == "__main__":
    assert __debug__
    raw = json.loads(Path(sys.argv[1]).read_bytes())
    cases = raw["cases"]
    assert list(cases) == CASES
    for name, row in cases.items():
        assert row["tools"] == cases["full"]["tools"]
        tools = row["tools"]
        assert set(tools) == set("create_package import_package open_workspace inspect_workspace inspect_spg "
                                 "find_functions_by_parameter_types apply_change_set verify_workspace "
                                 "commit_workspace build_package".split())
        for method in ("apply_change_set", "verify_workspace", "commit_workspace"):
            extras = ["operations", "idempotency_key"] if method == "apply_change_set" else ["run_process_cases"]
            assert set(tools[method]["properties"]) == {"workspace_id", "expected_revision", *extras}
        print(name, check(name, row))
    for fault in ["missing", "duplicate", "stale", "subject", "verdict"]:
        sample = copy.deepcopy(cases["full"])
        proof = sample["verify_workspace"]["result"]
        calls = proof["report"]["report"]["calls"]
        if fault == "missing":
            calls.pop()
        elif fault == "duplicate":
            calls.append(calls[0])
        elif fault == "stale":
            proof["run_ids"][0] = sample["base"]["tables"]["verification_runs"][0]["runId"]
        elif fault == "subject":
            calls[0]["callee_impl_hash"] = calls[0]["caller_impl_hash"]
        else:
            proof["report"]["report"]["status"] = "REJECTED"
        try:
            check("full", sample)
        except AssertionError:
            continue
        raise AssertionError(fault)
    print("Five archive corruptions rejected")
