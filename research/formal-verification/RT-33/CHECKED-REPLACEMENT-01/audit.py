"""Independent ledger, selected object, native outcome and packet audit."""

import base64, gzip, hashlib, json, sys
from copy import deepcopy
from pathlib import Path
from inputs import NAME, PACKAGE, SIG, SAMPLES, NEW, WRONG, RULES, original, change
from prove import proof, HERE, I


def sha(b):
    return hashlib.sha256(b).hexdigest()


def wire(x):
    return json.dumps(x, sort_keys=True, separators=(",", ":")).encode()


def identity(tag, obj):
    return sha(tag.encode() + b"\0" + wire(obj))


def one(table):
    (item,) = table.items()
    return item


profile = json.loads((HERE / "profile.json").read_text())


def identities(p):
    t = p["tables"]
    v, m = one(t["versions"])
    assert v == m["version_hash"] == identity("llmlang-selected-publication/v1", m["selected_manifest"])
    impl, f = one(t["functions"])
    assert f["body_hash"] == identity("llmlang-semantic-ast/v1", f["canonical_body"])
    assert (
        impl
        == f["impl_hash"]
        == identity(
            "llmlang-implementation/v2",
            {k: f[k] for k in ["body_hash", "function_signature_hash", "provided_contract_hash"]},
        )
    )
    api, it = one(t["interfaces"])
    assert it["name"] == NAME + ".f" and it["public_contract_hash"] == f["provided_contract_hash"]
    assert m["selected_manifest"]["implementations"] == [impl]
    return v, impl, api


old, first, api = identities(profile["old"])
new, last, same = identities(profile["new"])
assert same == api and first != last and old != new
functions = profile["old"]["tables"]["functions"] | profile["new"]["tables"]["functions"]
contract = functions[first]["provided_contract_hash"]
full = proof(NEW)
partial = full.split("theorem overflow")[0] + "#print axioms success\n"
prefix = "seed seed-edit seed-preview seed-commit old-inspect old-build base candidate "
extra = """request preview omission preserved-inspect preserved-build wrong-base wrong-edit wrong-preview wrong-commit
weak-base weak-edit weak-preview weak-commit rival-base rival workspace-swap rival-preview query assumption
certificate rule timeout restage stale-preview stale-proof final-preview commit superseded superseded-restart"""
suffix = " new-inspect new-build old-pin"
errors = {
    "old-pin": "MissingDependency",
    "stale-preview": "StaleRevision",
    "superseded": "Conflict",
    "superseded-restart": "Conflict",
    "wrong-commit": "VerificationFailed",
}
gates = {
    "request": "MISSING_EVIDENCE",
    "preview": "ACCEPTED",
    "omission": "INCOMPLETE",
    "weak-preview": "REQUIREMENTS_REVIEW",
    "weak-commit": "REQUIREMENTS_REVIEW",
    "workspace-swap": "STALE_SUBJECT",
    "rival-preview": "ACCEPTED",
    "query": "STALE_QUERY",
    "assumption": "STALE_ASSUMPTIONS",
    "certificate": "UNCHECKABLE_CERTIFICATE",
    "rule": "UNSUPPORTED_RULE",
    "timeout": "TIMEOUT",
    "stale-proof": "STALE_SUBJECT",
    "final-preview": "ACCEPTED",
    "commit": "ACCEPTED",
}


def readback(rows, label, v, impl):
    i = rows[label + "-inspect"]["result"]
    assert i["name"] == NAME and i["version_hash"] == v and not i["imports"]
    t = i["tables"]
    assert one(t["versions"])[0] == v
    assert identity("llmlang-selected-publication/v1", t["versions"][v]["selectedManifest"]) == v
    assert one(t["bindings"])[1] == dict(versionHash=v, implHash=impl, interfaceHash=api, arch="", os="")
    assert set(t["functions"]) == ({first} if v == old else {first, last})
    for k, f in t["functions"].items():
        assert f["implHash"] == k and f["bodyHash"] == functions[k]["body_hash"]
        assert f["semanticBody"] == functions[k]["canonical_body"]
        assert f["canonicalBody"] == functions[k]["named_text"]["text"]
    obligations = t["verification_obligations"]
    assert {(x["kind"], x["callerImplHash"]) for x in obligations.values()} == {
        ("body_conformance", k) for k in t["functions"]
    } | {("public_refinement", impl)}
    runs = t["verification_runs"].values()
    assert {x["status"] for x in runs} == {"VERIFIED"} and {x["obligationHash"] for x in runs} == set(
        obligations
    )
    b = rows[label + "-build"]
    assert b["args"] == PACKAGE | dict(
        target="linux-x86_64", expected_version_hash=v, expected_imports={}, optimize=False
    )
    r = b["result"]
    assert (
        r["version_hash"] == v == r["build_inputs"]["version_hash"]
        and r["verification_status"] == "unchecked"
    )
    assert r["build_inputs"]["bindings"] == [dict(impl_hash=impl, interface_hash=api, package_name=NAME)]
    n = b["native"]
    assert n["exit"] == n["link_exit"] == 0 and n["cold_ns"] > b["ns"]
    assert r["exports"][NAME + ".f"] == "llmlang_source_" + impl
    assert (
        n["source"]
        == "fn main(){let values:[i64;6]="
        + str(SAMPLES)
        + ';for n in values{println!("{:?}",llmlang_native::llmlang_source_'
        + impl
        + "(n));}}"
    )
    assert n["output"] == [
        "Ok(-9223372036854775807)",
        "Ok(0)",
        "Ok(1)",
        "Ok(2)",
        "Ok(9223372036854775807)",
        "Err(ArithmeticOverflow)",
    ]
    return r["build_inputs"]["generated_source_sha256"]


