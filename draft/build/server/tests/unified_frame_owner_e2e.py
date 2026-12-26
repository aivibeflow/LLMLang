"""One concrete non-Copy owner transferred into a local cancellable pair."""
from copy import deepcopy
import os
import re
import subprocess
import sys
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch

from mcp_e2e import scope
from unified_retained_completion_e2e import damage
from unified_stdlib_vector_e2e import run_native_witness
from unified_hosted_e2e import definition, setup, ROOT, TASK
from unified_completion_contracts_e2e import contract
from unified_parent_cleanup import declaration, cleanup
from unified_duplicates_e2e import create, session
from unified_nested_cleanup import capture_compiler
from unified_scheduling_effects_e2e import ZERO, WIDE, rule
from unified_size_spelling_e2e import apply
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_cycle_e2e import verify, publish

NAME = "frames"
RUN = """{
    let a = builtin::task_cancel_new();
    let b = builtin::task_cancel_new();
    let work = frames::hold(owner);
    let saved = work;
    match builtin::task_run_cancellable_pair_i64(&a, saved, &b, frames::peer()) {
        Some(pair) => match (pair.first, pair.second) {
            (Some(7), Some(19)) => 0i64,
            _ => 1i64,
        },
        None => 2i64,
    }
}"""


CANCEL = """{
    if builtin::task_cancel(peer) { return 5i64; }
    6i64
}"""
PARK = RUN.replace("frames::peer()", "frames::cancel(&a)").replace("(Some(7), Some(19))", "(None, Some(5))")
PRE = RUN.replace("let work =", """let first = builtin::task_cancel_new();
    let second = builtin::task_cancel_new();
    match builtin::task_run_cancellable_pair_i64(&first, frames::cancel(&a), &second, frames::peer()) {
        Some(pair) => match (pair.first, pair.second) {
            (Some(5), Some(19)) => (),
            _ => return 1i64,
        },
        None => return 2i64,
    }
    let work =""").replace("(Some(7), Some(19))", "(None, Some(19))")
REFUSE = RUN.replace("&b, frames::peer()", "&a, frames::peer()")
STOP = """{
    if !builtin::task_cancel(peer) { return 6i64; }
    builtin::task_yield().await;
    7i64
}"""
SELF = RUN.replace("hold(owner)", "stop(&a, owner)").replace("Some(7)", "None")
WIN = RUN.replace("hold(owner)", "win(&a, owner)").replace("Some(7)", "Some(5)")
EARLY = PRE.replace("&second, frames::peer()", "&first, frames::peer()")
CASES = {"run": RUN, "park": PARK, "precancel": PRE, "refuse": REFUSE,
         "selfstop": SELF, "winner": WIN, "early": EARLY}


def witness(root, built, ids, rustc, level, tree=None, mixed=False):
    calls = []
    for amount, key in enumerate(CASES, 1):
        fn = built["exports"][NAME+"."+key]
        expected = 2 if key in ("refuse", "early") else 0
        value = tree.literal(amount) if tree else f"Part {{ amount: {amount} }}"
        calls.append(f"assert_eq!(llmlang_native::{fn}({value}), {expected});")
    prefix = f"use llmlang_native::Record_{ids['part']} as Part; fn main() {{"
    if tree:
        prefix = f"use llmlang_native::{{Record_{ids['leaf']} as Leaf, Record_{ids['branch']} as Branch}};" + prefix
    run_native_witness(root, built, level, "frame", prefix + "".join(calls) + "}")
    source = (root / f"input{level}.rs").read_text()
    for key in (("partrelease", "hold", "branchrelease", "leafrelease") if tree else ("partrelease", "hold")):
        pattern = r"(fn\s+llmlang_source_" + ids[key] + r"\s*\(\s*(\w+)\s*:[^{}]*?\{)"
        if mixed and key == "hold":
            pattern = pattern.replace(r"\(\s*", r"\([^,]+,\s*")
        member = {"branchrelease":"branch_amount", "leafrelease":"leaf_amount"}.get(key,"amount")
        source, hits = re.subn(pattern, lambda m: m[1] + f'crate::trace("{key}", {m[2]}.{member});', source)
        assert hits == 1, (key, hits)
    source += """
static EVENTS: std::sync::Mutex<Vec<(&'static str,i64)>> = std::sync::Mutex::new(Vec::new());
fn trace(key:&'static str, value:i64) { EVENTS.lock().unwrap().push((key,value)); }
pub fn events() -> Vec<(&'static str,i64)> { std::mem::take(&mut *EVENTS.lock().unwrap()) }
"""
    path = root / f"traced{level}.rs"
    path.write_text(source)
    artifact = root / f"libobserved{level}.rlib"
    subprocess.run([rustc, "--edition=2021", "--crate-type=rlib", "-Awarnings",
                    "-C", f"opt-level={level}", str(path), "-o", str(artifact)], check=True, timeout=60)
    trace = """assert_eq!(llmlang_native::events(), vec![("hold",1),("partrelease",1),
        ("hold",2),("partrelease",2),("partrelease",3),("partrelease",4),
        ("partrelease",5),("partrelease",6),("partrelease",7)]);"""
    if tree:
        trace = tree.trace()
    run_native_witness(root, {"artifact":str(artifact)}, level, "trace", prefix + "".join(calls) + trace + "}")


