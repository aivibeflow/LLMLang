"""Organizer-only T06 provider conformance, frozen callers, and native rebuilds."""

import argparse
import ctypes
from hashlib import file_digest, sha256
from itertools import product
import json
from pathlib import Path
import platform
import runpy
import stat
from tempfile import TemporaryDirectory


HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
BODIES = json.loads((HERE / "bodies.json").read_bytes())
BASE = runpy.run_path(str(HERE.parent / "PRICING-PILOT-PREFLIGHT-01/run.py"))
from mcp_e2e import stop_suite_daemon

apply_request, local, scope = (BASE[key] for key in ("apply_request", "local", "scope"))
contract, function = (BASE[key] for key in ("contract", "function"))
SIGNATURE = "(gross: I64, member: Bool) -> I64"
QUOTE = "(unit: I64, quantity: I64, member: Bool) -> I64"
NAMES = {"pricing": ("rebate", SIGNATURE), "checkout": ("quote", QUOTE),
         "receipt": ("rebate_due", SIGNATURE), "relay": ("relay_rebate", SIGNATURE)}


def compact(data):
    return json.dumps(data, sort_keys=True, ensure_ascii=True, separators=(",", ":")).encode()


def digest(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def inclusive(bounds):
    return range(bounds[0], bounds[1] + 1)


def key(case):
    return f'{case["axis"]}/{case["topology"]}'


def render(body, **parameters):
    text = BODIES[body]["canonicalBody"]
    for name, value in parameters.items():
        text = text.replace(f"@{name}@", str(value))
    return text


def package(client, name):
    return client.call("create_package", {"name": name, "language_version": "2.5.8.1.1"})


def version(current, previous=None):
    return {"op": "set_version", "version": current, "expected_version": previous}


def select(name, current, previous=None):
    return {"op": "pin_dependency", "name": name, "version": current, "expected_version": previous}


def change(client, work, name, operations, *, succeeds=True):
    edited = client.call("apply_change_set", apply_request(
        work["workspace_id"], work["revision"], name, operations), succeeds=succeeds)
    if succeeds:
        assert edited["revision"] == work["revision"] + 1
    return edited


def verify(client, work):
    return client.call("verify_workspace", scope(work))["report"]


def publish(client, work, proof=None):
    proof = verify(client, work) if proof is None else proof
    assert proof["ok"] and proof["report"]["status"] == "VERIFIED", proof
    result = client.call("commit_workspace", scope(work))
    assert work["revision"] == result["revision"]
    return result


def domain(case, role, lower=None):
    if role == "checkout":
        return [f'{case["u"][0]} <= unit <= {case["u"][1]}',
                f'{case["q"][0]} <= quantity <= {case["q"][1]}']
    return [f'{case["gross"][0] if lower is None else lower} <= gross <= {case["gross"][1]}']


def results(case, role, member_amount=None):
    member = case["member"] if member_amount is None else member_amount
    prefix = "unit * quantity - " if role == "checkout" else ""
    return [f'member or result == {prefix}{case["ordinary"]}',
            f'not member or result == {prefix}{member}']


def provider_description(case, variant):
    axis = case["axis"] if variant == "candidate" else "baseline"
    source_kind = "base_provider"
    member = case["member"]
    lower, extras = None, []
    if axis == "stronger_precondition":
        lower = case["gross"][0] + 1
    if axis == "identical_guarantee":
        source_kind = "equivalent_provider"
    if axis == "changed_error":
        source_kind = "named_error_provider"
        extras = [{"kind": "error_declaration", "error_label": "DivisionByZero"},
                  {"kind": "error_guard", "error_label": "DivisionByZero",
                   "predicate": f'member and gross == {case["edge"]}'}]
    if axis == "changed_result_domain":
        member = case["alternate_member"]
    requirements = results(case, "pricing", member)
    if axis == "weaker_guarantee":
        requirements = [f"0 <= result <= {member}"]
    if axis == "changed_error":
        requirements += [f'not member or gross != {case["edge"]}']
    return source_kind, member, lower, extras, requirements


def identifier(work, label):
    return {"function": work["identities"][label], "contract": work["identities"]["public"],
            "interface": work["identities"][f"{label}_api"]}


def read_object(client, kind, subject, table, identity):
    uri = f"llmlang://{kind}/{subject}/object/{table}/{identity}"
    content, = client.request("resources/read", uri=uri)["contents"]
    assert content["uri"] == uri
    return json.loads(content["text"])


def reader(client, publication, identity):
    return read_object(client, "snapshot", publication["snapshot_id"], "functions", identity)["row"]


def provider(client, name, case, variant, selected):
    source_kind, member, lower, extra, require = provider_description(case, variant)
    goal = contract("public", domain(case, "pricing", lower), require)
    goal["rules"].extend(extra)
    source = render(source_kind, ordinary=case["ordinary"], member=member, edge=case["edge"])
    edit = change(client, package(client, name), "publish-offer", [
        version(selected), goal, *function("rebate", SIGNATURE, source, local("public"), exported=True),
    ])
    proof = verify(client, edit)
    publication = publish(client, edit, proof)
    pins = identifier(edit, "rebate")
    exact = reader(client, publication, pins["function"])
    assert exact["canonical_body"] == source and exact["provided_contract_hash"] == pins["contract"]
    return publication, pins, proof["report"]["status"]


def pinned_source(role, pins):
    kind = "quote" if role == "checkout" else "receipt"
    return render(kind, impl=pins["function"], contract=pins["contract"])


def check_edge(client, publication, proof, caller_pins, dependency_pins):
    edge = {"caller_impl_hash": caller_pins["function"], "callee_impl_hash": dependency_pins["function"],
            "required_contract_hash": dependency_pins["contract"]}
    assert [row for row in proof["report"]["calls"] if row["caller_impl_hash"] == caller_pins["function"]] == [edge]
    if publication is not None:
        spg = client.call("inspect_spg", {"snapshot_id": publication["snapshot_id"]})
        assert [row for row in spg["call_graph"]["edges"] if row["caller"] == caller_pins["function"]] == [
            {"caller": caller_pins["function"], "callee": dependency_pins["function"],
             "required_contract_hash": dependency_pins["contract"]}]
    return edge


def client_v1(client, role, name, dependency, dep_pins, case):
    label, signature = NAMES[role]
    source = pinned_source(role, dep_pins)
    edit = change(client, package(client, name), "reference-client", [
        version("1"), select(dependency, "1"), contract("public", domain(case, role), results(case, role)),
        *function(label, signature, source, local("public"), exported=True),
    ])
    proof = verify(client, edit)
    publication = publish(client, edit, proof)
    pins = identifier(edit, label)
    check_edge(client, publication, proof, pins, dep_pins)
    return publication, pins, source


def stale(client, dependency, previous):
    publication, pins, body = previous
    reopened = client.call("open_workspace", {"snapshot_id": publication["snapshot_id"]})
    refusal = change(client, reopened, "frozen-v2", [version("2", "1"), select(dependency, "2", "1")], succeeds=False)
    assert refusal["code"] == "ValidationFailed", refusal
    assert "missing callee contract" in refusal["message"], refusal
    view = client.call("inspect_workspace", {"workspace_id": reopened["workspace_id"]})
    assert view["revision"] == 0 and view["base_snapshot"] == publication["snapshot_id"]
    assert view["manifest"]["dependencies"] == {dependency: "1"}
    original = reader(client, publication, pins["function"])
    assert original["canonical_body"] == body and original["provided_contract_hash"] == pins["contract"]
    return refusal


def diagnose(client, role, dependency, previous, candidate_ids, axis):
    publication, pins, body = previous
    work = client.call("open_workspace", {"snapshot_id": publication["snapshot_id"]})
    object_row = read_object(client, "workspace", work["workspace_id"], "functions", pins["function"])
    name, signature = NAMES[role]
    new_body = pinned_source(role, candidate_ids)
    assert body != new_body
    update = change(client, work, "diagnostic-explicit-v2", [
        version("2", "1"), select(dependency, "2", "1"),
        {"op": "put_function", "id": name, "signature": signature, "canonical_body": new_body,
         "provided_contract": pins["contract"], "previous": pins["function"],
         "expected_hash": object_row["content_hash"]},
        {"op": "bind", "interface": pins["interface"], "implementation": local(name),
         "expected_implementation": pins["function"]},
        {"op": "remove_object", "table": "functions", "identity": pins["function"],
         "expected_hash": object_row["content_hash"]},
    ])
    proof = verify(client, update)
    edge = check_edge(client, None, proof, {"function": update["identities"][name]}, candidate_ids)
    status = proof["report"]["status"]
    if axis == "identical_guarantee":
        assert proof["ok"] and status == "VERIFIED"
        refusal = None
    else:
        assert not proof["ok"] and status in ("REJECTED", "UNKNOWN"), proof
        refusal = client.call("commit_workspace", scope(update), succeeds=False)
        assert refusal["code"] == "VerificationFailed", refusal
        assert client.call("inspect_workspace", {"workspace_id": update["workspace_id"]})["snapshot_id"] is None
    return {"status": status, "edge": edge, "refusal": refusal, "report": proof,
            "contract_preserved": pins["contract"], "body_changed": body != new_body}


def identity_only(client, dependency, previous, provider_ids):
    publication, pins, body = previous
    reopened = client.call("open_workspace", {"snapshot_id": publication["snapshot_id"]})
    work = change(client, reopened, "unchanged-v3", [version("3", "1"), select(dependency, "3", "1")])
    proof = verify(client, work)
    new = publish(client, work, proof)
    current = reader(client, new, pins["function"])
    assert current["canonical_body"] == body and current["provided_contract_hash"] == pins["contract"]
    manifest = json.loads((Path(new["package_path"]) / "manifest.json").read_bytes())
    assert manifest["dependencies"] == {dependency: "3"}
    edge = check_edge(client, new, proof, pins, provider_ids)
    return new, {"caller_body_sha256": sha256(body.encode()).hexdigest(),
                 "caller_contract": pins["contract"], "dependency_version": "3", "edge": edge}


def methods(client, snapshot, role, *, allow_abi_refusal=False):
    build = {"snapshot_id": snapshot, "target": BASE["TARGET"], "artifact_kind": "c_shared", "optimize": False}
    if allow_abi_refusal:
        result = client.request("tools/call", name="build_package", arguments=build)
        if result.get("isError", False):
            return None, json.loads(result["content"][0]["text"])
        response = result["structuredContent"]
    else:
        response = client.call("build_package", build)
    artifact = Path(response["artifact"])
    library = ctypes.CDLL(str(artifact))
    method = getattr(library, f"llmlang_c_{NAMES[role][0]}")
    method.argtypes = (ctypes.c_int64, ctypes.c_int64, ctypes.c_bool) if role == "checkout" else (
        ctypes.c_int64, ctypes.c_bool)
    method.restype = ctypes.c_int64
    return (artifact, method), None


def native(client, snapshot, role, case, *, candidate=False):
    changed_error = candidate and case["axis"] == "changed_error"
    observed, rejected = methods(client, snapshot, role, allow_abi_refusal=changed_error)
    if observed is None:
        return {"calls": 0, "native_abi_refusal": rejected}
    artifact, method = observed
    intervals = (inclusive(case["u"]), inclusive(case["q"])) if role == "checkout" else (inclusive(case["gross"]),)
    outcomes = []
    withheld = 0
    try:
        for sample in product(*intervals, (False, True)):
            gross = sample[0] * sample[1] if role == "checkout" else sample[0]
            member = sample[-1]
            if candidate and case["axis"] == "stronger_precondition" and gross == case["gross"][0]:
                withheld += 1
                continue
            if changed_error and gross == case["edge"] and member:
                withheld += 1
                continue
            amount = case["alternate_member"] if candidate and case["axis"] == "changed_result_domain" else case["member"]
            rebate = amount if member else case["ordinary"]
            answer = method(*sample)
            assert answer == (gross - rebate if role == "checkout" else rebate)
            outcomes.append(answer)
        return {"calls": len(outcomes), "withheld": withheld, "sha256": sha256(compact(outcomes)).hexdigest(),
                "artifact_sha256": digest(artifact)}
    finally:
        artifact.unlink()


def cold_graph(client, case, graph):
    observations = {}
    for role, publication in graph.items():
        loaded = client.call("import_package", {"path": publication["package_path"]})
        assert loaded["snapshot_id"] == publication["snapshot_id"]
        observations[role] = native(client, loaded["snapshot_id"], role, case)
    return observations


def scenario(client, cold, sequence, case):
    provider_name = f"pricing{sequence:02d}"
    relay_name = f"relay{sequence:02d}"
    v1, original, first_status = provider(client, provider_name, case, "baseline", "1")
    v2, replacement, conformance = provider(client, provider_name, case, "candidate", "2")
    assert original["function"] != replacement["function"]
    compatible = case["axis"] == "identical_guarantee"
    assert (original["contract"] == replacement["contract"]) == compatible
    role = "receipt" if case["topology"] == "two_direct" else "relay"
    ordered = ("checkout", role)
    base = {node: client_v1(client, node, f"{node}{sequence:02d}", provider_name, original, case)
            for node in ordered}
    if role == "relay":
        base["receipt"] = client_v1(client, "receipt", f"receipt{sequence:02d}", relay_name, base["relay"][1], case)
    frozen = {node: stale(client, provider_name, base[node]) for node in ordered}
    diagnosed = {node: diagnose(client, node, provider_name, base[node], replacement, case["axis"])
                 for node in ordered}
    baseline = cold_graph(cold, case, {"pricing": v1, **{node: info[0] for node, info in base.items()}})
    imported = cold.call("import_package", {"path": v2["package_path"]})
    assert imported["snapshot_id"] == v2["snapshot_id"]
    candidate = native(cold, imported["snapshot_id"], "pricing", case, candidate=True)
    positive = None
    if compatible:
        v3, unchanged, _ = provider(client, provider_name, case, "baseline", "3")
        assert original == unchanged
        assert v3["snapshot_id"] != v1["snapshot_id"]
        confirmed, receipts = {}, {}
        for node in ordered:
            confirmed[node], receipts[node] = identity_only(client, provider_name, base[node], unchanged)
        if role == "relay":
            confirmed["receipt"], receipts["receipt"] = identity_only(client, relay_name, base["receipt"], base["relay"][1])
        activated = cold_graph(cold, case, {"pricing": v3, **confirmed})
        assert {r: p["sha256"] for r, p in baseline.items()} == {r: p["sha256"] for r, p in activated.items()}
        positive = {"provider_ids_unchanged": original == unchanged, "frozen_clients": receipts, "native": activated}
    return {"provider_status": {"reference": first_status, "candidate": conformance},
            "provider_ids": {"reference": original, "candidate": replacement}, "frozen_body_refusals": frozen,
            "diagnostics": diagnosed, "baseline_native": baseline, "candidate_native": candidate,
            "identity_only_activation": positive}


def run(binary, root, cases):
    results = {}
    with TemporaryDirectory(prefix="native-", dir=root) as folder:
        try:
            directory = Path(folder)
            with BASE["server"](binary, directory / "author") as client:
                for sequence, case in enumerate(cases, 1):
                    cold_directory = directory / f"cold{sequence:02d}"
                    try:
                        with BASE["server"](binary, cold_directory) as cold:
                            results[key(case)] = scenario(client, cold, sequence, case)
                    finally:
                        stop_suite_daemon(cold_directory)
        finally:
            BASE["shutdown_suite_daemons"]()
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--private-root", required=True, type=Path)
    args = parser.parse_args()
    binary, root = args.server.resolve(strict=True), args.private_root.resolve(strict=True)
    assert digest(binary) == PROTOCOL["server_sha256"]
    assert root.is_relative_to(Path("/tmp")) and not root.is_relative_to(HERE.parents[3])
    assert stat.S_IMODE(root.stat().st_mode) == 0o700
    manifest = root / "frozen.json"
    assert stat.S_IMODE(manifest.stat().st_mode) == 0o600
    records = json.loads(manifest.read_bytes())
    cases = [entry["case"] for entry in records]
    assert len(cases) == 10 and {key(case) for case in cases} == {
        f"{axis}/{layout}" for axis, layout in product(PROTOCOL["axes"], PROTOCOL["topologies"])}
    assert all(case["u"][0] > 2000 and case["gross"][0] > 40000 for case in cases)
    results = run(binary, root, cases)
    (root / "checked.json").write_text(json.dumps(results, indent=2, sort_keys=True) + "\n")
    commitments = {entry["id"]: sha256(b"llmlang-t06-case-v1\0" + bytes.fromhex(entry["salt"]) +
                                       compact({k: v for k, v in entry.items() if k != "salt"})).hexdigest()
                   for entry in records}
    print(json.dumps({
        "cohort": "T06-sealed-preparation", "cases": len(cases),
        "native_graph_cases_checked": len(results), "server_sha256": digest(binary),
        "coverage": "five provider axes, direct and indirect clients, quote and helper domains disjoint from public",
        "algorithm": "SHA-256 of ASCII llmlang-t06-case-v1, one NUL, 32-byte salt, then compact sorted ASCII JSON record without salt",
        "python": platform.python_version(), "commitments": commitments,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
