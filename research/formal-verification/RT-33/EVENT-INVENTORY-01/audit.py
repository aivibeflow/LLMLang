"""Reconstruct the obligation multiset from inspected source and public bindings."""

import copy
import hashlib
import json
from pathlib import Path
import re
import sys

CASES = json.loads(Path(__file__).with_name("cases.json").read_text())
BODIES = {name: row["canonicalBody"] for name, row in CASES.items()}
HEX = "[0-9a-f]{64}"
SIGNATURE = "<T>(value: MutIterator<T>) -> Option<T>"


def encode(obj):
    return json.dumps(obj, sort_keys=True, separators=(",", ":")).encode()


def digest(obj):
    return hashlib.sha256(encode(obj)).hexdigest()


def check(ok):
    if not ok:
        raise ValueError("evidence mismatch")


def inventory(receipt, spg, workspace, variant):
    manifest = spg["manifest"]
    check(receipt["profile"] == "first-event-inventory/v1")
    check(receipt["workspace_id"] == workspace and receipt["revision"] == spg["revision"])
    check(receipt["manifest"] == manifest and re.fullmatch(HEX, receipt["source"]))
    check(receipt["digest"] == digest({k:v for k,v in receipt.items() if k != "digest"}))
    t = spg["tables"]
    obligations = {(impl, None) for impl in t["functions"]}
    for binding in t["bindings"].values():
        pair = binding["implHash"], binding["interfaceHash"]
        check(pair not in obligations)
        obligations.add(pair)
    check(len(receipt["items"]) == len(obligations))
    for item in receipt["items"]:
        impl, interface = item["implementation_hash"], item["interface_hash"]
        check((impl, interface) in obligations)
        obligations.remove((impl, interface))
        function = t["functions"][impl]
        body = function["canonicalBody"]
        check(digest(body) == item["body_digest"])
        check(t["function_signatures"][function["functionSignatureHash"]]["functionSignatureContent"] == SIGNATURE)
        check(item["contract_hash"] == function["providedContractHash"])
        rule, = [r for r in t["contract_rules"].values() if r["contractHash"] == item["contract_hash"]]
        check(rule["kind"] == "ensures" and rule["ruleHash"] == item["rule_hash"])
        check(rule["predicate"]["expression"] == item["predicate"] == "first_iterator_event(value)")
        if interface is not None:
            check(t["interfaces"][interface]["publicContractHash"] == item["contract_hash"])
        check(item["kind"] == ("body_conformance" if interface is None else "public_refinement"))
        check(item["polarity"] == "counterexample" and item["assumptions"] == [])
        # Frozen one-pull semantics. Exhaustion returns None for all cases.
        # Dropping the item or pulling again fails on the first Some event.
        arm = {"drop":"(not yielded)", "repeat":"false"}.get(variant, "yielded")
        wire = ("(declare-const yielded Bool)\n        (assert (or (and yielded (not "
                + arm + ")) (and (not yielded) (not (not yielded)))))")
        check(item["wire"] == wire)
        check(item["query_digest"] == digest(["llmlang-bool-enumeration/v1",
              manifest["language_version"], manifest["language_component_registry_digest"], wire]))
        expected = ({"model":{"yielded":True}} if variant in ("drop","repeat")
                    else {"false_indices":[0,0]})
        check(encode(item["evidence"]) == encode(expected))
    check(not obligations)