def chain(log, labels, changes):
    assert [e["label"] for e in log["events"]] == labels
    for k, v in log["files"].items():
        assert sha(base64.b64decode(v, validate=True)) == k
    for k, v in log["bpl"].items():
        assert sha(v.encode()) == k
    for k, v in log["packets"].items():
        assert sha(wire(v)) == k
    last_files = {}
    for e in log["events"]:
        assert e["before"] == last_files
        assert (e["before"] != e["after"]) == (e["label"] in changes)
        last_files = e["after"]
        if last_files:
            assert len(last_files) == 37 and all(k.startswith(NAME + "/@unified/") for k in last_files)
            assert set(last_files.values()) <= log["files"].keys()
    return {e["label"]: e for e in log["events"]}


def check_gate(log, row, code, hashes):
    g = row["gate"]
    q = g["request"]
    assert (
        code == g["result"]
        and q["workspace"] == row["args"]["workspace_id"]
        and q["revision"] == row["args"]["expected_revision"]
    )
    assert q["predecessor"] == dict(version_hash=old, imports={})
    if code == "REQUIREMENTS_REVIEW":
        assert q["program"]["tables"]["contracts"] != profile["old"]["tables"]["contracts"]
        return
    assert q["projection"]["version_hash"] == new
    p = log["packets"][g["expected"]]
    prog = deepcopy(q["program"])
    for key in ["verification_obligations", "verification_runs"]:
        prog["tables"].pop(key, None)
    assert prog == profile["new"] | {"tables": profile["new"]["tables"] | {"functions": functions}}
    assert p["subject"] == dict(
        workspace=q["workspace"],
        revision=q["revision"],
        program=prog,
        predecessor=q["predecessor"],
        projection=q["projection"],
    )
    assert (
        p["certificate"] == full
        and p["assumptions"] == []
        and p["requirement"] == sha((I / "requirement.json").read_bytes())
    )
    assert p["tools"]["hashes"]["server"] == hashes["strict"]
    assert p["tools"]["hashes"]["adapter"] == hashes["adapter.py"]
    assert [x["role"] for x in p["obligations"]] == ["success", "overflow"]
    assert p["backend"]["bpl"] == q["report"]["boogie_source_sha256"] in log["bpl"]
    assert p["backend"]["checks"] == q["report"]["checks"]
    assert set(q["report"]["contract_ir"]) == {first, last}
    assert all(c["body"] == c["refinement"] == "verified" for c in p["backend"]["checks"])
    if code == "MISSING_EVIDENCE":
        assert row["submitted"] is None
        return
    got = log["packets"][row["submitted"]]
    assert row["submitted"] == g["received"]
    target = deepcopy(p)
    if code == "INCOMPLETE":
        target["certificate"] = partial
        target["obligations"].pop()
    elif code == "STALE_SUBJECT":
        assert got["subject"] != p["subject"]
        target["subject"] = got["subject"]
    elif code == "STALE_QUERY":
        q = target["obligations"][0]
        q["query"] = q["query"].replace("< 9223372036854775807", "< 5")
    elif code == "STALE_ASSUMPTIONS":
        target["assumptions"].append("n < 9223372036854775807")
    elif code == "UNCHECKABLE_CERTIFICATE":
        target["certificate"] = full.replace("omega", "sorry")
    elif code == "UNSUPPORTED_RULE":
        target["rule"] = "unchecked"
    elif code == "TIMEOUT":
        assert g["timeout_s"] == 0.000001 and g["checking"]["ns"] > 0
    elif code == "ACCEPTED":
        assert g["timeout_s"] == 55 and g["checking"]["ns"] > 0 and len(g["audit"]) == 5
        assert all("sorryAx" not in line for line in g["audit"])
    else:
        raise ValueError(code)
    assert got == target


