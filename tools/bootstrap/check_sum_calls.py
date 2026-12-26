"""Closed ADR-046 applications through unified publication and native lowering."""
from pathlib import Path
import hashlib
import json
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

from check_parametric_sums import FORMS, operations
from bootstrap_current_unified_boundary_e2e import archived_function_rows, check_source_identities
from mcp_e2e import scope
from unified_cycle_e2e import create, publish, verify
from unified_framing_dispatch_e2e import graph_session as session
from unified_first_block_e2e import package_tables
from unified_size_spelling_e2e import apply, digest
from unified_stdlib_byte_sequence_e2e import clean_git_package
import regenerate_linux_io as io


VERSION = dict(op="set_version", version="1", expected_version=None)
SIGNATURE = "(value: Option<I64>, fallback: I64) -> I64"
FALLBACK = "{ options::or_else::<I64>(value, fallback) }"


def concrete(row):
    key, signature, _ = row
    binders, signature = signature.split(">", 1)
    types = "I64, U8" if "," in binders else "I64"
    args = ", ".join(p.split(":")[0] for p in signature[1:signature.index(")")].split(", ") if p)
    return key, signature.replace("T", "I64").replace("E", "U8"), f"{{ options::{key}::<{types}>({args}) }}"


def callers(owner, ids):
    forms = [concrete(f) for f in FORMS] + [
        ("owned", "(value: Option<ByteVec>, fallback: ByteVec) -> ByteVec",
         "{ options::or_else::<ByteVec>(value, fallback) }"),
        ("swap", "(error: I64, value: Option<U8>) -> Result<U8,I64>",
         "{ options::ok_or::<U8, I64>(value, error) }"),
        ("alternate", "(source: Option<I64>, other: I64) -> I64",
         "{ options::or_else::<I64>(source, other) }"),
    ]
    if owner == "options":
        forms.append(("direct", "(input: I64) -> Option<I64>",
                      '{ call::<I64>("' + ids["present"] + '", "' + ids["plain"] + '", input) }'))
    return [op for key, sig, text in forms for op in io.linux_function(owner, "use_" + key, sig, text)]


def pin(version):
    return dict(op="put_import", type="native_package", library="options", version=version)


def discovery(client, ws, ids, concrete_calls=False):
    before = client.call("inspect_spg", {"workspace_id": ws["workspace_id"]})
    for types, key in [([], "empty"), (["I64"], "present")]:
        rows = client.call("find_functions_by_parameter_types", {
            "scope": scope(ws), "target": "linux-x86_64",
            "parameters": [{"type": {"descriptor": t}} for t in types],
        })["matches"]
        assert not any(r["impl_hash"] in ids.values() for r in rows), rows
        if concrete_calls:
            assert any(r.get("interface_name") == "options.use_" + key for r in rows), rows
    assert client.call("inspect_spg", {"workspace_id": ws["workspace_id"]}) == before


