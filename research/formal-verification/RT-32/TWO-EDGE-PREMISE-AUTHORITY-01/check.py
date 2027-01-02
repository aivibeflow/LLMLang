"""Observe an exact ordinary caller and compare local multi-edge evidence authority."""

import argparse
import ctypes
from contextlib import closing
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import runpy
import sqlite3
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch


HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "protocol.json").read_bytes())
CASES = json.loads((HERE / "cases.json").read_bytes())
BASE = "research/formal-verification/RT-33/VCG-TWO-CALL-SITES-01"
RT = "research/formal-verification/RT-32"
ARCHIVE = f"{RT}/PRODUCTION-ACYCLIC-RANK-01/raw-37.json"
DISPLAY = f"{RT}/CONDITIONAL-PROOF-PUBLICATION-AUTHORITY-01/check.py"
TESTS = "draft/build/server/tests"
KEYS = ("first", "second", "shared")
MANAGED = {
    "boogie": "d5c8bb87daac2646d29af778b689841838f657c6880b56dd0b79cc28265bdd82",
    "dotnet": "d9f0b8455e9402bfbd91de629d561e3d249d747f623054df25e48a5f33bdd09f",
    "z3": "3b5dbf33ebb007cf538e813e0503197412c3977ff7cf3d6bebb88362e69c2dbc",
}
TOOLS = {
    "server": "407a1085a4d5986383528a9bcd37e916fc7aab7e277051bec7b823603e1175b9",
    "rustc": "f8d033fd72e878ec60493788c8bffec2e6c154dcab6f0cb4c145af8ada26a7ed",
    "lean_a": "e8baaa71855a616dc351028f3ad2200051b0671f423a1696a100e809302d5550",
    "lean_b": "db7f559d05795e7af52e42bc966c90240a39dcb9712161c54c97afa546e20c00",
}


def fingerprint(raw):
    return sha256(raw).hexdigest()


def canon(item):
    return json.dumps(item, separators=(",", ":"), sort_keys=True)


def digest(item):
    return fingerprint(canon(item).encode())


def source(checkout, name):
    data = subprocess.check_output(["git", "-C", checkout, "show", f'{PLAN["baseline"]}:{name}'])
    assert data == (checkout / name).read_bytes(), name
    return data


