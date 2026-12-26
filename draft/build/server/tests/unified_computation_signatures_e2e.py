"""Check cold-call signature pins, input domains and opaque declarations via MCP."""

import argparse
import json
from pathlib import Path
from tempfile import TemporaryDirectory

from mcp_e2e import local, scope
from unified_computation_e2e import ASYNC, SYNC, NAME, definitions, direct
from unified_cycle_e2e import publish
from unified_duplicates_e2e import create, session
from unified_size_spelling_e2e import apply
from unified_stdlib_vector_e2e import run_native_witness


def author(client):
    same = {"kind": "ensures", "predicate": "result == value"}
    w = apply(client, create(client, NAME), "start", [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "identity", "rules": [same]},
        {"op": "put_contract", "id": "positive", "rules": [
            {"kind": "requires", "predicate": "value >= 0"}, same]},
    ])
    identity, positive = (w["identities"][key] for key in ("identity", "positive"))
    w = apply(client, w, "provider", definitions("provider", ASYNC, "{ return value; }", positive))
    provider = w["identities"]["provider"]
    call = direct(provider, positive)
    guarded = (f"{{ if value >= 0i64 {{ let original = {call}; let moved = original; "
               "return moved.await; } else { return value; } }")
    w = apply(client, w, "guarded", definitions("guarded", ASYNC, guarded, identity))
    guard = w["identities"]["guarded"]
    forward = f"{{ let held = {direct(guard, identity)}; return held.await; }}"
    w = apply(client, w, "forward", definitions("forward", ASYNC, forward, identity))
    wrapper = w["identities"]["forward"]
    refusals = {}
    for key, source in [
        ("stale", guarded.replace(positive, identity)),
        ("boolean", guarded.replace(call, direct(provider, positive, "true"))),
        ("borrow", guarded.replace(call, direct(provider, positive, "&value"))),
        ("alias", guarded.replace("return moved.await;", "return original.await;")),
    ]:
        refused = apply(client, w, key, definitions(key, ASYNC, source, identity), succeeds=False)
        refusals[key] = refused["message"]
    for key, reason in [("stale", "required contract"), ("boolean", "argument type mismatch"),
                        ("borrow", "references outside range views"), ("alias", "already consumed")]:
        assert reason in refusals[key], refusals[key]
    verified = client.call("verify_workspace", scope(w))
    report = verified["report"]["report"]
    assert verified["report"]["ok"] and report["status"] == "VERIFIED", verified
    assert not report["no_behavioral_obligations"] and not report["primitive_boundaries"]
    assert len(report["checks"]) == 3
    assert all(c["body"] == c["refinement"] == "verified" for c in report["checks"])
    assert all(d["status"] == "inhabited" for c in report["checks"] for d in c["domains"].values())
    assert {(c["caller_impl_hash"], c["callee_impl_hash"], c["required_contract_hash"])
            for c in report["calls"]} == {(wrapper, guard, identity), (guard, provider, positive)}
    published = publish(client, w)
    return dict(proof=report, version=published["version_hash"], refusals=refusals,
                pins=dict(provider=provider, guarded=guard, forward=wrapper),
                identity=identity, positive=positive)