def verify(rows, sha, binary):
    check(re.fullmatch(HEX, binary) and re.fullmatch("[0-9a-f]{40}", sha))
    i = 0
    for name in ("growth","drop","repeat","unsupported","mixed","ordinary"):
        def take(tool, error=None, **args):
            nonlocal i
            check(i < len(rows))
            row = rows[i]
            i += 1
            check((row["revision"],row["binary"],row["case"],row["tool"]) ==
                  (sha,binary,name,tool))
            check(encode(row["arguments"]) == encode(args))
            check(type(row["ns"]) is int and row["ns"] > 0)
            check(re.fullmatch(HEX, row["after"] or ""))
            if tool != "create_package":
                check(row["before"] == rows[i-2]["after"])
            reply = row["reply"]
            payload = json.loads(reply["content"][0]["text"])
            published = tool == "commit_workspace" and not error
            check(row["published"] is published)
            if error:
                check(reply["isError"] is True and payload["code"] == error)
                check("structuredContent" not in reply and row["before"] == row["after"])
                return payload.get("verification", {})
            check(reply["isError"] is False and encode(payload) == encode(reply["structuredContent"]))
            if published:
                pkg = row["package"]
                check(pkg["package"]["snapshot_id"] == payload["snapshot_id"])
                check(pkg["package"]["name"] == "stdlib" and payload["version"] == name)
                for table in ("bindings","functions","interfaces","contract_rules"):
                    check(sorted(map(encode,pkg[table])) == sorted(map(encode,spg["tables"][table].values())))
            return payload

        ws = take("create_package", name="stdlib", language_version="2.5.8.1.1")["workspace_id"]
        variant = name if name in ("drop","repeat","unsupported") else "baseline"
        contract = {"local":"next_contract"}
        ops = [dict(op="set_version", version=name, expected_version=None),
               dict(op="put_contract",id="next_contract",
                    rules=[dict(kind="ensures",predicate="first_iterator_event(value)")]),
               dict(op="put_function",id="next",signature=SIGNATURE,provided_contract=contract,
                    canonical_body=BODIES[variant]),
               dict(op="put_interface",id="next_api",name="stdlib.next",public_contract=contract),
               dict(op="bind",interface={"local":"next_api"},implementation={"local":"next"},
                    expected_implementation=None)]
        ids = take("apply_change_set", workspace_id=ws, expected_revision=0,
                   idempotency_key="author", operations=ops)["identities"]

        def inspect(rev, bodies):
            result = take("inspect_spg", workspace_id=ws)
            check(result["revision"] == rev and result["version"] == name)
            check(sorted(f["canonicalBody"] for f in result["tables"]["functions"].values()) == sorted(bodies))
            check(len(result["tables"]["bindings"]) == 1)
            return result

        def invoke(tool, rev, pin=None, error=None):
            args = dict(workspace_id=ws, expected_revision=rev)
            if pin is not None:
                args["event_inventory"] = pin
            result = take(tool+"_workspace", error, **args)
            if error and error != "EventCounterexample":
                return
            if pin is None:
                check("event_inventory" not in result)
                return
            receipt = result["event_inventory"]
            inventory(receipt, spg, ws, variant)
            if pin != "inspect":
                check(receipt["digest"] == pin)
            return receipt

        spg = inspect(1,[BODIES[variant]])
        if name == "ordinary":
            invoke("verify",1)
            invoke("commit",1)
            continue
        if name == "mixed":
            take("apply_change_set", workspace_id=ws, expected_revision=1, idempotency_key="mix",
                 operations=[dict(op="put_contract",id="other",rules=[dict(kind="ensures",predicate="result == 17")]),
                             dict(op="put_function",id="scalar",signature="() -> I32",
                                  provided_contract={"local":"other"},canonical_body=BODIES["mixed"])])
            spg = inspect(2,[BODIES[variant],BODIES["mixed"]])
        if name in ("mixed","unsupported"):
            invoke("verify",spg["revision"],"inspect","UnsupportedProfile")
            invoke("commit",spg["revision"],"0"*64,"UnsupportedProfile")
            continue
        if name in ("drop","repeat"):
            bad = invoke("verify",1,"inspect","EventCounterexample")
            check(invoke("commit",1,bad["digest"],"EventCounterexample") == bad)
            continue
        first = invoke("verify",1,"inspect")
        invoke("commit",1,"0"*64,"StaleEvidence")
        take("apply_change_set", workspace_id=ws, expected_revision=1, idempotency_key="add",
             operations=[dict(op="put_function",id="extra",signature=SIGNATURE,
                              provided_contract=ids["next_contract"],canonical_body=BODIES["addition"])])
        spg = inspect(2,[BODIES["baseline"],BODIES["addition"]])
        invoke("commit",1,first["digest"],"StaleRevision")
        invoke("commit",2,first["digest"],"StaleEvidence")
        second = invoke("verify",2,"inspect")
        check(first["source"] != second["source"] and first["digest"] != second["digest"])
        check(invoke("commit",2,second["digest"]) == second)
    check(i == len(rows))


def main(sha, binary, path):
    rows = [json.loads(line) for line in Path(path).read_text().splitlines()]
    verify(rows, sha, binary)
    print(len(rows), "calls", sum(r["ns"] for r in rows), "ns")
    for kind in ("omit","duplicate","revision","binary","publication","verdict","scope","proof","model","subject"):
        bad = copy.deepcopy(rows)
        if kind == "omit":
            bad.pop()
        elif kind == "duplicate":
            bad.append(bad[-1])
        elif kind in ("revision","binary"):
            bad[0][kind] = ""
        elif kind == "publication":
            bad[4]["published"] = True
        elif kind == "verdict":
            bad[3]["reply"]["isError"] = True
        else:
            reply = next(r["reply"] for r in bad if r["tool"] == "verify_workspace"
                         and r["case"] == ("drop" if kind == "model" else "growth"))
            payload = json.loads(reply["content"][0]["text"])
            inv = payload.get("verification", payload)["event_inventory"]
            item = inv["items"][0]
            if kind == "scope":
                item["assumptions"] = ["yielded"]
            elif kind == "subject":
                item["implementation_hash"] = "0"*64
            elif kind == "model":
                item["evidence"]["model"]["yielded"] = False
            else:
                item["evidence"]["false_indices"][0] = 1
            inv["digest"] = digest({k:v for k,v in inv.items() if k != "digest"})
            reply["content"][0]["text"] = json.dumps(payload)
            if "structuredContent" in reply:
                reply["structuredContent"] = payload
        try:
            verify(bad, sha, binary)
        except ValueError:
            print("rejected",kind)
        else:
            raise ValueError(kind)


if __name__ == "__main__":
    main(*sys.argv[1:])
