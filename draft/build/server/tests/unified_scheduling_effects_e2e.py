"""ADR-070 current callable rules through ordinary HTTP MCP."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from mcp_e2e import local, scope
from unified_duplicates_e2e import create, session
from unified_cycle_e2e import apply, publish, verify
from unified_computation_e2e import ASYNC, NAME, definitions
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_stdlib_vector_e2e import run_native_witness
from unified_size_spelling_e2e import digest

ZERO = "effects { allows() }"
WIDE = "effects { allows(kernel_entry) }"
SIG = "() -> I32"
TARGET = {"arch": "x86_64", "os": "linux"}


def rule(text):
    return {"kind": "scheduling_effects", "predicate": text}


def contract(name, clause):
    rules = [] if clause is None else [rule(clause)]
    return {"op": "put_contract", "id": name, "rules": rules + [
        {"kind": "ensures", "predicate": "result == 7"}]}


def author(c, name, own=ZERO, public=ZERO, body="{ return 7i32; }", extra=()):
    return apply(c, create(c, name), "author",
                 {"op": "set_version", "version": "1", "expected_version": None},
                 contract("own", own), contract("public", public), *extra,
                 {"op": "put_function", "id": "value", "signature": SIG,
                  "canonical_body": body, "provided_contract": local("own")},
                 {"op": "put_interface", "id": "api", "name": f"{name}.value",
                  "signature": SIG, "public_contract": local("public")},
                 {"op": "bind", "interface": local("api"), "implementation": local("value"),
                  "expected_implementation": None, **TARGET})


def consumer(c, name, pub, own, retained):
    slot = pub["package_name"]
    return author(c, name, own, own, f"{{ return {slot}::value(); }}", [
        contract("req", retained),
        {"op": "put_import", "library": slot, "type": "native_package",
         "version": pub["version_hash"]},
        {"op": "put_interface", "id": "need", "name": f"{slot}.value",
         "signature": SIG, "public_contract": local("req")}])


def reject(c, w, reason):
    for tool in ("verify_workspace", "commit_workspace"):
        error = c.call(tool, scope(w), succeeds=False)
        assert error["code"] == "ValidationFailed" and reason in error["message"], error


def nested(c, name, limit):
    w = apply(c, create(c, name), "leaf", contract("strict", ZERO), contract("wide", WIDE),
              {"op": "put_function", "id": "leaf", "signature": SIG,
               "canonical_body": "{ return 7i32; }", "provided_contract": local("wide")})
    ids = w["identities"]
    # Even a branch the optimizer could erase must be checked.
    body = ('{ let n = 7i64; if n == 7i64 { return 7i32; } else { '
            f'return call("{ids["leaf"]}", "{ids["wide"]}"); }} }}')
    return apply(c, w, "outer", {"op": "set_version", "version": "1", "expected_version": None},
                 {"op": "put_function", "id": "outer", "signature": SIG,
                  "canonical_body": body, "provided_contract": ids[limit]},
                 {"op": "put_interface", "id": "api", "name": f"{name}.value",
                  "signature": SIG, "public_contract": ids[limit]},
                 {"op": "bind", "interface": local("api"), "implementation": local("outer"),
                  "expected_implementation": None, **TARGET})


def clauses(c):
    w = create(c, "masks")
    for i, rules in enumerate([
        [rule(ZERO), rule(WIDE)], [rule("effects {}")], [rule("effects { allows(foo) }")],
        [rule("effects { allows(kernel_entry,kernel_entry) }")],
        [rule("effects { allows() allows_up_to(thread_block) }")],
        [rule({"scheduling_effects": {"allowed_mask": 0}})], [{"kind": "scheduling_effects"}],
        [dict(rule(ZERO), error_label="bad")], [dict(rule(ZERO), allowed_features=[])],
        [dict(rule(ZERO), check_boundary="dynamic")],
    ]):
        c.call("apply_change_set", {**scope(w), "idempotency_key": f"negative{i}",
               "operations": [{"op": "put_contract", "id": "bad", "rules": rules}]}, succeeds=False)
    names = ["kernel_entry", "coroutine_switch", "coroutine_wait", "thread_switch", "thread_block"]
    masks = [n for n in range(32) if not n & 4 or n & 2]
    def clause(n):
        return "effects { allows(" + ",".join(x for i, x in enumerate(names) if n & (1 << i)) + ") }"
    staged = apply(c, w, "normalized", *(contract(f"mask{n}", clause(n)) for n in masks),
                   contract("alias", "effects{ allows_up_to(coroutine_wait) forbids(kernel_entry) }"),
                   contract("absent", None), contract("exclusion", "effects { forbids(thread_switch) }"))
    ids = staged["identities"]
    assert ids["mask6"] == ids["alias"] and ids["mask7"] == ids["exclusion"]
    assert len(set(ids.values())) == len(masks) + 1 == 25


def rows(c):
    rules = c.call("inspect_spg", {"package_name": "sched", "mode": "raw"})["tables"]["contract_rules"]
    masks = {}
    for row in rules.values():
        if row["kind"] == "scheduling_effects":
            mask = row["predicate"]["schedulingEffects"]["allowedMask"]
            masks[mask] = row["contractHash"]
            content = rule({"scheduling_effects": {"allowed_mask": mask}})
            assert row["ruleHash"] == digest("llmlang-spg-content/v1", {
                "key": "llmlang-server-rule-v1", "content": content})
    return masks


def run(binary, root, store):
    with session(binary, root / "state", store) as c:
        clauses(c)
        # A permissive contract cannot authorize an unsupported coroutine
        # boundary or override the intrinsic thread-block restriction.
        coroutine = apply(c, create(c, NAME), "coroutine",
                          {"op": "set_version", "version": "1", "expected_version": None},
                          {"op": "put_contract", "id": "any",
                           "rules": [rule("effects { allows_up_to(thread_block) }")]},
                          *definitions("work", ASYNC, "{ return value; }", local("any")))
        reject(c, coroutine, "unsupported callback helper effect or ABI")
        positive = verify(c, nested(c, "nested", "wide"))
        assert len(positive["dependency_upgrade"]["feature_contexts"]) == 2
        reject(c, nested(c, "narrow", "strict"), "kernel_entry")
        provider = author(c, "sched", public=WIDE)
        proof = verify(c, provider)
        assert len(proof["dependency_upgrade"]["feature_contexts"]) == 2
        pub = publish(c, provider)
        masks = rows(c)
        assert masks == {0: provider["identities"]["own"], 1: provider["identities"]["public"]}
        valid = consumer(c, "caller", pub, WIDE, WIDE)
        checks = verify(c, valid)["dependency_upgrade"]
        assert checks["ok"] and checks["feature_contexts"]
        caller = publish(c, valid)
        reject(c, consumer(c, "tight", pub, ZERO, WIDE), "wider bound")
        reject(c, consumer(c, "weak", pub, ZERO, ZERO), "wider bound")
        reject(c, consumer(c, "absent", pub, ZERO, None), "missing bound")
        reject(c, author(c, "missing", None), "missing bound")
        reject(c, author(c, "wider", WIDE), "kernel_entry")
        reject(c, author(c, "helper", body="{ return 6i32 + 1i32; }"), "unproved scheduling helper")
        plain = publish(c, author(c, "unbounded", public=None))
        reject(c, consumer(c, "implicit", plain, ZERO, ZERO), "missing bound")
        false_post = author(c, "falsepost", body="{ return 8i32; }")
        failed = c.call("verify_workspace", scope(false_post))["report"]
        assert not failed["ok"] and failed["code"] == "VerificationFailed"
        witness, = failed["report"]["checks"][0]["body_counterexamples"]
        assert witness["status"] == "confirmed-source" and witness["observed_outcome"]["value"] == 8
        assert c.call("commit_workspace", scope(false_post), succeeds=False)["code"] == "VerificationFailed"
        request = {"package_name": "caller", "target": "linux-x86_64",
                   "expected_version_hash": caller["version_hash"]}
        inputs = c.call("build_package", request)["build_inputs"]
        assert set(checks["feature_contexts"]) <= set(inputs["feature_contexts"])
    with session(binary, root / "state", store) as c:
        assert rows(c) == masks
        c.call("build_package", dict(request, expected_version_hash=pub["version_hash"]), succeeds=False)
        stale = dict(inputs, feature_contexts=proof["dependency_upgrade"]["feature_contexts"])
        error = c.call("build_package", dict(request, expected_build_inputs=stale), succeeds=False)
        assert error["code"] == "MissingDependency", error
    with session(binary, root / "clean", store) as c:
        for package in (pub, caller):
            path = clean_git_package(root / package["package_name"], package)
            if package == pub:
                dump = path / "contract_rules.dump"
                original = dump.read_bytes()
                # Replace zero by another valid mask under an old rule identity.
                zero = bytes.fromhex("32043a020800")
                assert original.count(zero) == 1
                dump.write_bytes(original.replace(zero, bytes.fromhex("32043a020801")))
                c.call("import_package", {"path": str(path)}, succeeds=False)
                dump.write_bytes(original)
            imported = c.call("import_package", {"path": str(path)})
            assert all(imported[k] == package[k] for k in ("version_hash", "imports", "package_name"))
        assert rows(c) == masks
        for level in (0, 3):
            built = c.call("build_package", dict(request, optimize=bool(level)))
            assert built["verification_status"] == "unchecked"
            assert inputs["feature_contexts"] == built["build_inputs"]["feature_contexts"]
            symbol = built["exports"]["caller.value"]
            run_native_witness(root, built, level, "observe",
                               f"fn main() {{ assert_eq!(llmlang_native::{symbol}(), Ok(7)); }}")
        print(store, pub["version_hash"], caller["version_hash"], "O0/O3 UNCHECKED")
        return masks, inputs["feature_contexts"]


if __name__ == "__main__":
    results = []
    for backend in ("file", "sqlite"):
        with TemporaryDirectory() as folder:
            results.append(run(Path(sys.argv[1]).resolve(), Path(folder), backend))
    assert results[0] == results[1]
