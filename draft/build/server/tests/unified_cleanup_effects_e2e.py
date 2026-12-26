"""ADR-063/070 exact associated drops through HTTP MCP and native emission."""
from copy import deepcopy
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

from unified_affine_paths import FORMS, RELEASE, execute, operation
from unified_invariant_constructor import apply, create, scope, session
from unified_nested_cleanup import attempt, capture_compiler, definitions, factory, reset
from unified_scheduling_effects_e2e import ZERO, WIDE, rule, reject
from unified_stdlib_byte_sequence_e2e import clean_git_package

KEYS = ("whole", "branch", "part", "last")


def setup(c, public="plain", private="strict", last=13, release=RELEASE):
    ops = definitions()
    ops[0]["rules"] = [rule(WIDE)]
    for key, rules in [("strict", [rule(ZERO)]), ("unknown", []),
                       ("blocking", [rule("effects { allows_up_to(thread_block) }")])]:
        ops.append(dict(op="put_contract", id=key, rules=rules))
    base = apply(c, create(c, "nested"), "base", ops)
    ids = base["identities"]
    drops = []
    for key, value in [("part", 11), ("branch", 12), ("last", last), ("whole", 14)]:
        ops = reset(key, ids, value)
        if key == "whole":
            ops[0]["canonical_body"] = release
        ops[0]["provided_contract"] = ids[private if key == "last" else "strict"]
        ops[1]["public_contract"] = ids[public if key == "last" else "plain"]
        drops.extend(ops)
    released = apply(c, base, "release", drops)
    ids.update(released["identities"])
    return released, ids


def controls(c):
    # Last is destroyed on the partial error path before Branch and Part.
    for public, private, reason in [("blocking", "strict", "thread_block"),
                                    ("unknown", "unknown", "missing record cleanup scheduling bound"),
                                    ("strict", "plain", "kernel_entry")]:
        w, ids = setup(c, public, private)
        made = apply(c, w, "factory", factory(ids))
        reject(c, apply(c, made, "prefix", attempt(ids, 2)), reason)
    w, ids = setup(c)
    strict = operation(ids, "early", *FORMS["fallible"])
    strict[0]["provided_contract"] = strict[1]["public_contract"] = ids["strict"]
    reject(c, apply(c, w, "early", strict), "kernel_entry")
    w, ids = setup(c)
    for i, prefix in enumerate(("task_fiber_cancel_current();", "drop(self.tail);", "other::release(self);")):
        bad = reset("whole", ids, 14)
        bad[0]["canonical_body"] = RELEASE.replace("{", "{ " + prefix)
        error = apply(c, w, f"unsupported{i}", bad[:1], succeeds=False)
        assert error["code"] in ("InvalidArguments", "ValidationFailed"), error
    wrong = reset("part", ids, 1)
    wrong[1]["name"] = "nested.Whole.release"
    error = apply(c, w, "wrong", wrong, succeeds=False)
    assert error["code"] in ("InvalidArguments", "ValidationFailed", "Conflict"), error
    w, ids = setup(c, release=RELEASE.replace("= snapshot;", "= snapshot + 1i64;"))
    reject(c, w, "unclassified helper")
    w, ids = setup(c, last=0)
    preview = c.call("verify_workspace", scope(w))
    checks = preview["report"]["report"]["state_mutation_checks"]
    assert not preview["report"]["ok"]
    assert any(r["implementation_hash"] == ids["lastrelease"] and r["status"] == "REJECTED" for r in checks)
    assert c.call("commit_workspace", scope(w), succeeds=False)["code"] == "VerificationFailed"


def run(server, root, store):
    with session(server, root/"author", store) as c:
        controls(c)
        released, ids = setup(c)
        providers = {k: ids[k+"release"] for k in KEYS}
        made = apply(c, released, "factory", factory(ids))
        start = made["identities"]["start"]
        w = apply(c, made, "construct", attempt(ids, 2))
        ids.update(w["identities"])
        for key, form in FORMS.items():
            ops = operation(ids, key, *form)
            if key in ("transfer", "observe"):
                # Neither borrowed access nor successful transfer drops the owner.
                ops[0]["provided_contract"] = ops[1]["public_contract"] = ids["strict"]
            w = apply(c, w, key, ops)
            ids.update(w["identities"])
        proof = c.call("verify_workspace", scope(w))
        assert proof["report"]["ok"], str(proof["report"])[:400]
        report = proof["report"]["report"]
        checks = report["state_mutation_checks"]
        assert len(checks) == 37 and all(r["status"] == "VERIFIED" for r in checks)
        for key, expected in [("finish", {"destroy"}), ("fallible", {"destroy", "transfer"}),
                              ("transfer", {"transfer"}), ("observe", {"borrow"})]:
            selected = [r for r in checks if r["implementation_hash"] == ids[key]]
            assert {r["owner_exit"] for r in selected} == expected
            if key in ("finish", "fallible"):
                assert {r["exit"] for r in selected} == {"early", "normal"}
            for r in selected:
                assert ("cleanup_sequence" in r) == (r["owner_exit"] == "destroy")
                assert [v["callee_impl_hash"] for v in r["selected_cleanups"]] == list(providers.values())
        constructed = [r for r in report["state_construction_checks"] if r["implementation_hash"] == ids["make2"]]
        assert len(constructed) == 4
        for r in constructed:
            assert r["status"] == "VERIFIED"
            sequence = r["cleanup_sequence"]
            assert [v["callee_impl_hash"] for v in sequence] == list(providers.values())
            assert all(v["interface_hash"] and v["required_contract_hash"] == ids["plain"]
                       and v["provided_contract_hash"] == ids["strict"] for v in sequence)
            assert [v["callee_impl_hash"] for v in r["partial_initialization"]["cleanup_sequence"]] == [
                providers[k] for k in ("last", "branch", "part")]
        contexts = proof["dependency_upgrade"]["feature_contexts"]
        package = c.call("commit_workspace", scope(w))
        assert contexts and package["dependency_upgrade"]["feature_contexts"] == contexts
        checkout = clean_git_package(root/"git", package)
    with session(server, root/"restore", store) as c:
        restored = c.call("import_package", dict(path=str(checkout)))
        assert restored["version_hash"] == package["version_hash"]
    rustc = os.environ.get("RUSTC", "rustc")
    with patch.dict(os.environ, {"RUSTC":capture_compiler(root, rustc)}), session(server, root/"restore", store) as c:
        req = dict(package_name="nested", target="linux-x86_64", expected_version_hash=package["version_hash"])
        for level in (0, 3):
            built = c.call("build_package", dict(req, optimize=bool(level)))
            assert built["verification_status"] == "unchecked"
            inputs = built["build_inputs"]
            assert inputs["feature_contexts"] == contexts
            execute(root, built, level, rustc, providers, start)
            stale = deepcopy(inputs)
            if level:
                stale["feature_contexts"].pop()
            else:
                next(b for b in stale["bindings"] if b["impl_hash"] == providers["part"])["impl_hash"] = providers["last"]
            refused = c.call("build_package", dict(req, optimize=bool(level), expected_build_inputs=stale), succeeds=False)
            assert refused["code"] == "MissingDependency", refused
        print(store, package["version_hash"], len(contexts), "contexts, O0/O3 UNCHECKED and trace")
    return package["version_hash"], contexts


if __name__ == "__main__":
    results = []
    for backend in ("file", "sqlite"):
        with TemporaryDirectory() as folder:
            results.append(run(Path(sys.argv[1]).resolve(), Path(folder), backend))
    assert results[0] == results[1]