def arm(log, strict, hashes):
    labels = (prefix + (extra if strict else "preview commit") + suffix).split()
    s = chain(log, labels, {"seed-commit", "commit"})
    assert [(x["first"], x["binary"]) for x in log["sessions"]] == (
        [
            (0, "stock"),
            (4, "stock"),
            (6, "strict"),
            (11, "stock"),
            (13, "strict"),
            (36, "strict"),
            (37, "stock"),
        ]
        if strict
        else [(k, "stock") for k in (0, 4, 6, 10)]
    )
    for key, row in s.items():
        expected = gates.get(key) if strict else None
        assert ("gate" in row) == bool(expected)
        if expected:
            check_gate(log, row, expected, hashes)
        error = errors.get(key)
        if expected and expected != "ACCEPTED":
            error = "VerificationFailed"
            assert row["result"]["message"] == "RT33 " + expected
        assert row["error"] == (error != None)
        if error:
            assert row["result"]["code"] == error
        if row["op"] == "verify_workspace" and not error:
            assert row["result"]["report"]["report"]["status"] == (
                "REJECTED" if key == "wrong-preview" else "VERIFIED"
            )
    assert s["seed-edit"]["args"]["operations"] == original()
    ids = s["seed-edit"]["result"]["identities"]
    assert ids == dict(f=first, api=api, goal=contract)
    assert s["candidate"]["args"]["operations"] == change(ids)
    assert s["candidate"]["result"]["identities"] == dict(f=last)
    for key, v in [("seed-commit", old), ("commit", new)]:
        assert s[key]["op"] == "commit_workspace"
        r = s[key]["result"]
        assert (
            "snapshot_id" not in r
            and r["version_hash"] == v
            and r["package_name"] == NAME
            and r["imports"] == {}
        )
    assert s["old-pin"]["args"]["expected_version_hash"] == old
    assert s["seed-preview"]["result"]["publication_projection"]["version_hash"] == old
    assert s["preview"]["result"]["publication_projection"]["version_hash"] == new
    a = readback(s, "old", old, first)
    b = readback(s, "new", new, last)
    assert a != b
    h = chain(log["history"], ["restore", "restored-inspect", "restored-build"], {"restore"})
    assert h["restore"]["after"] == s["seed-commit"]["after"]
    assert readback(h, "restored", old, first) == a
    if strict:
        assert readback(s, "preserved", old, first) == a
        assert s["wrong-edit"]["args"]["operations"] == change(ids, WRONG)
        wrong_ast = deepcopy(functions[last]["canonical_body"])
        wrong_ast["body"]["statements"][0]["value"]["right"]["value"] = 2
        bad = identity(
            "llmlang-implementation/v2",
            dict(
                body_hash=identity("llmlang-semantic-ast/v1", wrong_ast),
                function_signature_hash=functions[last]["function_signature_hash"],
                provided_contract_hash=contract,
            ),
        )
        assert s["wrong-edit"]["result"]["identities"]["f"] == bad
        assert bad in s["wrong-preview"]["result"]["report"]["report"]["contract_ir"]
        assert s["weak-edit"]["args"]["operations"][0]["rules"] == RULES[1:]
        assert any(
            x["status"] == "confirmed-source"
            for c in s["wrong-preview"]["result"]["report"]["report"]["checks"]
            for x in c.get("body_counterexamples", [])
        )
        assert s["preview"]["args"] == s["omission"]["args"] == s["stale-preview"]["args"]
        assert s["final-preview"]["args"] == s["commit"]["args"] == s["stale-proof"]["args"]
        assert s["commit"]["args"] == s["preview"]["args"] | {"expected_revision": 2}
        assert s["commit"]["submitted"] == s["final-preview"]["submitted"] != s["preview"]["submitted"]
        assert s["rival-preview"]["args"] == s["superseded"]["args"] == s["superseded-restart"]["args"]
        assert s["rival-preview"]["args"]["workspace_id"] != s["commit"]["args"]["workspace_id"]
        assert s["preview"]["submitted"] == s["workspace-swap"]["submitted"] == s["stale-proof"]["submitted"]
        assert s["preview"]["gate"]["object"] == s["commit"]["gate"]["object"]
    return a, b


