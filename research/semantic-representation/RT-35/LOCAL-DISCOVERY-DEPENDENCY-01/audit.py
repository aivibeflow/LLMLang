"""Audit captured discovery results against exact SPG binding and application rows."""
import argparse
from copy import deepcopy
import gzip
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]


def blob(revision, path):
    return subprocess.check_output(["git", "show", f"{revision}:{path}"], cwd=ROOT)


def contents(record):
    reply = record["reply"]
    if "structuredContent" in reply:
        return reply["structuredContent"]
    return json.loads(reply["content"][0]["text"])


def successful(record):
    return not record["reply"].get("isError", False)


def tool_surface(receipt):
    base = receipt["baseline"]
    server = blob(base, "draft/src/server/lib.rs").decode()
    daemon = blob(base, "draft/src/server/main.rs").decode()
    dispatch = server.split("    pub fn call(&mut self, tool:", 1)[1].split("    fn workspace(&self,", 1)[0]
    expected_names = set(re.findall(r'^\s*"([a-z_]+)" =>', dispatch, re.M))
    tools = {item["name"]: item for item in receipt["tools_list"]}
    assert tools.keys() == expected_names and len(tools) == len(receipt["tools_list"])
    lookup = tools["find_functions_by_parameter_types"]
    assert lookup["annotations"]["readOnlyHint"] is True
    assert set(lookup["inputSchema"]["properties"]) == {"scope", "parameters", "target", "limit", "cursor"}
    assert set(lookup["outputSchema"]["properties"]) == {"matches", "next_cursor"}
    assert lookup["outputSchema"]["required"] == ["matches"]
    apply = tools["apply_change_set"]["inputSchema"]["properties"]
    commit = tools["commit_workspace"]["inputSchema"]["properties"]
    assert set(apply) == {"workspace_id", "expected_revision", "idempotency_key", "operations"}
    assert set(commit) == {"workspace_id", "expected_revision", "run_process_cases"}
    operations = {item["properties"]["op"]["const"]: item
                  for item in apply["operations"]["items"]["oneOf"]}
    source = daemon.split("fn operation_schema()", 1)[1].split("fn change_set_schema()", 1)[0]
    assert operations.keys() == set(re.findall(r'\b(?:operation|put)\(\s*"([a-z_]+)"', source))
    assert set(operations["bind"]["required"]) == {"op", "interface", "implementation", "expected_implementation"}
    assert set(operations["bind"]["properties"]) == set(operations["bind"]["required"]) | {"arch", "os"}
    assert set(operations["pin_dependency"]["properties"]) == {"op", "name", "version", "expected_version"}
    return {"tools": sorted(tools), "operations": sorted(operations),
            "atomic_handoff_observations": 0, "discovery_read_only": True}


def contract(tables, pin):
    rules = [rule["predicate"]["expression"] for rule in tables["contract_rules"].values()
             if rule["contractHash"] == pin and rule["kind"] == "ensures"]
    assert len(rules) == 1
    return rules[0]


def literal(source):
    return int(re.fullmatch(r"\{\s*return\s+(\d+)i32\s*;\s*\}", source)[1])