def live(args, scratch, files):
    from mcp_e2e import scope, server, shutdown_suite_daemons, read_object

    base = runpy.run_path(str(args.checkout / BASE / "check.py"))
    bodies = {key: json.loads(files[f"{BASE}/{key}.body.json"])["canonicalBody"]
              for key in ("caller", "increment", "changed_increment")}
    config = json.loads(files[f"{BASE}/preregister.json"])["cases"]["reference"]
    prior = json.loads(files[ARCHIVE])
    prior_spg = prior["published_spg"]
    try:
        with server(args.server, scratch / "ordinary") as client:
            schemas = {entry["name"]: sorted(entry["inputSchema"].get("properties", {}))
                       for entry in client.request("tools/list")["tools"]}
            forbidden = ("issuer", "revocation", "retirement", "rotation", "lean")
            assert all(not any(x in text for x in forbidden) for k, fields in schemas.items() for text in (k, *fields))
            edited, original = base["author"](client, "reference", config, bodies)
            ids = edited["identities"]
            report = client.call("verify_workspace", scope(edited))
            assert report["report"]["ok"] and report["report"]["report"]["status"] == "VERIFIED"
            published = client.call("commit_workspace", scope(edited))
            snapshot = published["snapshot_id"]
            graph = client.call("inspect_spg", {"snapshot_id": snapshot})
            assert {key: graph[key] for key in ("call_graph", "manifest", "name", "version")} == {
                key: prior_spg[key] for key in ("call_graph", "manifest", "name", "version")
            }
            assert all(graph["tables"][k] == v for k, v in prior_spg["tables"].items())
            root = f"llmlang://workspace/{edited['workspace_id']}/object"
            runs = []
            for run_id in report["run_ids"]:
                record = read_object(client, f"{root}/verification_runs/{run_id}")["row"]
                obligation = read_object(client, f"{root}/verification_obligations/{record['obligation_hash']}")["row"]
                runs.append({"status": record["status"], "obligation": obligation,
                             "certificate": record.get("certificate"), "toolchain_digest": record["toolchain_digest"]})
            exports_file = Path(published["package_path"]) / "verification_obligations.json"
            export_bytes = exports_file.read_bytes()
            exports = json.loads(export_bytes)
            built = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64",
                                                   "artifact_kind": "c_shared", "optimize": True})
            binary = Path(built["artifact"])
            call = ctypes.CDLL(str(binary)).llmlang_c_two_sites
            call.argtypes = (ctypes.c_int64,)
            call.restype = ctypes.c_int64
            observed = [[i, call(i)] for i in range(3)]
            assert observed == prior["cases"]["reference"]["native"]["values"]
            native = {"artifact_sha256": fingerprint(binary.read_bytes()), "values": observed,
                      "verification_status": built["verification_status"]}
            published_compatibility = [row for row in exports if row["kind"] == "call_compatibility"]
        with server(args.server, scratch / "cold") as client:
            imported = client.call("import_package", {"path": published["package_path"]})
            assert imported["snapshot_id"] == snapshot and imported["verification_status"] == "unchecked"
            cold = client.call("inspect_spg", {"snapshot_id": snapshot})
            assert all(cold["tables"][k] == v for k, v in prior_spg["tables"].items())
    finally:
        shutdown_suite_daemons()
    assert len(published_compatibility) == 2
    actual = graph["tables"]["functions"][ids["caller"]]
    assert actual["canonicalBody"] == original
    provider, = set(graph["tables"]["functions"]) - {ids["caller"]}
    components = []
    for i, call in enumerate(re.finditer(r'call\("([0-9a-f]{64})", "([0-9a-f]{64})", ([na])\)', original)):
        callee, required, argument = call.groups()
        assert callee == provider and argument == ("n", "a")[i]
        match, = [row for row in published_compatibility if row["callerRequiredContractHash"] == required]
        assert match["callerImplHash"] == ids["caller"] and match["calleeImplHash"] == callee
        assert any(run["obligation"]["obligation_hash"] == match["obligationHash"] and run["status"] == "VERIFIED"
                   and run["certificate"] is None for run in runs)
        roles = {row["kind"]: row["predicate"]["expression"] for row in graph["tables"]["contract_rules"].values()
                 if row["contractHash"] == required}
        assert roles == {"requires": ("0 <= n <= 2", "1 <= n <= 3")[i], "ensures": "result == n + 1"}
        components.append({"slot": KEYS[i], "byte_offsets": [call.start(), call.end()], "obligation": match,
                           "required_predicates": roles, "argument": argument})
    assert len(components) == 2
    assert graph["tables"]["functions"][provider]["canonicalBody"] == "{ return n + 1; }"
    leaf, = [row["obligation"] for row in runs if row["obligation"]["kind"] == "body_conformance"
             and row["obligation"]["caller_impl_hash"] == provider]
    return {"snapshot": snapshot, "cold_status": imported["verification_status"], "schemas": schemas, "ids": ids,
            "ordered_sites": components, "provided_leaf_obligation": leaf, "stored_caller": actual,
            "ordinary_runs": sorted(runs, key=lambda r: r["obligation"]["obligation_hash"]),
            "ordinary_publication": "published", "native": native,
            "exact_artifact_table_sha256": fingerprint(export_bytes)}


def proof_text(live_result):
    first, second = (x["obligation"]["obligationHash"] for x in live_result["ordered_sites"])
    leaf = live_result["provided_leaf_obligation"]["obligation_hash"]
    return f"""import Lean
namespace ExactTwoEdges
def inc (n : Int) : Int := n + 1
structure Scoped (scope : String) (claim : Prop) where
  proof : claim

def SharedClaim : Prop := ∀ n : Int, 0 ≤ n → n ≤ 4 → inc n = n + 1
def FirstClaim : Prop := ∀ n : Int, 0 ≤ n → n ≤ 2 → inc n = n + 1
def SecondClaim : Prop := ∀ n : Int, 1 ≤ n → n ≤ 3 → inc n = n + 1

theorem shared : Scoped "{leaf}" SharedClaim := ⟨fun _ _ _ => rfl⟩
theorem first : Scoped "{first}" FirstClaim :=
  ⟨fun n lo hi => shared.proof n lo (by omega)⟩
theorem second : Scoped "{second}" SecondClaim :=
  ⟨fun n lo hi => shared.proof n (by omega) (by omega)⟩

theorem callerLocal (a : FirstClaim) (b : SecondClaim) (n : Int) (lo : 0 ≤ n) (hi : n ≤ 2) :
    inc (inc n) = n + 2 := by
  have step := a n lo hi
  rw [step, b (n + 1) (by omega) (by omega)]
  omega

theorem closed (n : Int) (lo : 0 ≤ n) (hi : n ≤ 2) :
    inc (inc n) = n + 2 := callerLocal first.proof second.proof n lo hi

#print axioms shared
#print axioms first
#print axioms second
#print axioms callerLocal
#print axioms closed
#eval [0, 1, 2].map (fun n : Int => inc (inc n))
end ExactTwoEdges
"""