def audit(data, archive):
    assert 0 < data["elapsed_ns"] < 1200 * 10**9 and not data.get("failure")
    if archive:
        assert data["head"] == "5babad930a437fe7e4b6e13219ce2fdb65d6bac0"
    for f in ["adapter.py", "profile.json", "hook.rs", "protocol.md", "run.py", "inputs.py", "build.py"]:
        assert sha((HERE / f).read_bytes()) == data["hashes"][f]
    for f in ["gate.py", "Proof.lean.in", "requirement.json"]:
        assert sha((I / f).read_bytes()) == data["hashes"][f]
    assert data["default"]["events"][0]["result"]["code"] == "UnsupportedProfile"
    assert (
        len(
            {
                arm(data[store + "-" + kind], kind == "strict", data["hashes"])
                for store in ["file", "sqlite"]
                for kind in ["stock", "strict"]
            }
        )
        == 1
    )


def extra_checks(data):
    lean = json.loads((HERE / "replay.json").read_text())
    assert lean["Complete"]["source"] == full and lean["OnlySuccess"]["source"] == partial
    assert lean["Wrong"]["source"] == proof(WRONG) and "unsolved goals" in lean["Wrong"]["stdout"]
    assert lean["Wrong"]["exit"] == 1 and WRONG in lean["Zero"]["source"]
    for k in ["Complete", "OnlySuccess", "Zero"]:
        assert lean[k]["exit"] == 0 and not lean[k]["stderr"] and "sorryAx" not in lean[k]["stdout"]
        assert sha(lean[k]["source"].encode()) == lean[k]["sha"]
    rerun = json.load(gzip.open(HERE / "recovery.json.gz"))
    assert rerun["stock"] == data["hashes"]["stock"]
    for store in ["file", "sqlite"]:
        suite = data[store + "-strict"]
        rows = {r["label"]: r for r in suite["events"]}
        assert suite["partial"] == lean["OnlySuccess"]["stdout"].splitlines()
        for r in suite["events"]:
            if r.get("gate", {}).get("result") == "ACCEPTED":
                assert r["gate"]["audit"] == lean["Complete"]["stdout"].splitlines()
        for key, label, v, impl in [("omission", "preserved", old, first), ("commit", "new", new, last)]:
            replay = chain(
                rerun[store + "-" + key], ["restore", "archive-inspect", "archive-build"], {"restore"}
            )
            assert replay["restore"]["after"] == rows[key]["after"]
            assert readback(replay, "archive", v, impl) == readback(rows, label, v, impl)
    print("Verified clean theorem joins and four separate archived imports")


def summary(data):
    for store in ["file", "sqlite"]:
        for kind in ["stock", "strict"]:
            log = data[store + "-" + kind]
            print(store, kind, "seconds (MCP, generation, Lean)")
            for r in log["events"]:
                if r["label"] in ("preview", "omission", "final-preview", "commit"):
                    g = r.get("gate", {})
                    print(
                        r["label"],
                        round(r["ns"] / 1e9, 3),
                        *[round(g[k]["ns"] / 1e9, 3) for k in ["generation", "checking"] if k in g]
                    )
            print(
                "cold seconds",
                *[
                    round(r["native"]["cold_ns"] / 1e9, 3)
                    for r in log["events"] + log["history"]["events"]
                    if "native" in r
                ]
            )


def controls(data):
    for label, edit in [
        ("event", lambda e: e.pop()),
        ("version", lambda e: e[34]["result"].update(version_hash=old)),
        ("proof", lambda e: e[34]["gate"].update(received=e[9]["submitted"])),
        ("native", lambda e: e[12]["native"]["output"].pop()),
        ("state", lambda e: e[10]["after"].clear()),
        ("diagnostic", lambda e: e[10]["result"].update(message="unchecked")),
        ("old pin", lambda e: e[39]["args"].update(expected_version_hash=new)),
    ]:
        mutant = deepcopy(data)
        edit(mutant["file-strict"]["events"])
        try:
            audit(mutant, False)
        except AssertionError:
            continue
        raise ValueError(label)
    print("Rejected seven ledger mutations")


if __name__ == "__main__":
    if not __debug__:
        sys.exit("requires assertions")
    data = json.load(gzip.open(sys.argv[1] if len(sys.argv) > 1 else HERE / "raw.json.gz"))
    audit(data, len(sys.argv) == 1)
    print("Validated File and SQLite, ordinary and checked conformance, plus default refusal")
    controls(data)
    if len(sys.argv) == 1:
        extra_checks(data)
    summary(data)
    print("Old", old, first)
    print("New", new, last)
    print("Certificate", sha(full.encode()))