def controls(client, base, ids):
    bad = [
        (SIGNATURE, FALLBACK.replace("::<I64>", value))
        for value in ("", "::<>", "::<_>", "::<T>", "::<I64, U8>", "::<U8>")
    ] + [
        (SIGNATURE, "{ value.or_else::<I64>(fallback) }"),
        (SIGNATURE, "{ let bound = value.or_else; bound(fallback) }"),
        (SIGNATURE, "{ options::or_else::<I64>(value) }"),
        (SIGNATURE, "{ options::or_else::<I64>(fallback, value) }"),
        (SIGNATURE, "{ options::or_else::<I64>(&value, fallback) }"),
        (SIGNATURE, "{ options::or_else::<I64>(value, fallback, fallback) }"),
        (SIGNATURE, "{ options::missing::<I64>(value, fallback) }"),
        (SIGNATURE.replace("-> I64", "-> U8"), FALLBACK),
        (SIGNATURE.replace("value", "self"), FALLBACK.replace("value", "self")),
        ("() -> Option<I64>", "{ options::empty() }"),
        ("(value: I64) -> Result<I64,U8>", "{ options::success::<I64>(value) }"),
        ("(value: I64) -> Result<I64,U8>", "{ options::success::<U8,I64>(value) }"),
        ("(a: Option<ByteVec>, b: Option<ByteVec>) -> Option<ByteVec>",
         "{ options::or_option::<ByteVec>(a, a) }"),
        ("(value: ByteVec) -> Option<ByteVec>",
         "{ let out = options::present::<ByteVec>(value); options::present::<ByteVec>(value) }"),
    ]
    for provider, required in [("0"*64, ids["plain"]), (ids["or_else"], "0"*64),
                               (ids["present"], ids["plain"]), (ids["error_or"], ids["plain"])]:
        bad.append((SIGNATURE, '{ call::<I64>("' + provider + '", "' + required + '", value, fallback) }'))
    for i, (sig, body) in enumerate(bad):
        ops = io.linux_function("options", "invalid", sig, body)
        r = apply(client, base, f"reject{i}", [io.PLAIN, *ops], succeeds=False)
        if i in (0, 1, 2, 3, 6, 7, 10, 14, 15, 19):
            assert r["code"] == "InvalidArguments", r
        else:
            assert r["code"] == "ValidationFailed", r
    for label, args in [("scope", dict(arch="aarch64")), ("contract", {})]:
        ops = io.linux_function("options", "invalid", SIGNATURE, FALLBACK)
        ops[0].update(args)
        plain = io.PLAIN if args else dict(io.PLAIN, rules=[dict(kind="ensures", predicate="result == 0")])
        rejection = apply(client, base, label, [plain, *ops], succeeds=False)
        assert "Linux x86-64 and an empty contract" in rejection["message"], rejection


def stage(client):
    initial = apply(client, create(client, "options"), "generic", [VERSION, io.PLAIN,
                    *(op for row in FORMS for op in operations(*row))])
    ids = initial["identities"]
    discovery(client, initial, ids)
    controls(client, initial, ids)
    local = apply(client, initial, "local", [io.PLAIN, *callers("options", ids)])
    discovery(client, local, ids, True)
    verify(client, local)
    provider = publish(client, local)
    req = [operations(*f)[1] for f in FORMS]
    ws = create(client, "client")
    base = apply(client, ws, "imports", [VERSION, io.PLAIN, pin(provider["version_hash"]), *req])
    calls = callers("client", ids)
    full = apply(client, base, "calls", [io.PLAIN, *calls])
    result = verify(client, full)
    checks = result["dependency_upgrade"]["checks"]
    assert len(checks) == 14
    assert all(c["implementation_proof"]["backend"] == "parametric_sum"
               and c["implementation_proof"]["provider"] == c["impl_hash"]
               and c["refinement_proof"] == "identical_empty_contract" for c in checks)
    assert result["cache_stats"]["certificates"] == dict(generated=0, replayed=0)
    assert result["cache_stats"]["direct_z3_checks_started"] == 0
    consumer = publish(client, full)
    obligations = package_tables(client, "client")["verification_obligations"]
    assert {c["implementation_proof"]["obligation_hash"] for c in checks} == {
        k for k, v in obligations.items() if v["kind"] == "call_compatibility"}
    return [(provider, local["identities"]), (consumer, full["identities"])], ids