def mathematical(lean, root, live_result):
    root.mkdir()
    fn = root / "Exact.lean"
    text = proof_text(live_result)
    fn.write_text(text)
    invocation = {"cwd": root, "env": {"LEAN_PATH": str(root), "PATH": "/usr/bin:/bin", "LC_ALL": "C"},
                  "text": True, "timeout": 30, "capture_output": True}
    result = subprocess.run([lean, "-DwarningAsError=true", "-o", "Exact.olean", "Exact.lean"], **invocation, check=True)
    expected = result.stdout.splitlines()
    assert len(expected) == 6 and expected[-1] == "[2, 3, 4]" and not result.stderr
    assert all("sorryAx" not in row and "_native" not in row for row in expected[:-1])
    second = live_result["ordered_sites"][1]["obligation"]["obligationHash"]
    wrong = root / "Wrong.lean"
    wrong.write_text(f'''import Exact
open ExactTwoEdges
def refused : Scoped "{second}" SecondClaim := first
''')
    rejected = subprocess.run([lean, "-DwarningAsError=true", "Wrong.lean"], **invocation)
    assert rejected.returncode != 0 and "Type mismatch" in rejected.stdout
    return {"tool_sha256": fingerprint(lean.read_bytes()), "version": subprocess.check_output([lean, "--version"], text=True).strip(),
            "module_sha256": fingerprint((root / "Exact.olean").read_bytes()), "source_sha256": fingerprint(text.encode()),
            "kernel": expected, "wrong_type": rejected.stdout}


def receipts(live_result, proofs):
    hashes = {x["slot"]: x["obligation"]["obligationHash"] for x in live_result["ordered_sites"]}
    hashes["shared"] = live_result["provided_leaf_obligation"]["obligation_hash"]
    return {
        f"{slot}-{issuer}": {"scope": hashes[slot], "root": f"ExactTwoEdges.{slot}",
                              "checker": result["tool_sha256"], "module": result["module_sha256"]}
        for issuer, result in proofs.items() for slot in KEYS
    }


def assess(db, offered, known):
    permits = {(role, name) for role, name in db.execute("SELECT role, name FROM permits")}
    conflicts = {role for role, in db.execute("SELECT role FROM disputes")}
    result = {}
    for role in KEYS:
        offers = offered.get(role, [])
        if role in conflicts:
            result[role] = "conflict"
        elif any((role, symbol) in permits and symbol in known
                 and known[symbol]["scope"] == known[f"{role}-A"]["scope"]
                 and known[symbol]["root"] == known[f"{role}-A"]["root"] for symbol in offers):
            result[role] = "checked"
        elif offers:
            result[role] = "stale"
        else:
            result[role] = "missing"
    outcome = next((f"{result[key]}-{key}" for key in KEYS if result[key] != "checked"), "closed")
    return result, outcome


def update(db, role, names):
    db.execute("DELETE FROM permits WHERE role=?", (role,))
    db.executemany("INSERT INTO permits VALUES (?,?)", [(role, name) for name in names])
    db.execute("UPDATE policy SET epoch = epoch + 1")
    db.commit()


def publish(db, expected_scope, expected_epoch, expected_parent, offered, known):
    db.execute("BEGIN IMMEDIATE")
    scope, current_epoch = db.execute("SELECT scope, epoch FROM policy").fetchone()
    parent = db.execute("SELECT COALESCE(MAX(seq),0) FROM history").fetchone()[0]
    _, current = assess(db, offered, known)
    if scope != expected_scope or parent != expected_parent:
        result = "wrong-scope-or-parent"
    elif current_epoch != expected_epoch:
        result = "stale-epoch"
    elif current != "closed":
        result = current
    else:
        allowed = set(db.execute("SELECT role, name FROM permits"))
        manifest = [[role, known[symbol]] for role in KEYS for symbol in offered[role] if (role, symbol) in allowed]
        db.execute("INSERT INTO history VALUES (?, ?, ?, ?, ?)",
                   (parent+1, scope, current_epoch, parent, digest(manifest)))
        result = "published"
    db.commit()
    return result