def controls(client, evidence):
    w = client.call("open_workspace", {"package_name": NAME})
    identity = evidence["identity"]
    provider = evidence["pins"]["provider"]
    refusals = evidence["refusals"]
    declarations = []
    for key, signature in [
        ("sync", SYNC),
        ("suspends", SYNC + " effects(suspends)"),
        ("result", "async (value: I64) -> Bool"),
        ("input", "async (value: Bool) -> I64"),
        ("parameter", "async (value: Computation<I64>) -> I64"),
        ("factory", "(value: I64) -> Computation<I64>"),
        ("executor", "(value: ComputationI64) -> I64"),
    ]:
        declaration = {"op": "put_interface", "id": key, "name": NAME + "." + key,
                       "signature": signature, "public_contract": evidence["positive"]}
        if key in ("parameter", "factory", "executor"):
            declarations.append(declaration)
        rejected = apply(client, w, key, [declaration, {
            "op": "bind", "interface": local(key), "implementation": provider,
            "expected_implementation": None}], succeeds=False)
        assert "requires signature" in rejected["message"], rejected
        refusals[key] = rejected["message"]
    unsafe = f'{{ let held = {direct(provider, evidence["positive"])}; return held.await; }}'
    w = apply(client, w, "unguarded", definitions("unguarded", ASYNC, unsafe, identity))
    failed = client.call("verify_workspace", scope(w))
    assert not failed["report"]["ok"], failed
    evidence["violated_domain"] = failed["failures"]
    witness = failed["failures"][0]["evidence"]
    assert witness["kind"] == "callee-precondition" and witness["status"] == "confirmed-source"
    assert witness["arguments"]["value"] < 0
    assert witness["invalid_call"]["arguments"] == witness["arguments"]
    assert client.call("commit_workspace", scope(w), succeeds=False)["code"] == "VerificationFailed"

    fresh = client.call("open_workspace", {"package_name": NAME})
    invalid = apply(client, fresh, "wrong_public_result", [
        {"op": "put_contract", "id": "inverted",
         "rules": [{"kind": "ensures", "predicate": "result != value"}]},
        {"op": "put_interface", "id": "bad", "name": NAME + ".bad",
         "signature": ASYNC, "public_contract": local("inverted")},
        {"op": "bind", "interface": local("bad"), "implementation": evidence["pins"]["forward"],
         "expected_implementation": None},
    ])
    mismatch = client.call("verify_workspace", scope(invalid))
    assert not mismatch["report"]["ok"], mismatch
    evidence["violated_result"] = mismatch["failures"]
    witness = mismatch["failures"][0]["evidence"]
    assert witness["kind"] == "provider-guarantee" and witness["status"] == "confirmed-source"
    assert witness["observed_outcome"]["value"] == witness["arguments"]["value"]
    assert client.call("commit_workspace", scope(invalid), succeeds=False)["code"] == "VerificationFailed"

    # Opaque declarations remain inspectable in a scratch workspace.
    draft = client.call("open_workspace", {"package_name": NAME})
    staged = apply(client, draft, "opaque", declarations)
    evidence["declarations"] = staged["identities"]
    assert len(set(staged["identities"].values())) == len(declarations)


def exercise(server, work):
    state = work / "state"
    with session(server, state) as client:
        evidence = author(client)
    with session(server, state) as client:
        tables = client.call("inspect_spg", {"package_name": NAME, "mode": "raw"})["tables"]
        rows = {key: tables["functions"][pin] for key, pin in evidence["pins"].items()}
        assert len({f["functionSignatureHash"] for f in rows.values()}) == 1
        assert rows["provider"]["providedContractHash"] == evidence["positive"]
        assert rows["forward"]["providedContractHash"] == evidence["identity"]
        for name, function in rows.items():
            interface, = (r for r in tables["interfaces"].values() if r["name"] == NAME + "." + name)
            assert interface["functionSignatureHash"] == function["functionSignatureHash"]
            assert interface["publicContractHash"] == function["providedContractHash"]
            binding, = (r for r in tables["bindings"].values() if r["interfaceHash"] == interface["interfaceHash"])
            assert binding["implHash"] == evidence["pins"][name]
        evidence["rows"] = rows
        built = client.call("build_package", {"target": "linux-x86_64", "package_name": NAME,
                            "optimize": False, "expected_version_hash": evidence["version"]})
        runtime = Path(__file__).resolve().parents[3] / "src/server/native_local_tasks.rs"
        source = f'include!("{runtime}");\nuse llmlang_native::{built["exports"][NAME + ".forward"]} as forward;\n' + r"""
use __llmlang_local_tasks::*;
fn main() {
    let pair = task_run_pair_i64(async { forward(i64::MIN).await.unwrap() },
                                 async { forward(i64::MAX).await.unwrap() }).unwrap();
    assert_eq!(pair.first, i64::MIN);
    assert_eq!(pair.second, i64::MAX);
}
"""
        run_native_witness(work, built, 0, "domain", source)
        evidence["build"] = built
        controls(client, evidence)
    return evidence


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("--evidence", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory() as tmp:
        result = exercise(args.server.resolve(strict=True), Path(tmp))
        print(result["version"], result["proof"]["boogie_summary"], result["build"]["verification_status"])
        if args.evidence:
            args.evidence.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