def witness(work, built, level, owner):
    names = [k for k, _, _ in FORMS] + ["alternate", "swap", "owned"]
    direct = ""
    if owner == "options":
        names.append("direct")
        direct = "assert_eq!(direct(n), Some(n));"
    source = "".join(f"use restored::{built['exports'][owner+'.use_'+k]} as {k};\n" for k in names)
    source += """
use std::alloc::{GlobalAlloc,Layout,System};
use std::sync::atomic::{AtomicUsize,Ordering::SeqCst};
static FIRST: AtomicUsize = AtomicUsize::new(0);
static SECOND: AtomicUsize = AtomicUsize::new(0);
static DROPS: AtomicUsize = AtomicUsize::new(0);
struct Monitor;
#[global_allocator] static WATCH: Monitor = Monitor;
unsafe impl GlobalAlloc for Monitor {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {System.alloc(layout)}
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if ptr as usize == FIRST.load(SeqCst) { DROPS.fetch_add(1, SeqCst); }
        if ptr as usize == SECOND.load(SeqCst) { DROPS.fetch_add(10, SeqCst); }
        System.dealloc(ptr, layout);
    }
}
fn main() {
    assert_eq!(empty(), None);
    for n in [i64::MIN, -1, 0, 1, i64::MAX] {
        DIRECT
        assert_eq!(present(n), Some(n));
        assert_eq!(success(n), Ok(n));
        assert_eq!(failure(255), Err(255));
        for opt in [None, Some(n)] {
            assert_eq!(or_else(opt, 5), opt.unwrap_or(5));
            assert_eq!(alternate(opt, 5), opt.unwrap_or(5));
            assert_eq!(or_option(opt, Some(3)), opt.or(Some(3)));
            assert_eq!(ok_or(opt, 7), opt.ok_or(7));
            assert_eq!(swap(n, opt.map(|_|255)), opt.map(|_|255).ok_or(n));
        }
        for res in [Ok(n), Err(7u8)] {
            assert_eq!(error_or(res, 6), res.err().unwrap_or(6));
            assert_eq!(error_option(res), res.err());
            assert_eq!(unwrap_or(res, 9), res.unwrap_or(9));
            assert_eq!(or_result(res, Ok(9)), res.or(Ok(9)));
        }
    }
    let a = vec![1;12347];
    let b = vec![2;12349];
    FIRST.store(a.as_ptr() as usize, SeqCst);
    SECOND.store(b.as_ptr() as usize, SeqCst);
    let out = owned(Some(a),b);
    assert_eq!(out.as_ptr() as usize, FIRST.load(SeqCst));
    assert_eq!(DROPS.load(SeqCst),10);
    drop(out);
    assert_eq!(DROPS.load(SeqCst),11);
    FIRST.store(0,SeqCst);
    SECOND.store(0,SeqCst);
    let c = vec![3;12351];
    SECOND.store(c.as_ptr() as usize, SeqCst);
    let out = owned(None,c);
    assert_eq!(out.as_ptr() as usize, SECOND.load(SeqCst));
    assert_eq!(DROPS.load(SeqCst),11);
    drop(out);
    assert_eq!(DROPS.load(SeqCst),21);
}
""".replace("DIRECT", direct)
    subprocess.run([io.compile_witness(work, built, level, owner, source)], check=True, timeout=30)