def controls(c, w, ids, sig):
    for key, source in [
        ("duplicate", RUN.replace("let saved", "let another = frames::hold(owner); let saved")),
        ("leak", RUN.replace("frames::hold(owner)", "frames::peer()")),
        ("spent", RUN.replace("&a, saved", "&a, work")),
        ("mismatch", RUN.replace("frames::hold(owner)", "frames::cancel(owner)")),
    ]:
        bad = definition(NAME, key, sig, source)[0]
        error = apply(c, w, key, [dict(bad, provided_contract=ids["out"])], succeeds=False)
        assert error["code"] in ("InvalidArguments", "ValidationFailed"), error
    for key, operation in [("dispose", "drop(owner);"), ("unknown", "external::free(owner);")]:
        bad = definition(NAME, key, "async " + sig, "{ builtin::task_yield().await; " + operation + " 7i64 }")[0]
        error = apply(c, w, key, [dict(bad, provided_contract=ids["seven"])], succeeds=False)
        assert error["code"] in ("InvalidArguments", "ValidationFailed"), error


def evidence(report, ids, tree=None, mixed=False):
    assert report["primitive_boundaries"] and all(b["status"] == "ASSUMED" for b in report["primitive_boundaries"])
    checks = report["concurrency_checks"]
    assert all(r["status"] == "VERIFIED" for r in checks)
    assert any(r["implementation_hash"] == ids["partrelease"] and r["status"] == "VERIFIED"
               for r in report["state_mutation_checks"])
    owned = {}
    for key in (*CASES, "hold", "stop", "win"):
        rows = [r for r in checks if r["implementation_hash"] == ids[key]]
        assert rows
        for row in rows:
            ledger = row["completion"]["ownership"]
            edge = ledger["frame_release"]
            assert edge["callee_impl_hash"] == ids["partrelease"]
            assert edge["required_contract_hash"] == ids["public"] and edge["provided_contract_hash"] == ids["strict"]
            assert edge["public_allowed_mask"] == 1 and edge["interface_hash"] == ids["partrelease_api"]
            assert edge["type_hash"] == ids["parttype"] and edge["layout_hash"] == ids["partlayout"]
            assert edge["struct_impl_hash"] == ids["part"] and edge["invariant_contract"] == ids["partrules"]
            if tree:
                tree.check_edge(edge,ids)
            if mixed and key in CASES:
                target = {"selfstop": "stop", "winner": "win"}.get(key, "hold")
                worker = row["completion"]["workers"][NAME + "." + target]
                assert worker["implementation_hash"] == ids[target]
                assert worker["ownership"]["unpolled_drop"] == 1
                assert all(s["cancel_drop_parameter"] == 1 for s in worker["ownership"]["suspension_sites"])
            owned[key] = ledger
    for key in ("hold", "stop", "win"):
        slot = int(mixed or key != "hold")
        assert owned[key]["unpolled_drop"] == slot
        assert all(e["drop_parameter"] == slot for e in owned[key]["lexical_exit_sites"])
        if key != "win":
            assert owned[key]["suspension_sites"][0]["cancel_drop_parameter"] == slot
    if mixed:
        tree.check_mixed(owned)
    before, submitted = owned["precancel"]["pair_sites"]
    assert before["on_owner_exit"] == "drop_driver_parameter"
    assert submitted["on_owner_exit"] == "drop_in_frame"
    assert submitted["slots"][0]["pre_cancelled_at"] == before["site"]
    assert 7 not in owned["selfstop"]["pair_sites"][0]["slots"][0]["if_admitted_results"]
    assert 5 in owned["winner"]["pair_sites"][0]["slots"][0]["if_admitted_results"]
    assert not owned["refuse"]["pair_sites"][0]["may_admit"]
    return checks


