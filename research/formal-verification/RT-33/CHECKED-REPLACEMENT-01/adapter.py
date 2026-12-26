"""Bind the two frozen unified objects to the prior full-domain checker."""

from pathlib import Path
import sys, json, hashlib

ROOT = Path(__file__).resolve().parent
sys.path.insert(0, str(ROOT.parent / "CHECKED-INCREMENT-01"))
import gate
from gate import need, sha, canonical, singleton

profile = ROOT / "profile.json"
need(sha(profile) == "e33ee7c3af4aec0014331d459cce6c0b8cf456e76cfca399823b0992805fd220")
fixture = json.loads(profile.read_text())
old, new = fixture["old"], fixture["new"]
generate, tools = gate.generate, gate.tools


def version(p):
    key, row = singleton(p["tables"]["versions"])
    m = row["selected_manifest"]
    need(
        hashlib.sha256(b"llmlang-selected-publication/v1\0" + canonical(m).encode()).hexdigest()
        == key
        == row["version_hash"]
    )
    return key


def review(p, r):
    # Exact SPG, including the AST, named text, signature, selection and contracts.
    # Only the exact previously selected function may additionally remain unselected.
    t = p["tables"]
    a = new["tables"]
    for key in ["contracts", "contract_rules"]:
        need(t[key] == a[key], "REQUIREMENTS_REVIEW")
    union = a["functions"] | old["tables"]["functions"]
    need(t["functions"] == union)
    need((p | {"tables": t | {"functions": a["functions"]}}) == new)
    reviewed = gate.HERE / "review.json"
    need(sha(reviewed) == "f51ddd7913602fa6339b639b84c8e4c69b41761e033add7cb31fe44969588456")
    approved = json.loads(reviewed.read_text())
    need(p["manifest"] == approved["manifest"] and all(t[k] == v for k, v in approved["fixed"].items()))
    impl, f = singleton(a["functions"])
    binding = singleton(t["bindings"])[1]
    api = t["interfaces"][binding["interface_hash"]]
    contract = singleton(t["contracts"])[0]
    need(binding["impl_hash"] == impl and binding["version_hash"] == version(p))
    need(contract == f["provided_contract_hash"] == api["public_contract_hash"])
    need(
        r["status"] == r["scalar_status"] == "VERIFIED"
        and not r["calls"]
        and not r["primitive_boundaries"]
        and not r["no_behavioral_obligations"]
        and len(r["checks"]) == len(union) == 2
    )
    names = {c["function"] for c in r["checks"]}
    need(len(names) == 2 and names == set(r["identities"]))
    for c in r["checks"]:
        need(
            c["body"] == c["refinement"] == "verified"
            and all(c["domains"][k]["status"] == "inhabited" for k in ["public", "provided"])
        )
    need(
        r["identities"]
        == {
            "function_014ea723aba733a40bb64c0632e3eda2d9482bf3d500757887f2dd1cd7473254": {
                "implementation_hash": "1f1ab7d2af1b54ffacdf62e3e7f3c99cec89fe512aea3dae9846081d62c2fca8",
                "provided_contract_hash": "bed742efff4d08cdb95de8b210b568a4f075bc375b638275ac566a3625b26838",
                "required_or_public_contract_hash": "bed742efff4d08cdb95de8b210b568a4f075bc375b638275ac566a3625b26838",
            },
            "function_a1c93462989bf74941f0c1fbd30852770e741d0367a986c38f8b423d9b259564": {
                "implementation_hash": "61591658228102deb8d711781eaf599aa8d7b4d68d066edf7cc51cc1dfcf1a2b",
                "provided_contract_hash": "bed742efff4d08cdb95de8b210b568a4f075bc375b638275ac566a3625b26838",
                "required_or_public_contract_hash": "bed742efff4d08cdb95de8b210b568a4f075bc375b638275ac566a3625b26838",
            },
        }
        and r["contract_ir"] == {key: approved["ir"] for key in union},
        "REQUIREMENTS_REVIEW",
    )
    # Explicit one-case bridge from the pinned typed expression to the prior Lean grammar.
    expr = dict(
        kind="checked_arithmetic",
        left=dict(kind="binding", id=0),
        operator="add",
        right=dict(kind="i64", value=1),
    )
    need(
        f["canonical_body"]
        == dict(
            encoding_version=1,
            body=dict(parameters=["i64"], result="i64", statements=[dict(kind="return", value=expr)]),
        )
    )
    sig = t["function_signatures"][f["function_signature_hash"]]["function_signature_content"]
    need(f["named_text"] == dict(scalar_signature=sig, text="{ return (n + 1); }", version=1))
    return sig, "{ return n + 1; }"


def checked(req, state, work):
    packet = generate(req, state, work)
    projection = req["projection"]
    need(req["predecessor"] == dict(version_hash=version(old), imports={}), "STALE_BASE")
    need(projection["available"] and projection["version_hash"] == version(new))
    need(projection["projection"] == new["tables"]["versions"][version(new)]["selected_manifest"])
    packet["subject"].update(predecessor=req["predecessor"], projection=projection)
    packet["tools"]["hashes"].update(adapter=sha(__file__), profile=sha(profile), hook=sha(ROOT / "hook.rs"))
    return packet


gate.review = review
gate.generate = checked
gate.main()
