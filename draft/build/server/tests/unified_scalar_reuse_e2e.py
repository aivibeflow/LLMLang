"""Exact local Boogie receipts and independent selected provider checks."""
from pathlib import Path
import sys

from unified_forwarded_model_e2e import (
    PUBLIC, SIG, TRUE, caller, change, contract, create, export, opened, pin,
    publish, scope, session, verify,
)
from unified_scalar_slots_e2e import clean_git_package, tables


def counts(reply, hits, batches):
    s = reply["cache_stats"]
    assert s["verdicts"] == dict(hits=hits, misses=batches), s
    assert s["boogie_batches_started"] == batches and not s["direct_z3_checks_started"], s
    assert not s["verification_runs"]["solver_checks_avoided"]
    assert not s["verification_runs"]["certificates_rechecked"]
    return reply


def cycle(c, ws, hits, misses):
    reply = counts(verify(c, ws), hits, misses)
    counts(verify(c, ws), hits + misses, 0)
    pub = counts(publish(c, ws), hits + misses, 0)
    return reply, pub


def selected(reply, pub, impl, reused):
    edge, = reply["dependency_upgrade"]["checks"]
    assert edge["status"] == "VERIFIED" and edge["impl_hash"] == impl
    assert edge["candidate_version"] == pub["version_hash"]
    check, = reply["report"]["report"]["checks"]
    assert check["body"] == check["refinement"] == "verified"
    assert len(check.get("reused_procedures", [])) == (4 if reused else 0)
    return edge, check["modular_query_hash"]


def test(binary, root, store):
    state = root / store
    receipts = state / "proof-cache"
    with session(binary, state, store) as c:
        fn, api, bind = export("pairs", "pick", "x", "bound", SIG)
        w = change(c, create(c, "pairs"), "initial", PUBLIC, fn, api, bind)
        ids = w["identities"]
        _, pub = cycle(c, w, 0, 1)
        provider, = receipts.iterdir()
        first, _ = cycle(c, caller(c, "good", pub, TRUE, "y, x"), 1, 1)
        old, query = selected(first, pub, ids["pick"], False)
        prior = tables(c, "good")["verification_obligations"]
        before = set(receipts.iterdir())
        updated = change(c, opened(c, "pairs"), "equivalent",
                         dict(fn, canonical_body="{ let value = x; return value; }", provided_contract=ids["bound"]),
                         dict(bind, interface=ids["pick_api"], expected_implementation=ids["pick"]))
        impl = updated["identities"]["pick"]
        _, replacement = cycle(c, updated, 1, 1)
        new_receipt, = set(receipts.iterdir()) - before
        repin = change(c, opened(c, "good"), "repin", pin(replacement))
        second, client = cycle(c, repin, 2, 0)
        new, same = selected(second, replacement, impl, True)
        assert query == same and prior == tables(c, "good")["verification_obligations"]
        assert {v["kind"] for v in prior.values()} == {"body_conformance", "public_refinement"}
        for key in ("required_contract_hash", "candidate_interface_hash", "caller_impl_hash"):
            assert old[key] == new[key]
        for key in ("verification_context_hash", "impl_hash", "candidate_version"):
            assert old[key] != new[key]
        assert old["implementation_proof"]["query_hash"] != new["implementation_proof"]["query_hash"]
        paths = [clean_git_package(root / (store + p["package_name"]), p) for p in (replacement, client)]
        print(store, query, old["verification_context_hash"], new["verification_context_hash"])
    with session(binary, state, store) as c:
        ws = opened(c, "good")
        counts(verify(c, ws), 2, 0)
        new_receipt.write_bytes(provider.read_bytes())
        selected(counts(verify(c, ws), 1, 1), replacement, impl, True)
        changed = contract("stronger", "result == y", "y > x")
        changed["rules"].append(dict(kind="requires", predicate="x > 0"))
        result = counts(verify(c, caller(c, "strong", replacement, changed, "y, x")), 1, 1)
        assert selected(result, replacement, impl, False)[1] != query
        forged = contract("bound", "result == y", "x > y")
        bad = change(c, create(c, "forged"), "retain", forged, api, pin(replacement))
        bad = change(c, bad, "forward", TRUE, *export("forged", "claim", "pairs::pick(y, x)", "correct", SIG))
        refused = c.call("verify_workspace", scope(bad))
        assert not refused["dependency_upgrade"]["ok"] and not refused["report"]["report"]["checks"]
        assert c.call("commit_workspace", scope(bad), succeeds=False)["code"] == "VerificationFailed"
    with session(binary, root / ("clean-" + store), store) as c:
        for path in paths:
            assert c.call("import_package", dict(path=str(path)))["verification_status"] == "unchecked"
        ws = opened(c, "good")
        # Import of the consumer has already checked its provider.
        receipt, = (root / ("clean-" + store) / "proof-cache").iterdir()
        assert receipt.name == new_receipt.name
        selected(counts(verify(c, ws), 1, 1), replacement, impl, False)
        counts(verify(c, ws), 2, 0)


if __name__ == "__main__":
    server, work = (Path(a).resolve() for a in sys.argv[1:])
    if not __debug__ or work.exists():
        raise SystemExit("requires assertions and fresh state")
    work.mkdir(parents=True)
    for backend in ("file", "sqlite"):
        test(server, work, backend)
