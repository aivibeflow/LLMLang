"""Reconcile missing call history against freshly checked wave 9 workspaces."""

import argparse
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
from tempfile import TemporaryDirectory

from wave9_dependencies import (DRAFT, WAVE, TestSession, audit, capture, closure, connect_http,
                                daemon, digest, families, inventory, refused, scope, selected)

EMPTY = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"


def snapshot(binary, directory, group, paths, store):
    work = directory / group / store
    state = work / "state"
    with daemon(binary, "--state-store", store, "--state-dir", state, startup_timeout=240,
                shutdown_timeout=180) as (url, token), connect_http(url, token=token, timeout=1800) as connection:
        client = TestSession(connection, state)
        for path in paths:
            base = work / Path(path).name
            if base.name == "libm":
                continue
            v = json.loads(base.with_suffix(".verify").read_bytes())
            view = client.call("inspect_spg", dict(workspace_id=v["workspace_id"], mode="raw"))
            tables = {k: view["tables"][k] for k in ("verification_runs", "verification_obligations")}
            base.with_suffix(".post").write_text(json.dumps(tables))
        if group == "linux-examples":
            for name in ("stdlib", "0003-calculator"):
                base = work / name
                v = json.loads(base.with_suffix(".verify").read_bytes())
                repeat = client.call("verify_workspace", scope(v))
                base.with_suffix(".repeat").write_text(json.dumps(repeat))


def missing(tables):
    seen = {run["obligationHash"] for run in tables["verification_runs"].values()}
    return {key: row for key, row in tables["verification_obligations"].items()
            if key not in seen and row["kind"] == "call_compatibility"
            and row["calleeImplHash"] not in tables["functions"]}


def check_hash(key, row):
    fields = dict(kind="call_compatibility", caller_impl_hash=row["callerImplHash"],
                  callee_impl_hash=row["calleeImplHash"], caller_required_contract_hash=row["callerRequiredContractHash"],
                  verification_context_hash=row["verificationContextHash"])
    assert key == row["obligationHash"] == digest(["llmlang-verification-obligation/v1", fields])


def check_context(raw, c, report, row):
    m = raw["manifest"]
    caller = row["callerImplHash"]
    required = row["callerRequiredContractHash"]
    assert c["provided_contract_hash"] == required
    version = c["candidate_version"]
    binding = dict(target_arch=c["target"]["arch"], target_os=c["target"]["os"],
                   binding_arch=c["binding_scope"][0], binding_os=c["binding_scope"][1],
                   interface=dict(interface_hash=c["candidate_interface_hash"], version_hash=version,
                                  name=c["qualified_interface"], required_contract_hash=required),
                   provider_inputs_hash=digest(["llmlang-dependent-provider-inputs/v1", version,
                                                c["candidate_imports"]]))
    ctx = dict(language_version=m["language_version"],
               language_component_registry_digest=m["language_component_registry_digest"],
               caller_provided_contract_hash=raw["tables"]["functions"][caller]["providedContractHash"],
               callee_provided_contract_hash=required, binding=binding)
    actual = digest(["llmlang-verification-context/v1", ctx])
    proof = c.get("implementation_proof", {})
    kind = proof.get("backend", "selected_io")
    if "selector" in proof:
        actual = digest(["llmlang-errno-context/v1", actual, proof["query_hash"]])
        kind = "errno"
    elif caller in report.get("stdio_entry", {}):
        info = report["stdio_entry"][caller]
        actual = digest(["llmlang-hosted-stdio-call-context/v1", actual,
                         info["query_hash"], info["native"]["query_hash"]])
        if "binding" in proof:
            kind = "numeric_io"
    elif kind == "checked_literal_write":
        actual = digest(["llmlang-write-loop-context/v1", actual, proof["query_hash"]])
    elif kind.startswith("checked_bootstrap"):
        assert proof["obligation_hash"] == row["obligationHash"]
        query = report[kind.removeprefix("checked_").removesuffix("_tail")][caller]["native"]["source_query_hash"]
        actual = digest(["llmlang-bootstrap-stdio-forward-obligation/v1", c["call_site"], actual, query])
    assert actual == row["verificationContextHash"], (kind, c["qualified_interface"], actual)
    return kind


