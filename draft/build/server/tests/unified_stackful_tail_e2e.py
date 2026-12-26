"""ADR-070 bounded scalar tails. Hosted runtime observations are UNCHECKED."""
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

from mcp_e2e import local, scope
from unified_cycle_e2e import apply, publish, verify
from unified_duplicates_e2e import create, session
from unified_fail_e2e import declaration
from unified_invocation_effects_e2e import ALL, SYNC, VERSION, WIDE, export, rule
from unified_stdlib_byte_sequence_e2e import clean_git_package


def spec(name, limit, guarded=True):
    d = declaration("InvalidInput")[0]
    d["id"] = name
    d["rules"].append(rule(limit))
    if guarded:
        d["rules"].append(dict(kind="requires", predicate="value >= 0"))
    return d


def caller(c, pub, name, guarded):
    return apply(c, create(c, name), "tail", VERSION, spec("required", WIDE), spec("own", ALL, guarded),
                 dict(op="put_import", library="builtin", type="native_package", version=pub["version_hash"]),
                 dict(op="put_interface", id="need", name="builtin.work", signature=SYNC,
                      public_contract=local("required")),
                 *export(name, SYNC + " effects(suspends)", "{ return builtin::work(value); }", local("own")))


def observe(root, built, level):
    assert built["verification_status"] == "unchecked"
    src = Path(__file__).resolve().parents[3] / "src/server"
    symbol = built["exports"]["fallible.work"]
    witness = root / f"tail{level}.rs"
    witness.write_text(f"""
#[path = {json.dumps(str(src / 'native_fiber_stack.rs'))}] mod native_fiber_stack;
include!({json.dumps(str(src / 'native_local_tasks.rs'))});
use __llmlang_local_tasks::*;
use llmlang_native::{{LlmlangError, {symbol} as work}};
""" + """
fn main() {
    for cancelled in [false, true] {
        let first = task_cancel_new();
        let second = task_cancel_new();
        if cancelled { assert!(task_cancel(&first)); }
        let ran = std::cell::Cell::new(false);
        let result = task_run_cancellable_fiber_pair_i64(&first, || {
            ran.set(true);
            assert_eq!(work(0), Some(Err(LlmlangError::InvalidInput)));
            // A request is not a checkpoint in the selected tail.
            assert!(task_cancel(&first));
            assert!(!task_cancel(&first));
            let result = work(7);
            assert_eq!(result, Some(Ok(7)));
            result.map(|n| i64::from(n.unwrap()))
        }, &second, async { 23 }).unwrap();
        assert_eq!(ran.get(), !cancelled);
        assert_eq!(result.first, (!cancelled).then_some(7));
        assert_eq!(result.second, Some(23));
    }
}
""")
    exe = witness.with_suffix("")
    subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "--cfg", "llmlang_stackful",
                    "-Adead_code", "-Aunused_imports", "-C", f"opt-level={level}", str(witness),
                    "--extern", f"llmlang_native={built['artifact']}", "-o", str(exe)], check=True, timeout=90)
    subprocess.run([exe], check=True, timeout=15)


def run(binary, root, store):
    with session(binary, root / "source", store) as c:
        body = declaration("InvalidInput")[1]["canonical_body"]
        p = apply(c, create(c, "builtin"), "provider", VERSION, spec("spec", WIDE),
                  *export("builtin", SYNC, body, local("spec")))
        verify(c, p)
        pub = publish(c, p)
        bad = caller(c, pub, "unguarded", False)
        preview = c.call("verify_workspace", scope(bad))
        assert not preview["report"]["ok"]
        failure, = preview["failures"]
        assert failure["kind"] == "callee-precondition"
        evidence = failure["evidence"]
        assert evidence["status"] == "confirmed-contract"
        invalid = evidence["invalid_call"]
        assert invalid["interface_hash"] == bad["identities"]["need"]
        assert invalid["required_contract_hash"] == bad["identities"]["required"]
        assert invalid["arguments"]["value"] < 0
        assert c.call("commit_workspace", scope(bad), succeeds=False)["code"] == "VerificationFailed"
        good = caller(c, pub, "fallible", True)
        proof = verify(c, good)["dependency_upgrade"]
        edge, = proof["checks"]
        assert edge["call_site"] == "/canonical_body/body/statements/0/value"
        assert edge["candidate_version"] == pub["version_hash"]
        assert edge["required_contract_hash"] == good["identities"]["required"]
        assert edge["caller_impl_hash"] == good["identities"]["work"]
        package = publish(c, good)
        request = dict(package_name="fallible", target="linux-x86_64", expected_version_hash=package["version_hash"])
        inputs = c.call("build_package", request)["build_inputs"]
        assert inputs["feature_contexts"] == proof["feature_contexts"]
    with session(binary, root / "restore", store) as c:
        for item in (pub, package):
            restored = c.call("import_package", dict(path=str(clean_git_package(root / item["package_name"], item))))
            assert restored["version_hash"] == item["version_hash"] and restored["imports"] == item["imports"]
    with session(binary, root / "restore", store) as c:
        for level in (0, 3):
            built = c.call("build_package", dict(request, optimize=bool(level)))
            assert built["build_inputs"]["feature_contexts"] == inputs["feature_contexts"]
            observe(root, built, level)
        print(store, package["version_hash"], "O0/O3 UNCHECKED")
    return request, proof["feature_contexts"]


if __name__ == "__main__":
    results = []
    for backend in ("file", "sqlite"):
        with TemporaryDirectory() as folder:
            results.append(run(Path(sys.argv[1]).resolve(), Path(folder), backend))
    assert results[0] == results[1]
