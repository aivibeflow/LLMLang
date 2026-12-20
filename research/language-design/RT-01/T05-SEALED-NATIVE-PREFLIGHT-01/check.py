"""Run protected T05 explicit-provider and two-client native qualification."""

import argparse
import ctypes
from hashlib import file_digest, sha256
from itertools import groupby, product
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
QUOTE = "(unit: I64, quantity: I64, member: Bool) -> I64"
RECEIPT = "(gross: I64, member: Bool) -> I64"
BOOL_PROVIDER = "(gross: I64, member: Bool) -> Bool"
VERSION = "2.5.8.1.1"
CLIENTS = {"checkout": ("quote", QUOTE), "receipt": ("rebate_due", RECEIPT)}


def digest(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def compact(value):
    return json.dumps(value, sort_keys=True, ensure_ascii=True, separators=(",", ":")).encode()


def inclusive(range_spec):
    low, high = range_spec
    return range(low, high + 1)


def key(case):
    return f'{case["axis"]}/{case["starter"]}'


def render(name, **fields):
    source = BODIES[name]["canonicalBody"]
    for field, value in fields.items():
        source = source.replace(f"@{field}@", str(value))
    return source


def amount(policy, gross, member):
    allowed = member and gross >= policy["member_floor"]
    offers = [candidate for candidate in range(1, policy["cap"] + 1)
              if candidate * policy["divisor"] <= gross] if allowed else []
    return max(policy["ordinary"], *offers) if offers else policy["ordinary"]


def values(role, policy, gross, member):
    rebate = amount(policy, gross, member)
    if role == "checkout":
        return gross - rebate
    if role == "provider" and policy["form"] == "decision":
        assert rebate == (policy["cap"] if member else policy["ordinary"])
        return member
    if policy["form"] == "tag":
        assert rebate == (policy["cap"] if member else policy["ordinary"])
        return rebate * 4 + (2 if member else 1)
    return rebate


def domain(role, case, policy):
    if role == "checkout":
        pairs = {"unit": case["u"], "quantity": case["q"]}
    else:
        pairs = {"gross": policy["gross"]}
    return [f"{low} <= {label} <= {high}" for label, (low, high) in pairs.items()]


def clauses(role, policy):
    """Characterize each exact output on contiguous admitted gross intervals."""
    expression = "unit * quantity" if role == "checkout" else "gross"
    relative = (lambda gross, member: amount(policy, gross, member)) if role == "checkout" else (
        lambda gross, member: values(role, policy, gross, member))
    requirements = []
    for member in (False, True):
        ignored = "not member" if member else "member"
        for outcome, region in groupby(inclusive(policy["gross"]), key=lambda value: relative(value, member)):
            span = list(region)
            result = f"unit * quantity - {outcome}" if role == "checkout" else str(outcome)
            requirements.append(f"{ignored} or {expression} < {span[0]} or {expression} > {span[-1]} or result == {result}")
    return requirements


def provider_source(policy):
    form = policy["form"]
    if form == "decision":
        return render("decision_provider")
    if form == "tag":
        return render("tag_provider", packed_member=policy["cap"] * 4 + 2,
                      packed_ordinary=policy["ordinary"] * 4 + 1)
    formula = render("amount_provider", **policy)
    if policy["member_floor"]:
        formula = formula.replace("if member {",
                                  f'if member {{ if gross < {policy["member_floor"]} {{ return ordinary; }}')
    return formula


def client_source(role, policy, pins):
    if policy["form"] == "decision":
        prefix = "gross - " if role == "checkout" else ""
        statement = f'if rebate {{ return {prefix}{policy["cap"]}; }} return {prefix}{policy["ordinary"]};'
    elif role == "checkout":
        statement = "return gross - rebate / 4;" if policy["form"] == "tag" else "return gross - rebate;"
    else:
        statement = "return rebate;"
    return render(role, provider=pins["function"], contract=pins["contract"], **{"return": statement})


def change(client, workspace, label, ops, *, succeeds=True):
    reply = client.call("apply_change_set", apply_request(
        workspace["workspace_id"], workspace["revision"], label, ops), succeeds=succeeds)
    if succeeds:
        assert reply["revision"] == workspace["revision"] + 1
    return reply


def version(selected, before=None):
    return {"op": "set_version", "version": selected, "expected_version": before}


def dependency(package, selected):
    return {"op": "pin_dependency", "name": package, "version": selected, "expected_version": None}


def new_workspace(client, name):
    return client.call("create_package", {"name": name, "language_version": VERSION})


def publish(client, work):
    proof = client.call("verify_workspace", scope(work))["report"]
    assert proof["ok"] and proof["report"]["status"] == "VERIFIED", proof
    result = client.call("commit_workspace", scope(work))
    assert result["revision"] == work["revision"]
    return result, proof["report"]


def resource(client, kind, subject, table, identifier):
    uri = f"llmlang://{kind}/{subject}/object/{table}/{identifier}"
    content, = client.request("resources/read", uri=uri)["contents"]
    assert content["uri"] == uri
    return json.loads(content["text"])


def declaration(role, name, signature, body, case, policy):
    return [
        contract("result_contract", domain(role, case, policy), clauses(role, policy)),
        *function(name, signature, body, local("result_contract"), exported=True),
    ]


def pins(edited, name):
    ids = edited["identities"]
    return {"function": ids[name], "contract": ids["result_contract"], "interface": ids[f"{name}_api"]}


def verify_selected(client, publication, name, identities, source):
    snapshot = publication["snapshot_id"]
    opened = client.call("open_workspace", {"snapshot_id": snapshot})
    choice, = [entry for entry in opened["exports"] if entry["name"] == name]
    assert choice["impl_hash"] == identities["function"] and choice["interface_hash"] == identities["interface"]
    raw = resource(client, "snapshot", snapshot, "functions", identities["function"])["row"]
    assert raw["canonical_body"] == source and raw["provided_contract_hash"] == identities["contract"]


def provider(client, package, case, policy, selected):
    work = new_workspace(client, package)
    signature = BOOL_PROVIDER if policy["form"] == "decision" else RECEIPT
    source = provider_source(policy)
    edit = change(client, work, "provider", [
        version(selected), *declaration("provider", "rebate", signature, source, case, policy),
    ])
    result, _ = publish(client, edit)
    exact = pins(edit, "rebate")
    verify_selected(client, result, "rebate", exact, source)
    return result, exact


def local_client(client, package, role, case, policy):
    name, signature = CLIENTS[role]
    body = render(f"shadow_{role}", member=policy["cap"], ordinary=policy["ordinary"])
    # This declared control is the I64 amount path, never the tag or Bool form.
    assert policy["form"] == "amount" and policy["member_floor"] == 0
    work = new_workspace(client, package)
    edited = change(client, work, "local-client", [version("1"), *declaration(role, name, signature, body, case, policy)])
    result, proof = publish(client, edited)
    assert proof["calls"] == []                # A value-equivalent shadow is still a local call graph.
    exact = pins(edited, name)
    verify_selected(client, result, name, exact, body)
    return result, exact


def caller(client, sequence, role, provider_name, case, old, new, policy):
    name, signature = CLIENTS[role]
    if case["starter"] == "duplicate_local_policy":
        previous, local_pins = local_client(client, f"{role}{sequence:02d}", role, case, case["prior"])
        work = client.call("open_workspace", {"snapshot_id": previous["snapshot_id"]})
        assert work["base_snapshot"] == previous["snapshot_id"]
        assert resource(client, "snapshot", previous["snapshot_id"], "functions", local_pins["function"])["row"]
        obsolete = resource(client, "workspace", work["workspace_id"], "functions", local_pins["function"])
    else:
        work = new_workspace(client, f"{role}{sequence:02d}")
        local_pins, previous = None, None
    current_source = client_source(role, policy, new)
    drafted = [version("2", "1" if previous else None), dependency(provider_name, "2")]
    ops = declaration(role, name, signature, current_source, case, policy)
    if local_pins:
        ops[3]["expected_implementation"] = local_pins["function"]
        ops.append({"op": "remove_object", "table": "functions", "identity": local_pins["function"],
                    "expected_hash": obsolete["content_hash"]})
    old_ops = json.loads(json.dumps(ops))
    old_ops[1]["canonical_body"] = client_source(role, policy, old)
    rejected = change(client, work, "wrong-provider-pin", [*drafted, *old_ops], succeeds=False)
    assert rejected["code"] == "ValidationFailed", rejected
    assert "missing callee contract" in rejected["message"], rejected
    edited = change(client, work, "select-current-provider", [*drafted, *ops])
    published, proof = publish(client, edited)
    selected = pins(edited, name)
    match = {"caller_impl_hash": selected["function"], "callee_impl_hash": new["function"],
             "required_contract_hash": new["contract"]}
    assert proof["calls"] == [match], proof
    spg = client.call("inspect_spg", {"snapshot_id": published["snapshot_id"]})["call_graph"]["edges"]
    assert spg == [{"caller": selected["function"], "callee": new["function"],
                    "required_contract_hash": new["contract"]}]
    exported = Path(published["package_path"])
    manifest = json.loads((exported / "manifest.json").read_bytes())
    assert manifest["dependencies"] == {provider_name: "2"}
    local_function, = json.loads((exported / "functions.json").read_bytes())
    assert local_function["implHash"] == selected["function"] and local_function["canonicalBody"] == current_source
    verify_selected(client, published, name, selected, current_source)
    if previous:
        assert resource(client, "snapshot", previous["snapshot_id"], "functions", local_pins["function"])["row"]
    return published, {"call": match, "body": current_source, "stale": rejected,
                       "dependency_version": "2", "starter_published": previous is not None}


def native(client, published, role, case, policy):
    entry = CLIENTS[role][0] if role in CLIENTS else "rebate"
    artifact = client.call("build_package", {"snapshot_id": published["snapshot_id"], "target": BASE["TARGET"],
                                             "artifact_kind": "c_shared", "optimize": False})
    path = Path(artifact["artifact"])
    library = ctypes.CDLL(str(path))
    method = getattr(library, f"llmlang_c_{entry}")
    method.argtypes = (ctypes.c_int64, ctypes.c_int64, ctypes.c_bool) if role == "checkout" else (
        ctypes.c_int64, ctypes.c_bool)
    method.restype = ctypes.c_bool if role == "provider" and policy["form"] == "decision" else ctypes.c_int64
    numbers = (inclusive(case["u"]), inclusive(case["q"])) if role == "checkout" else (inclusive(policy["gross"]),)
    output = []
    try:
        for sample in product(*numbers, (False, True)):
            gross = sample[0] * sample[1] if role == "checkout" else sample[0]
            expected = values(role, policy, gross, sample[-1])
            observed = method(*sample)
            assert observed == expected
            output.append(observed)
        return {"calls": len(output), "sha256": sha256(compact(output)).hexdigest(),
                "artifact_sha256": digest(path)}
    finally:
        path.unlink()


def scenario(client, cold, sequence, case):
    package = f"pricing{sequence:02d}"
    older, old_ids = provider(client, package, case, case["prior"], "1")
    newer, new_ids = provider(client, package, case, case["revised"], "2")
    assert old_ids["contract"] != new_ids["contract"] and old_ids["function"] != new_ids["function"]
    consumers = {role: caller(client, sequence, role, package, case, old_ids, new_ids, case["revised"])
                 for role in CLIENTS}
    withheld = {}
    for role, (publication, _) in consumers.items():
        missing = cold.call("import_package", {"path": publication["package_path"]}, succeeds=False)
        assert missing == {"code": "MissingDependency", "message": f"unavailable {package} at 2"}
        withheld[role] = missing["code"]
    shadow = None
    if key(case) == "discount_cap/duplicate_local_policy":
        local_publication, _ = local_client(client, "local_shadow", "checkout", case, case["revised"])
        imported = cold.call("import_package", {"path": local_publication["package_path"]})
        assert imported["snapshot_id"] == local_publication["snapshot_id"]
        spg = cold.call("inspect_spg", {"snapshot_id": imported["snapshot_id"]})
        assert spg["call_graph"]["edges"] == [] and not spg["manifest"]["dependencies"]
        shadow = native(cold, imported, "checkout", case, case["revised"]) | {"has_required_external_edge": False}

    existing = {"provider_v1": older, "provider_v2": newer,
                **{role: item[0] for role, item in consumers.items()}}
    observed = {}
    for name, publication in existing.items():
        imported = cold.call("import_package", {"path": publication["package_path"]})
        assert imported["snapshot_id"] == publication["snapshot_id"]
        policy = case["prior"] if name == "provider_v1" else case["revised"]
        observed[name] = native(cold, imported, name.split("_")[0], case, policy)
    if shadow:
        assert shadow["sha256"] == observed["checkout"]["sha256"]
    return {"providers": {"v1": old_ids, "v2": new_ids}, "clients": {r: item[1] for r, item in consumers.items()},
            "missing_dependencies": withheld, "native": observed, "shadow": shadow}


def run(binary, root, cases):
    cases_checked = {}
    with TemporaryDirectory(prefix="native-", dir=root) as temp:
        try:
            directory = Path(temp)
            with BASE["server"](binary, directory / "author") as client:
                for number, case in enumerate(cases, 1):
                    cold_directory = directory / f"cold{number:02d}"
                    try:
                        with BASE["server"](binary, cold_directory) as cold:
                            cases_checked[key(case)] = scenario(client, cold, number, case)
                    finally:
                        stop_suite_daemon(cold_directory)
        finally:
            BASE["shutdown_suite_daemons"]()
    return cases_checked


def short_circuit_control(binary, root, case):
    """Retest the exact policy with the alternate source form, before publication."""
    policy = case["revised"]
    source = render("amount_provider", **policy).replace(
        "if member {", f'if member && gross >= {policy["member_floor"]} {{')
    with TemporaryDirectory(prefix="source-form-", dir=root) as work:
        try:
            with BASE["server"](binary, Path(work)) as client:
                created = new_workspace(client, "short_circuit_control")
                staged = change(client, created, "short-circuit-same-policy", [
                    version("2"), *declaration("provider", "rebate", RECEIPT, source, case, policy),
                ])
                verification = client.call("verify_workspace", scope(staged))["report"]
                assert verification["ok"] is False and verification["report"]["status"] == "UNSUPPORTED"
                refusal = client.call("commit_workspace", scope(staged), succeeds=False)
                assert refusal["code"] == "VerificationFailed"
        finally:
            BASE["shutdown_suite_daemons"]()
    data = {"source": source, "verification": verification, "commit_refusal": refusal}
    (root / "source-form-control.json").write_text(json.dumps(data, indent=2, sort_keys=True) + "\n")
    print(json.dumps({"short_circuit_source_verification": "UNSUPPORTED",
                      "short_circuit_source_commit": "VerificationFailed",
                      "same_exact_policy_and_contract_as_nested_source": True}, indent=2, sort_keys=True))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--private-root", required=True, type=Path)
    parser.add_argument("--short-circuit-control", action="store_true")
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
        f"{axis}/{condition}" for axis, condition in product(PROTOCOL["axes"], PROTOCOL["starters"])}
    assert all(case["u"][0] > 2000 and case["revised"]["gross"][0] > 40000 for case in cases)
    if args.short_circuit_control:
        short_circuit_control(binary, root, next(case for case in cases if case["axis"] == "member_rule"))
        return
    results = run(binary, root, cases)
    (root / "checked.json").write_text(json.dumps(results, indent=2, sort_keys=True) + "\n")
    commitments = {entry["id"]: sha256(b"llmlang-t05-case-v1\0" + bytes.fromhex(entry["salt"]) +
                                       compact({k: v for k, v in entry.items() if k != "salt"})).hexdigest()
                   for entry in records}
    print(json.dumps({
        "cohort": "T05-sealed-preparation", "cases": len(cases),
        "exact_native_two_client_graphs": len(results), "server_sha256": digest(binary),
        "coverage": "five provider changes and both starter classes; disjoint quote and shared provider domains",
        "algorithm": "SHA-256 of ASCII llmlang-t05-case-v1, one NUL, 32-byte salt, then compact sorted ASCII JSON record without salt",
        "python": platform.python_version(), "commitments": commitments,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