def current(v, post):
    runs = post["verification_runs"]
    obligations = post["verification_obligations"]
    result = defaultdict(list)
    for key in v.get("run_ids", []):
        run = runs[key]
        assert key == run["runId"]
        h = run["obligationHash"]
        assert obligations[h]["obligationHash"] == h
        result[h].append(run["status"])
    return result


def arithmetic(c, fresh, post, runs):
    checks = c["implementation_proof"]["checks"]
    assert len(checks) == 2 and {x["kind"] for x in checks} == {"body_conformance", "public_refinement"}
    evidence = []
    for x in checks:
        assert x["implementation_hash"] == c["impl_hash"] and x["contract_hash"] == c["required_contract_hash"]
        assert x["status"] == "VERIFIED" and x["specializations"]
        assert x in fresh["report"]["report"]["generic_arithmetic_checks"]
        hashes = [h for h, row in post["verification_obligations"].items()
                  if row["callerImplHash"] == c["impl_hash"] and row["kind"] == x["kind"]
                  and row.get("publicContractHash", c["required_contract_hash"]) == c["required_contract_hash"]
                  and runs.get(h) == ["VERIFIED"]]
        assert len(hashes) == 1, hashes
        evidence.append((hashes[0], digest(x)))
    return [list(item) for item in sorted(evidence)]


def pending(raw, v, runs):
    report = v["report"]["report"]
    assert report["process_status"] == "NOT_RUN" and not v["report"]["ok"]
    cases = report["process_cases"]
    t = raw["tables"]
    keys = set()
    for x in cases:
        key = x["contract_hash"] + ":" + x["rule_hash"]
        rule = t["contract_rules"][key]
        assert x["implementation_hash"] in selected(raw)["implementations"]
        assert rule["kind"] == "process_case" and rule["predicate"]["process"]["id"] == x["case"]["id"]
        keys.add(key)
    assert len(keys) == len(cases) == sum(status == ["NOT_RUN"] for status in runs.values())
    history = Counter(run["status"] for run in t["verification_runs"].values()
                      if runs.get(run["obligationHash"]) == ["NOT_RUN"])
    return dict(formal=report["formal_status"], rules=sorted(keys), history=history,
                obligations=sorted(h for h, status in runs.items() if status == ["NOT_RUN"]))


def coverage(data, directory, store):
    baseline = audit(data, directory, store)
    assert baseline == json.loads((DRAFT / "reports/implementation-074-wave9-dependencies.json").read_bytes())
    roots, posts, fresh, groups = {}, {}, {}, {}
    for group, paths in families(data).items():
        for path in paths:
            groups[path] = group
            base = directory / group / store / Path(path).name
            raw = json.loads(base.with_suffix(".json").read_bytes())
            v = None
            if baseline["selections"][path]["current"]["status"] != "stored_only":
                v = json.loads(base.with_suffix(".verify").read_bytes())
                posts[path] = json.loads(base.with_suffix(".post").read_bytes())
                fresh[path] = current(v, posts[path])
            roots[path] = raw, v
    owners = {id(raw): path for path, (raw, _) in roots.items()}
    ledger, cases, kinds = defaultdict(list), {}, Counter()
    arithmetic_proofs = {}
    for path, (raw, v) in roots.items():
        if not v:
            continue
        providers = closure(data, roots, path, groups[path])
        report = v["report"]["report"]
        if report["status"] == "PROCESS_CASES_PENDING":
            cases[path] = pending(raw, v, fresh[path])
        for h, row in missing(raw["tables"]).items():
            check_hash(h, row)
            assert posts[path]["verification_obligations"][h] == row and h not in fresh[path]
            caller, callee, req = row["callerImplHash"], row["calleeImplHash"], row["callerRequiredContractHash"]
            assert caller in selected(raw)["implementations"]
            matches = [c for c in v["dependency_upgrade"]["checks"] if c["caller_package"] == raw["name"]
                       and (c["caller_impl_hash"], c["impl_hash"], c["required_contract_hash"]) == (caller, callee, req)]
            evidence = []
            if not matches:
                cleanup = report["file_cleanup"][caller]
                proof = cleanup["provider"]["call_compatibility"]
                assert proof["obligation_hash"] == h and proof["status"] == "CHECKED_CONDITIONAL"
                provider = providers[cleanup["retained_import"]["version"]]
                assert req == EMPTY == provider["tables"]["functions"][callee]["providedContractHash"]
                kind = "cleanup"
                evidence.append(digest(cleanup))
            for c in matches:
                kind = check_context(raw, c, report, row)
                provider = providers[c["candidate_version"]]
                evidence.append(c["verification_context_hash"])
                if req != EMPTY:
                    assert kind == "generic_arithmetic"
                    p = owners[id(provider)]
                    pair = arithmetic(c, roots[p][1], posts[p], fresh[p])
                    arithmetic_proofs.setdefault(p, {})[callee] = pair
                    evidence.append(digest(pair))
            assert callee in selected(provider)["implementations"]
            rule_rows = [x for x in provider["tables"]["contract_rules"].values() if x["contractHash"] == req]
            assert not any(x["kind"] == "requires" for x in rule_rows)
            assert bool(rule_rows) == (req != EMPTY)
            kinds[kind] += 1
            ledger[path].append([h, kind, digest(sorted(evidence))])
        ledger[path].sort()
    result = summarize(directory, store, ledger, cases, kinds, roots, posts, fresh)
    result["provider_pairs"] = arithmetic_proofs
    return result