def release_controls(binary, root, store, tree=None, mixed=False):
    with session(binary, root/"controls", store) as c:
        runtime = c.call("import_package", {"path": str(ROOT/"builtin")})
        for index, (required, provided, reason) in enumerate([
            ("allbits", "strict", "thread_block"),
            ("strict", "public", "wider provider"),
            ("plain", "plain", "missing frame release scheduling declaration"),
            ("public", "strict", "unclassified frame release helper"),
        ]):
            if tree:
                record = tree.declarations()
            else:
                record = declaration(NAME, "part", "amount")
                record[1]["cleanup"] = "release"
            w = apply(c, create(c, NAME), "record", [
                *setup(runtime, TASK), *record,
                dict(op="put_contract", id="strict", rules=[rule(ZERO)]),
                dict(op="put_contract", id="public", rules=[rule(WIDE)]),
                dict(op="put_contract", id="allbits", rules=[rule("effects { allows_up_to(thread_block) }")]),
                contract("seven", [7])])
            ids = w["identities"]
            drops = cleanup(NAME, "leaf" if tree else "part", ids, 11)
            if index == 3:
                drops[0]["canonical_body"] = "{ self.amount = self.amount + 1i64; }"
            drops[0]["provided_contract"] = ids[provided]
            drops[1]["public_contract"] = ids[required]
            if tree:
                tree.adapt(drops, "leaf")
                for key in ("part", "branch"):
                    release = cleanup(NAME, key, ids, 11)
                    tree.adapt(release, key)
                    release[0]["provided_contract"] = ids["strict"]
                    release[1]["public_contract"] = ids["public"]
                    drops.extend(release)
            w = apply(c,w,"release",drops)
            sig = 'async (owner: {"struct_impl_hash":"' + ids["part"] + '"}) -> I64'
            if mixed:
                sig = sig.replace("(owner:", "(peer: TaskCancelRef, owner:")
            op = definition(NAME,"hold",sig,"{ builtin::task_yield().await; 7i64 }")[0]
            refused = apply(c,w,"hold",[dict(op,provided_contract=ids["seven"])],succeeds=False)
            assert reason in refused["message"], refused


