"""Independently check source selection and receipt dispositions; no runner import."""
from collections import Counter
import json
from pathlib import Path
import re
import sys

LAYER = ("status", "graph", "toolchain", "git", "full")
EXPECTED = {
    "complete": (True, True, True, True, True),
    "bind": (True, True, False, False, False),
    "set_entry_point": (True, True, False, False, False),
    "toolchain-entry-only": (True, True, False, True, False),
    "git-binding-only": (True, True, True, False, False),
    "same-tree-different-commit": (True, True, True, True, False),
    "action-reordered": (True, True, True, True, False),
    "verification-edge-missing": (True, False, False, False, False),
}
ARCHIVED = {"complete", "bind", "set_entry_point"}


def constant(git, impl, bodies):
    route = git["exact_routes"][impl]
    edge = route["edge"]
    assert edge["caller"] == impl
    assert route["caller_body"] == ('{ return call("%s", "%s"); }' % (
        edge["callee"], edge["required_contract_hash"]))
    n = int(re.fullmatch(r"{ return (-?[0-9]+); }", route["provider_body"])[1])
    expected_sources = {bodies[x]["value"]: bodies[x]["canonicalBody"]
                        for x in ("base_provider", "candidate_a_provider")}
    assert route["provider_body"] == expected_sources[n]
    rules = [r["predicate"]["expression"] for r in git["rules"]
             if r["contractHash"] == edge["required_contract_hash"] and r["kind"] == "ensures"]
    assert rules == [f"result == {n}"]
    return n


def cohort(data, evidence, bodies):
    key, old = str(data["fixture"]), data["fixture"]
    source = bodies[key]
    assert (source["base_provider"]["value"], source["candidate_a_provider"]["value"]) == (old, old + 1)
    assert set(evidence) == set(EXPECTED)
    for k, v in EXPECTED.items():
        assert evidence[k]["verdicts"] == dict(zip(LAYER, v, strict=True))
        assert evidence[k]["kind"] == ("archived" if k in ARCHIVED else "synthetic")
    measured = {}
    for name in sorted(ARCHIVED):
        case = data["cases"][name]
        git = case["git"]
        assert case["commit"]["snapshot"] == git["snapshot"]
        binding, = git["bindings"]
        app, = case["selected"]["exports"]
        assert (app["name"], app["interface_hash"], app["impl_hash"], app["arch"], app["os"]) == (
            "main", binding["interfaceHash"], binding["implHash"], binding["arch"], binding["os"])
        assert case["selected"]["entry"] == git["selected_entry"]
        interface, = [x for x in git["interfaces"] if x["interfaceHash"] == binding["interfaceHash"]]
        assert interface["name"] == "main"
        assert interface["publicContractHash"] == git["exact_routes"][binding["implHash"]]["edge"]["required_contract_hash"]
        pair = (constant(git, git["selected_entry"], source), constant(git, binding["implHash"], source))
        expected = (old if name == "set_entry_point" else old + 1, old if name == "bind" else old + 1)
        assert pair == expected
        measured[name] = dict(entry=pair[0], public=pair[1])
    assert len({data["cases"][name]["git"]["tree"] for name in ARCHIVED}) == len(ARCHIVED)
    return measured


def summarize(result, bodies, raw_inputs):
    assert set(raw_inputs) == {"37", "91"} == set(result["cohorts"])
    return {
        "policy_acceptances": dict(Counter(
            k for rows in result["cohorts"].values() for row in rows.values()
            for k, v in row["verdicts"].items() if v)),
        "source_reconstruction": {
            key: cohort(data, result["cohorts"][key], bodies)
            for key, data in raw_inputs.items()
        },
        "total": sum(map(len, result["cohorts"].values())),
    }


if __name__ == "__main__":
    evidence = json.loads(Path(sys.argv[1]).read_text())
    bodies = json.loads(Path(sys.argv[2]).read_text())
    archives = (json.loads(Path(x).read_text()) for x in sys.argv[3:])
    print(json.dumps(summarize(evidence, bodies, {str(x["fixture"]): x for x in archives}),
                     indent=2, sort_keys=True))