def summarize(directory, store, ledger, cases, kinds, roots, posts, fresh):
    path = "examples/profiles/linux-x86_64/0003-calculator"
    provider = "packages/profiles/linux-examples/stdlib"
    raw, v = roots[path]
    x = next(c for c in v["dependency_upgrade"]["checks"] if c["caller_package"] == raw["name"]
             and c.get("implementation_proof", {}).get("backend") == "generic_arithmetic")
    row, = [r for r in missing(raw["tables"]).values() if r["calleeImplHash"] == x["impl_hash"]]
    refused(check_hash, row["obligationHash"], dict(row, verificationContextHash="0" * 64))
    refused(check_context, raw, dict(x, candidate_imports={}), v["report"]["report"], row)
    refused(arithmetic, x, roots[provider][1], posts[provider], {})
    refused(pending, raw, v, {})
    cache = {}
    for p in (provider, path):
        name = Path(p).name
        b = directory / "linux-examples" / store / (name + ".repeat")
        replay = json.loads(b.read_bytes())
        original = roots[p][1]
        gate = replay["dependency_upgrade"]
        assert gate["ok"] and not gate["failures"]
        # Later imports add reverse dependents to the provider workspace.
        assert all(c in gate["checks"] for c in original["dependency_upgrade"]["checks"])
        for field in ("status", "process_cases", "generic_arithmetic_checks"):
            assert replay["report"]["report"].get(field) == original["report"]["report"].get(field)
        counters = replay["cache_stats"]["verification_runs"]
        cache[name] = {k: counters[k] for k in ("certificates_rechecked", "package_solver_checks_avoided")}
    rows = [tuple(row) for entries in ledger.values() for row in entries]
    assert len(rows) == 178 and len(cases) == 9
    return dict(wave=WAVE, calls=len(rows), obligations=len({h for h, _, _ in rows}),
                exact_contexts=len(set(rows)), kinds=kinds, cache=cache, pending=cases,
                process_obligations=len({h for item in cases.values() for h in item["obligations"]}),
                process_rules=len({h for item in cases.values() for h in item["rules"]}),
                selections={p: entries for p, entries in ledger.items() if entries})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("draft", type=Path)
    args = parser.parse_args()
    data = inventory(args.draft)
    with TemporaryDirectory() as tmp:
        directory = Path(tmp)
        stores = ("file", "sqlite")

        def replay(group, paths, store):
            capture(args.binary, args.draft, directory, group, paths, data, store)
            if group != "darwin":
                snapshot(args.binary, directory, group, paths, store)

        with ThreadPoolExecutor(4) as pool:
            jobs = [pool.submit(replay, group, paths, store)
                    for group, paths in families(data).items() for store in stores]
            for job in jobs:
                job.result()
        expected = DRAFT / "reports/implementation-074-wave9-call-coverage.json"
        for store in stores:
            result = coverage(data, directory, store)
            assert result == json.loads(expected.read_bytes())
            print(store, digest(result))


if __name__ == "__main__":
    main()