def resolve(graph, version, plan, target, parameter):
    name = plan["provider"]
    assert graph["name"] == name and graph["version"] == version
    tables = graph["tables"]
    functions = tables["functions"]
    recognized = {literal(entry["canonicalBody"]): label for label, entry in plan["providers"].items()}
    assert sorted(literal(row["canonicalBody"]) for row in functions.values()) == sorted(recognized)
    signatures = {fn["functionSignatureHash"] for fn in functions.values()}
    assert len(signatures) == 1
    signatures_text = tables["function_signatures"]
    for fn in functions.values():
        label = recognized[literal(fn["canonicalBody"])]
        assert contract(tables, fn["providedContractHash"]) == plan["providers"][label]["ensures"]
    os, arch = target.rsplit("-", 1)
    active_version, = [key for key, row in tables["versions"].items() if row["version"] == version]
    raw = [row for row in tables["bindings"].values() if row["versionHash"] == active_version]
    slots = {short: [] for short in plan["rows"][version]}
    matches = []
    for short in slots:
        qualified = name + "." + short
        selected = [row for row in raw if tables["interfaces"][row["interfaceHash"]]["name"] == qualified]
        assert len({(row["arch"], row["os"]) for row in selected}) == len(selected)
        assert sorted([row["arch"], row["os"], recognized[literal(functions[row["implHash"]]["canonicalBody"])]]
                      for row in selected) == sorted(plan["rows"][version][short])
        assert selected
        for row in selected:
            fn = functions[row["implHash"]]
            provided = literal(fn["canonicalBody"])
            required = tables["interfaces"][row["interfaceHash"]]["publicContractHash"]
            predicate = contract(tables, required)
            assert predicate == plan["public"][version][short]
            _, operator, bound = predicate.split()
            assert (provided >= int(bound) if operator == ">=" else provided == int(bound))
            assert operator in (">=", "==")
            signature = signatures_text[fn["functionSignatureHash"]]["functionSignatureContent"]
            assert signature == plan["signature"]
            annotation = re.fullmatch(r"\([^:]+: ([A-Z0-9]+)\) -> I32", signature)[1]
            if row["arch"] in ("", arch) and row["os"] in ("", os) and annotation == parameter:
                slots[short].append({"package_name": name, "binding_version": version,
                                     "interface_name": qualified, "impl_hash": row["implHash"],
                                     "function_signature_hash": fn["functionSignatureHash"],
                                     "function_signature_content": signature, "contract_hash": required,
                                     "specificity": int(bool(row["arch"])) + int(bool(row["os"]))})
        if slots[short]:
            maximum = max(row["specificity"] for row in slots[short])
            best = [row for row in slots[short] if row["specificity"] == maximum]
            if len(best) == 1:
                matches.append({key: value for key, value in best[0].items() if key != "specificity"})
    return sorted(matches, key=lambda row: row["interface_name"]), slots