def case(path, name, policy, scope, known, display):
    offered = {role: [f"{role}-A"] for role in KEYS}
    with closing(sqlite3.connect(path)) as db:
        db.executescript("""
            CREATE TABLE policy(scope TEXT NOT NULL, epoch INTEGER NOT NULL);
            CREATE TABLE permits(role TEXT NOT NULL, name TEXT NOT NULL, PRIMARY KEY(role,name));
            CREATE TABLE disputes(role TEXT PRIMARY KEY);
            CREATE TABLE history(seq INTEGER PRIMARY KEY, scope TEXT NOT NULL, generation INTEGER NOT NULL,
            parent INTEGER NOT NULL, evidence TEXT NOT NULL);
        """)
        db.execute("INSERT INTO policy VALUES (?,1)", (scope,))
        db.executemany("INSERT INTO permits VALUES (?,?)", [(role, f"{role}-A") for role in KEYS])
        db.commit()
        if name == "missing_leaf":
            offered.pop("shared")
        if name == "missing_second":
            offered.pop("second")
        if name == "wrong_occurrence":
            offered["second"] = ["first-A"]
        if name == "overlap":
            update(db, "second", ("second-A", "second-B"))
        if name in ("rotated_old_only", "rotated_current"):
            update(db, "second", ("second-B",))
        if name == "rotated_current":
            offered["second"].append("second-B")
        if name in ("revoked_second", "shared_revoked"):
            update(db, "shared" if name == "shared_revoked" else "second", ())
        if name == "disputed_second":
            db.execute("INSERT INTO disputes VALUES ('second')")
            db.commit()

        roles, initial = assess(db, offered, known)
        epoch = db.execute("SELECT epoch FROM policy").fetchone()[0]
        view = display(policy, "checked", initial, True)
        if name == "rotate_after_preview":
            with closing(sqlite3.connect(path)) as writer:
                update(writer, "second", ("second-B",))
        result = publish(db, scope, epoch, 0, offered, known)
        before = db.execute("SELECT * FROM history ORDER BY seq").fetchall()
        if name == "publish_then_revoke":
            with closing(sqlite3.connect(path)) as writer:
                update(writer, "second", ())
    with closing(sqlite3.connect(path)) as db:
        current_roles, final = assess(db, offered, known)
        history = db.execute("SELECT * FROM history ORDER BY seq").fetchall()
        epoch_after = db.execute("SELECT epoch FROM policy").fetchone()[0]
        active = bool(history and final == "closed" and history[-1][2] == epoch_after)
        assert history == before
    assert [initial, final, result, len(history), active] == CASES[name], (name, result, roles)
    assert current_roles["first"] == "checked"
    assert current_roles["shared"] == ("missing" if name == "missing_leaf" else "stale" if name == "shared_revoked" else "checked")
    return {"preview_roles": roles, "preview_closure": initial, "preview_display": view,
            "final_roles": current_roles, "closure": final, "publication": result, "history": history,
            "applicable_history": active, "final_display": display(policy, "checked", final, True)}


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", *TOOLS):
        cli.add_argument(name, type=lambda p: Path(p).resolve(strict=True))
    args = cli.parse_args()
    assert {key: fingerprint(getattr(args, key).read_bytes()) for key in TOOLS} == TOOLS
    managed_paths = {"boogie": Path(os.environ["BOOGIE"]), "dotnet": Path(os.environ["DOTNET_ROOT"]) / "dotnet",
                     "z3": Path(os.environ["Z3"])}
    assert {key: fingerprint(path.read_bytes()) for key, path in managed_paths.items()} == MANAGED
    assert not subprocess.check_output(["git", "-C", args.checkout, "diff", "--name-only", PLAN["server_source"],
                                        PLAN["baseline"], "--", "draft/src/server", "draft/src/library",
                                        "draft/build/server/Cargo.lock"])
    paths = (ARCHIVE, DISPLAY, f"{BASE}/check.py", f"{BASE}/preregister.json",
             *(f"{BASE}/{role}.body.json" for role in ("caller", "increment", "changed_increment")),
             f"{TESTS}/mcp_e2e.py", "draft/src/server/obligations.rs")
    files = {name: source(args.checkout, name) for name in paths}
    sys.path.insert(0, str(args.checkout / TESTS))
    policies = runpy.run_path(str(args.checkout / DISPLAY))
    with TemporaryDirectory(prefix="llmlang-exact-two-edges-") as temp, patch.dict(os.environ, RUSTC=str(args.rustc)):
        scratch = Path(temp)
        live_result = live(args, scratch, files)
        proofs = {label: mathematical(tool, scratch / label, live_result)
                  for label, tool in (("A", args.lean_a), ("B", args.lean_b))}
        assert proofs["A"]["module_sha256"] != proofs["B"]["module_sha256"]
        known = receipts(live_result, proofs)
        scope = digest({"caller": live_result["ids"]["caller"], "interface": live_result["ids"]["api"],
                        "occurrences": live_result["ordered_sites"], "shared": live_result["provided_leaf_obligation"]})
        matrix = {policy: {name: case(scratch / f"{policy}-{name}.sqlite", name, policy, scope, known, policies["display"])
                           for name in CASES} for policy in policies["POLICIES"]}
    print(json.dumps({"source_sha256": {name: fingerprint(raw) for name, raw in files.items()},
                      "tools": TOOLS | MANAGED, "ordinary": live_result, "proofs": proofs, "scope": scope, "receipts": known,
                      "cases": matrix,
                      "inputs": {name: fingerprint((HERE / name).read_bytes()) for name in ("check.py","cases.json","protocol.json")}},
                     indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