def exercise(binary, root, store, tree=None, mixed=False):
    release_controls(binary, root, store, tree, mixed)
    with session(binary, root/"author", store) as c:
        runtime = c.call("import_package", {"path": str(ROOT/"builtin")})
        if tree:
            record = tree.declarations()
        else:
            record = declaration(NAME, "part", "amount")
            record[1]["cleanup"] = "release"
        w = apply(c, create(c, NAME), "record", [
            *setup(runtime, TASK), *record,
            dict(op="put_contract", id="strict", rules=[rule(ZERO)]),
            dict(op="put_contract", id="public", rules=[rule(WIDE)]),
            contract("stopped", [6,7]), contract("cancelled", [5,6]), contract("seven", [7]), contract("nineteen", [19]), contract("out", [0,1,2])])
        ids = w["identities"]
        drops = cleanup(NAME, "part", ids, 11)
        drops[0]["provided_contract"] = ids["strict"]
        drops[1]["public_contract"] = ids["public"]
        if tree:
            for key in ("branch", "leaf"):
                release = cleanup(NAME,key,ids,11)
                tree.adapt(release, key)
                release[0]["provided_contract"] = ids["strict"]
                release[1]["public_contract"] = ids["public"]
                drops.extend(release)
        w = apply(c, w, "release", drops)
        ids.update(w["identities"])
        sig = '(owner: {"struct_impl_hash":"' + ids["part"] + '"}) -> I64'
        two = "async (peer: TaskCancelRef, " + sig[1:]
        hold = ("hold", "async " + sig, "{ builtin::task_yield().await; 7i64 }", "seven")
        cases = CASES
        if mixed:
            hold = ("hold", two, tree.RESUME, "stopped")
            cases = tree.mixed_cases()
        ops = []
        for name, signature, source, key in [
                ("stop", two, STOP, "stopped"), ("win", two, CANCEL, "cancelled"),
                hold,
                ("peer", "async () -> I64", "{ builtin::task_yield().await; 19i64 }", "nineteen"),
                ("cancel", "async (peer: TaskCancelRef) -> I64", CANCEL, "cancelled"),
                *((key, sig, body, "out") for key, body in cases.items())]:
            rows = definition(NAME, name, signature, source)
            rows[0]["provided_contract"] = rows[1]["public_contract"] = ids[key]
            ops.extend(rows)
        w = apply(c, w, "transfer", ops)
        ids.update(w["identities"])
        controls(c,w,ids,sig)
        if tree:
            tree.controls(c, w, ids, sig)
            if mixed:
                tree.mixed_controls(c, w, ids, sig, cases["run"])
        checks = verify(c, w)["report"]["report"]
        expected = evidence(checks,ids,tree,mixed)
        pub = publish(c, w)
        checkout = clean_git_package(root/"git", pub)
        if tree:
            pub, expected = tree.repin(c,pub,ids,expected,mixed)
            checkout = clean_git_package(root/"updated",pub)
        else:
            # The consumer AST stays unchanged when the selected release changes.
            replacement, _, bind = cleanup(NAME, "part", ids, 12)
            edit = apply(c, c.call("open_workspace", {"package_name": NAME}), "replace", [
                dict(replacement, provided_contract=ids["strict"]),
                dict(bind, interface=ids["partrelease_api"], expected_implementation=ids["partrelease"])])
            assert edit["identities"]["partrelease"] != ids["partrelease"]
            # The old provider remains in the workspace. Neither its cached
            # conformance nor a new binding can cover the unselected release.
            for tool in ("verify_workspace", "commit_workspace"):
                error = c.call(tool, scope(edit), succeeds=False)
                assert "unselected release implementation" in error["message"], error
    rustc = os.environ.get("RUSTC","rustc")
    compiler = capture_compiler(root,rustc)
    wrapper = Path(compiler)
    wrapper.write_text(wrapper.read_text().replace("and 'rlib' in args:", "and 'rlib' in args and 'llmlang_source_" + ids["hold"] + "' in pathlib.Path(args[-1]).read_text():"))
    with patch.dict(os.environ, {"RUSTC":compiler}), session(binary, root/"restore",store) as c:
        c.call("import_package", {"path":str(ROOT/"builtin")})
        assert c.call("import_package", {"path":str(checkout)})["version_hash"] == pub["version_hash"]
        assert evidence(verify(c,c.call("open_workspace",{"package_name":NAME}))["report"]["report"],ids,tree,mixed) == expected
    row = next(r for r in expected if r["implementation_hash"] == ids["run"])
    change = ("first", "right") if tree else ("frame_release", "frame_releasX")
    if mixed:
        change = ("detached", "retained")
    path, raw = damage(root/"restore"/"proof-cache", row, *change)
    with patch.dict(os.environ, {"RUSTC":compiler}), session(binary, root/"restore",store) as c:
        rebuilt = verify(c,c.call("open_workspace",{"package_name":NAME}))["report"]["report"]
        assert evidence(rebuilt,ids,tree,mixed) == expected and path.read_bytes() == raw
        assert rebuilt["reused_concurrency_checks"] == len(expected)-1
        for level in (0,3):
            built = c.call("build_package",dict(package_name=NAME,target="linux-x86_64",expected_version_hash=pub["version_hash"],optimize=bool(level)))
            assert built["verification_status"] == "unchecked"
            witness(root,built,ids,rustc,level,tree,mixed)
            stale = deepcopy(built["build_inputs"])
            if level:
                stale["feature_contexts"].pop()
            else:
                current, wrong = (ids["leafrelease"], ids["previous"]) if tree else (ids["partrelease"], ids["hold"])
                next(b for b in stale["bindings"] if b["impl_hash"] == current)["impl_hash"] = wrong
            error = c.call("build_package",dict(package_name=NAME,target="linux-x86_64",expected_version_hash=pub["version_hash"],
                       expected_build_inputs=stale,optimize=bool(level)),succeeds=False)
            assert error["code"] == "MissingDependency", error
            print(store, pub["version_hash"], level, len(checks["concurrency_checks"]), flush=True)


    return pub["version_hash"], expected


if __name__ == "__main__":
    with TemporaryDirectory() as path:
        results = [exercise(Path(sys.argv[1]).resolve(),Path(path)/store,store) for store in ("file","sqlite")]
        assert results[0] == results[1]