def audit(receipt):
    frozen = receipt["head"]
    base = receipt["baseline"]
    directory = HERE.relative_to(ROOT)
    plan = json.loads(blob(frozen, directory / "protocol.json"))
    assert plan["baseline"] == base
    for path, expected in receipt["input_sha256"].items():
        assert sha256(blob(frozen, directory / path)).hexdigest() == expected
    result = tool_surface(receipt)
    calls = {item["label"]: item for item in receipt["calls"]}
    assert len(calls) == len(receipt["calls"])
    if "interruption" in receipt:
        refused = calls["retained_app_build"]
        assert not successful(refused) and "error[E0308]" in contents(refused)["message"]
        assert "Result<i32, LlmlangError>" in contents(refused)["message"]
        return {"early_build_refusal": "E0308", "scope": "original source", "calls": len(calls)}
    get = lambda key: contents(calls[key])
    views = {version: get(f"provider_v{version}_graph") for version in plan["rows"]}
    for ver, graph in views.items():
        assert calls[f"provider_v{ver}_graph"]["arguments"] == {"snapshot_id": get(f"provider_v{ver}_commit")["snapshot_id"]}
        assert get(f"provider_v{ver}_verify")["report"]["report"]["status"] == "VERIFIED"
    assert get("retained_provider_v1") == views["1"]
    assert get("before_provider_edit") == get("after_provider_edit")
    assert get("v2_before_refusals") == get("v2_after_refusals")
    provider = plan["provider"]
    old = get("before_provider_edit")
    new = get("v2_before_refusals")
    tie = get("tie_app_graph")
    assert [view["manifest"]["dependencies"] for view in (old, new, tie)] == [
        {provider: ver} for ver in ("1", "2", "3")]
    assert new["revision"] == old["revision"] + 1
    old_v1 = get("pin_v1")
    active_v2 = get("pin_v2")
    active_v3 = get("pin_v3")
    parent = {"unpinned": (get("app_create"), None), "discover_v1": (old_v1, old),
              "first_page": (old_v1, old), "second_page": (old_v1, old),
              "retained_discovery": (old_v1, old), "retained_page": (old_v1, old),
              "discover_v2": (active_v2, new), "absent_signature": (active_v2, new),
              "ambiguous_score": (active_v3, tie)}
    observations = {}
    for label, (work, view) in parent.items():
        request = calls[label]["arguments"]
        assert request["scope"] == {"workspace_id": work["workspace_id"], "expected_revision": work["revision"]}
        assert request["target"] == plan["target"]
        parameter = request["parameters"]
        assert parameter == [{"type": {"descriptor": "Bool" if label == "absent_signature" else "I32"},
                              "passing": "value"}]
        assert successful(calls[label])
        if view is None:
            assert work["manifest"]["dependencies"] == {}
            expected = []
        else:
            ver = view["manifest"]["dependencies"][provider]
            expected, slots = resolve(views[ver], ver, plan, request["target"], parameter[0]["type"]["descriptor"])
            if label == "ambiguous_score":
                assert sorted(row["specificity"] for row in slots["score"]) == [0, 1, 1]
        if label == "first_page":
            assert request["limit"] == 1 and "next_cursor" in get(label)
            expected = expected[:1]
        if label in ("second_page", "retained_page"):
            assert request["cursor"] == get("first_page")["next_cursor"]
            expected = expected[1:]
        assert get(label)["matches"] == expected, label
        observations[label] = expected
    score_v1 = next(item for item in observations["discover_v1"] if item["interface_name"].endswith(".score"))
    score_v2 = next(item for item in observations["discover_v2"] if item["interface_name"].endswith(".score"))
    assert score_v1["impl_hash"] == score_v2["impl_hash"] and score_v1["contract_hash"] != score_v2["contract_hash"]
    refusals = {"stale_scope": "StaleRevision", "stale_pin": "StaleRevision",
                "stale_cursor": "InvalidArguments", "wrong_prior_pin": "Conflict"}
    for label, code in refusals.items():
        assert not successful(calls[label]) and get(label)["code"] == code
    assert "cursor does not match this discovery query" in get("stale_cursor")["message"]
    assert calls["stale_scope"]["arguments"]["scope"] == calls["discover_v1"]["arguments"]["scope"]
    assert calls["stale_cursor"]["arguments"]["scope"] == calls["discover_v2"]["arguments"]["scope"]
    assert calls["stale_cursor"]["arguments"]["cursor"] == get("first_page")["next_cursor"]
    for label in ("pin_v2", "wrong_prior_pin", "stale_pin"):
        op, = calls[label]["arguments"]["operations"]
        assert op == {"op": "pin_dependency", "name": provider, "version": "2", "expected_version": "1"}
    native = {}
    for label, ver, match in (("retained_app", "1", score_v1), ("active_app", "2", score_v2)):
        graph = get(label + "_graph")
        built = get(label + "_build")
        snap = get(label + "_commit")["snapshot_id"]
        observation = receipt["native"][label]
        assert calls[label + "_graph"]["arguments"] == {"snapshot_id": snap}
        assert calls[label + "_build"]["arguments"]["snapshot_id"] == built["snapshot_id"] == observation["snapshot_id"] == snap
        assert observation["path"] == built["artifact"] and re.fullmatch(r"[0-9a-f]{64}", observation["sha256"])
        assert graph["manifest"]["dependencies"] == {provider: ver}
        caller = get(label + "_author")["identities"]["measure"]
        assert graph["call_graph"]["edges"] == [{"caller": caller, "callee": match["impl_hash"],
                                                 "required_contract_hash": match["contract_hash"]}]
        expected = literal(views[ver]["tables"]["functions"][match["impl_hash"]]["canonicalBody"])
        assert observation["return"] == expected == 41
        assert get(label + "_verify")["report"]["report"]["status"] == "VERIFIED"
        native[label] = {"version": ver, "callee": match["impl_hash"], "required": match["contract_hash"],
                         "returned": expected, "native_status": built["verification_status"]}
    return result | {"observations": observations, "refusals": refusals, "native": native,
                     "calls": len(calls)}


def controls(receipt):
    results = {}

    def changed(label, mutation):
        mutated = deepcopy(receipt)
        mutation({item["label"]: item for item in mutated["calls"]})
        try:
            audit(mutated)
        except (AssertionError, KeyError):
            results[label] = True
        else:
            raise AssertionError(f"unrejected test mutation: {label}")

    changed("omitted_match", lambda calls: contents(calls["discover_v1"])["matches"].pop())
    changed("wrong_contract", lambda calls: contents(calls["discover_v2"])["matches"][1].update(contract_hash="other"))
    changed("wrong_snapshot", lambda calls: calls["active_app_build"]["arguments"].update(snapshot_id="other"))
    def wrong_refusal(calls):
        row = calls["stale_pin"]
        row["reply"]["structuredContent"] = contents(row) | {"code": "Conflict"}

    changed("wrong_refusal", wrong_refusal)
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path)
    parser.add_argument("--controls", action="store_true")
    args = parser.parse_args()
    with gzip.open(args.raw, "rt") as source:
        receipt = json.load(source)
    result = audit(receipt)
    if args.controls:
        result["audit_controls"] = controls(receipt)
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