def hashed(*items):
    return hashlib.sha256(json.dumps(items, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def vectors(tables, ids, providers, version, inputs, imported):
    functions = tables["functions"]
    pin = ids["use_or_else"]
    row = functions[pin]
    alternate = functions[ids["use_alternate"]]
    assert alternate["bodyHash"] == row["bodyHash"] and alternate["implHash"] != pin
    assert alternate["canonicalBody"] == row["canonicalBody"].replace("value, fallback", "source, other")
    contract = providers["plain"]
    api = providers["or_else_api"]
    call = dict(arguments=[0, 1], signature=dict(parameters=["Option<T>", "T"], result="T"),
                type_arguments=["I64"])
    if imported:
        call.update(kind="package_call", reference=dict(
            package_slot="options", qualified_interface="options.or_else",
            required_contract_hash=contract, required_interface_hash=api,
            function_signature_hash="00cf24b7401e1b03ff0e39d932e9db2d97c4d6870c58b432bb2fa36119622823"))
    else:
        call.update(kind="interface_call", interface="options.or_else",
                    reference=dict(impl_hash=providers["or_else"], required_contract_hash=contract))
    expected = dict(encoding_version=1, body=dict(kind="parametric_sum_call", call=call,
                    parameters=["Option<I64>", "I64"], result="I64"))
    assert expected == row["semanticBody"]
    assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", expected)
    edges = {r["callerImplHash"]: r for r in tables["verification_obligations"].values()
             if r["kind"] == "call_compatibility"}
    assert len(edges) == (14 if imported else 15)
    for short, target, args in [("or_else", "or_else", ["I64"]), ("alternate", "or_else", ["I64"]),
                                ("owned", "or_else", ["ByteVec"]), ("ok_or", "ok_or", ["I64", "U8"]),
                                ("swap", "ok_or", ["U8", "I64"]), ("error_or", "error_or", ["I64", "U8"])]:
        exact = target == "error_or"
        binding = dict(target_arch="x86_64", target_os="linux", binding_arch="x86_64" if exact else "",
                       binding_os="linux" if exact else "", interface=dict(
                           name="options."+target, version_hash=version, interface_hash=providers[target+"_api"],
                           required_contract_hash=contract))
        if imported:
            binding.update(provider_inputs_hash=hashed("llmlang-dependent-provider-inputs/v1", version, {}))
        context = {k: inputs[k] for k in ("language_version", "language_component_registry_digest")}
        context.update(binding=binding, type_arguments=args, caller_provided_contract_hash=contract,
                       callee_provided_contract_hash=contract)
        ctx = hashed("llmlang-verification-context/v1", context)
        caller = ids["use_"+short]
        edge = edges[caller]
        assert ctx == edge["verificationContextHash"], (context, edge)
        assert edge["calleeImplHash"] == providers[target]
        assert edge["obligationHash"] == hashed("llmlang-verification-obligation/v1", dict(
            kind="call_compatibility", caller_impl_hash=caller, callee_impl_hash=providers[target],
            caller_required_contract_hash=contract, verification_context_hash=ctx))


def run(server, work):
    with session(server, work / "author", "file") as client:
        pubs, providers = stage(client)
        archives = [(clean_git_package(work / p["package_name"], p), package_tables(client, p["package_name"]))
                    for p, _ in pubs]
    for store, level in [("file", "O0"), ("sqlite", "O3")]:
        with session(server, work / store, store) as client:
            for (pub, ids), (archive, tables) in zip(pubs, archives):
                name = pub["package_name"]
                restored = client.call("import_package", {"path": str(archive)})
                assert restored["version_hash"] == pub["version_hash"]
                assert package_tables(client, name) == tables
                graph = client.call("inspect_spg", dict(package_name=name, include_record_graph=True))
                inline = client.call("inspect_spg", dict(package_name=name, mode="inline", table="functions"))
                assert graph["record_graph"]["edges"] and graph["call_graph"] == inline["call_graph"]
                for impl, row in tables["functions"].items():
                    stored = inline["tables"]["functions"][impl]
                    assert stored["named_text"]["text"] == row["canonicalBody"]
                    assert stored["canonical_body"] == row["semanticBody"]
                built = io.build(client, pub, level == "O3")
                assert built["verification_status"] == "unchecked"
                check_source_identities(tables, built["build_inputs"], archived_function_rows(archive))
                witness(work, built, level, name)
                print(store, level, name, pub["version_hash"], len(tables["functions"]), flush=True)
                vectors(tables, ids, providers, pubs[0][0]["version_hash"], built["build_inputs"], name == "client")


def repin(server, work):
    key, sig, body = next(row for row in FORMS if row[0] == "or_else")
    with session(server, work / "change", "file") as client:
        ops = operations(key, sig, body)
        provider = apply(client, create(client, "options"), "first", [VERSION, io.PLAIN, *ops])
        verify(client, provider)
        first = publish(client, provider)
        ws = create(client, "client")
        requirement = ops[1]
        base = [VERSION, io.PLAIN, pin(first["version_hash"])]
        calls = io.linux_function("client", "pick", SIGNATURE, FALLBACK)
        for i, bad in enumerate([base + calls, base + [dict(requirement, signature=sig.replace("value", "other")), *calls],
                                 [VERSION, io.PLAIN, pin("0"*64), requirement, *calls]]):
            err = apply(client, ws, f"invalid{i}", bad, succeeds=False)
            code, reason = [("InvalidArguments", "exact options.or_else prototype"),
                            ("ValidationFailed", "selected dependency declares signature"),
                            ("MissingDependency", "0"*64)][i]
            assert err["code"] == code and reason in err["message"], err
        staged = apply(client, ws, "first", [*base, requirement, *calls])
        before = verify(client, staged)["dependency_upgrade"]["checks"][0]
        original = publish(client, staged)
        old = clean_git_package(work / "old", original)
        def observe(pub, n):
            built = io.build(client, pub, False)
            symbol = built["exports"]["client.pick"]
            source = f"fn main() {{ assert_eq!(restored::{symbol}(Some(7),42),{n}); }}"
            subprocess.run([io.compile_witness(work, built, "O0", "change", source)], check=True, timeout=30)
            return built["build_inputs"]
        previous = observe(original, 7)
        err = client.call("build_package", dict(package_name="client", target="linux-i686", optimize=False,
                          expected_version_hash=original["version_hash"], expected_imports=original["imports"],
                          expected_build_inputs=previous), succeeds=False)
        assert err["code"] == "MissingImplementation" and "(i686, linux)" in err["message"], err
        replacement = operations(key, sig, "{ fallback }")
        replacement[2]["expected_implementation"] = provider["identities"][key]
        changed = apply(client, client.call("open_workspace", {"package_name":"options"}),
                        "update", [io.PLAIN, *replacement])
        verify(client, changed)
        second = publish(client, changed)
        assert first["version_hash"] != second["version_hash"]
        updated = apply(client, client.call("open_workspace", {"package_name":"client"}),
                        "repin", [io.PLAIN, pin(second["version_hash"]), calls[0]])
        assert updated["identities"]["pick"] == staged["identities"]["pick"]
        after = verify(client, updated)["dependency_upgrade"]["checks"][0]
        for check, state in [(before, provider), (after, changed)]:
            assert check["implementation_proof"]["provider"] == state["identities"][key]
        assert before["verification_context_hash"] != after["verification_context_hash"]
        assert before["implementation_proof"]["obligation_hash"] != after["implementation_proof"]["obligation_hash"]
        current = publish(client, updated)
        assert current["version_hash"] == original["version_hash"]
        assert observe(current, 42) != previous
        for args in [dict(expected_build_inputs=previous), dict(expected_imports=original["imports"])]:
            params = dict(package_name="client", expected_version_hash=current["version_hash"],
                          expected_imports=current["imports"], optimize=False, target="linux-x86_64")
            err = client.call("build_package", {**params, **args}, succeeds=False)
            assert err["code"] == "MissingDependency", err
        stale = work / "stale"
        shutil.copytree(current["package_path"], stale)
        for suffix in ("dump", "index.pb"):
            file = "verification_obligations." + suffix
            shutil.copyfile(old / file, stale / file)
        print("providers", before["impl_hash"], after["impl_hash"])
    with session(server, work / "tamper", "sqlite") as client:
        client.call("import_package", {"path": second["package_path"]})
        err = client.call("import_package", {"path": str(stale)}, succeeds=False)
        assert err == dict(code="ValidationFailed", message="call obligations disagree with the resolved source"), err


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("assertions required")
    with TemporaryDirectory() as d:
        server = Path(sys.argv[1]).resolve()
        repin(server, Path(d))
        run(server, Path(d))
