"""Concrete generic vector caller publication, transfer, guarded reads and exact repins."""

import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
from check_sum_calls import VERSION, apply, create, io, verify, publish, hashed, package_tables, digest
from check_linux_iterators import provider
from check_observation_calls import replay
from check_stdlib_search_selection import inventory, BASE, CORE, APP

P = "push_value"
E = "extend_from_slice"
ITEMS = "Bool I8 U8 I16 U16 I32 U32 I64 U64".split()
FORMS = {"push": [P], "extend": [E], "both": [E, P], "indexed": [P]}
CASES = [(form, t) for form in FORMS for t in ITEMS] + [("push", "ByteVec")]
UPDATED = [("push", "ByteVec"), ("indexed", "I32"), ("both", "I32")]


def provided(role):
    return dict(io.PLAIN, rules=[dict(kind="ensures", predicate=provider(role)[2])])


def providers(c):
    ws = create(c, "stdlib")
    ids = {}
    for role in (P, E):
        sig, src, _ = provider(role)
        ops = io.public_function("stdlib", role, sig, src)
        if role == P:
            ops.extend(io.linux_function("stdlib", "platform_push", sig, src))
        ws = apply(c, ws, role, ([VERSION] if not ids else []) + [provided(role), *ops])
        ids.update(ws["identities"])
        ids[role + "_rule"] = ids["plain"]
    for profile in (CORE, APP):
        bindings = inventory(BASE / profile / "stdlib", ("x86_64", "linux"))["roles"]
        for role in (P, E):
            b = bindings["stdlib." + role]
            assert (ids[role], ids[role + "_rule"], ids[role + "_api"]) == (
                b["portable"]["implementation"],
                b["contract"],
                b["interface"],
            )
        assert ids["platform_push"] == bindings["stdlib." + P]["selected"]
    return ws, ids


def name(form, t):
    return form + "_" + t.lower()


def caller(ids, form, t):
    def call(role, arg):
        return f'call::<{t}>("{ids[role]}", "{ids[role+"_rule"]}", output, {arg})'

    push = call(P, "value")
    extend = call(E, "source")
    read = call(P, "source[index]")
    value = f"value: {t}"
    source = f"source: CloneSequence<{t}>"
    args, body = {
        "push": (value, push),
        "extend": (source, extend),
        "both": (source + ", " + value, extend + "; " + push),
        "indexed": (
            f"source: Sequence<{t}>, index: USize",
            f"if index < slice::len(source) {{ {read}; return true; }} false",
        ),
    }[form]
    result = "Bool" if form == "indexed" else "Unit"
    return io.linux_function(
        "stdlib", name(form, t), f"(output: MutVector<{t}>, {args}) -> {result}", "{ " + body + " }"
    )


def contract(form):
    return provided(FORMS[form][0]) if form in ("push", "extend") else io.PLAIN


def controls(c, ws, ids):
    cases = []
    for form in FORMS:
        t = "ByteVec" if form == "push" else "I32"
        fn, api, bind = caller(ids, form, t)
        src = fn["canonical_body"]
        rule = contract(form)
        replace = [
            ("::<" + t + ">", ""),
            ("::<" + t + ">", "::<U32>"),
            ("output, ", "source, "),
            ("{ ", "{ let alias = &output; "),
        ]
        for role in FORMS[form]:
            other = P if role == E else E
            replace.extend(
                [(ids[role], "0" * 64), (ids[role], ids[other]), (ids[role + "_rule"], ids[other + "_rule"])]
            )
            if role == P:
                replace.append((ids[role], ids["platform_push"]))
        if form == "indexed":
            replace.extend(
                [
                    ("< ", "<= "),
                    ("source[index]", "source[0]"),
                    ("index <", "0 <"),
                    ("return true", "return false"),
                    ("false }", "true }"),
                    ("source[index]", "source[index + 1]"),
                ]
            )
        if form == "both":
            a, b = src[2:-2].split("; ")
            replace.extend([(a + "; " + b, b + "; " + a), ("value)", "source)")])
        if form == "push":
            replace.extend([("value)", "&value)"), (src, "{ " + src[2:-2] + "; " + src[2:])])
        if form == "extend":
            replace.append(("output, source", "output, output"))
        for old, new in replace:
            assert old in src
            cases.append([rule, dict(fn, canonical_body=src.replace(old, new, 1)), api, bind])
        cases.append([provided(E if form == "push" else P), fn, api, bind])
        cases.append([rule, *io.public_function("stdlib", "bad", api["signature"], src)])
        cases.append(
            [rule, *io.linux_function("stdlib", "bad", api["signature"].replace("MutVector", "Vector"), src)]
        )
    for form in ("indexed", "extend", "both"):
        cases.append([contract(form), *caller(ids, form, "ByteVec")])
    for role in (P, E):
        sig, body, _ = provider(role)
        cases.append(
            [provided(role), *io.public_function("stdlib", "bad", sig, body.replace("reserve", "push"))]
        )
    for i, ops in enumerate(cases):
        err = apply(c, ws, "reject" + str(i), ops, succeeds=False)
        assert err["code"] in ["ValidationFailed", "InvalidArguments"], err
        if ids["platform_push"] in ops[1]["canonical_body"]:
            assert "platform-dependent calls require a binding" in err["message"], err
    assert len(cases) == 62
    print("rejected", len(cases))


def author(c, ws, ids, update):
    if update:
        sig, src, _ = provider(P)
        sig = sig.replace("<T>", "<E>").replace("value: T", "value: E")
        ws = apply(c, ws, "rebind", [provided(P), *io.public_function("stdlib", "replacement", sig, src)])
        ids.update(ws["identities"])
        assert ids["replacement"] != ids[P]
    for form in FORMS:
        ops = [contract(form)]
        for f, t in (UPDATED if update else CASES):
            if f != form:
                continue
            functions = caller(dict(ids, push_value=ids["replacement"]) if update else ids, f, t)
            if update:
                functions[-1]["expected_implementation"] = ids[name(f, t)]
            ops.extend(functions)
        if len(ops) == 1:
            continue
        ws = apply(c, ws, "author" + form + str(int(update)), ops)
        ids.update(ws["identities"])
        ids[form + "_provided"] = ids["plain"]
    report = verify(c, ws)["report"]["report"]["sequence_checks"]
    return publish(c, ws), report


def check(c, built, ids, report, batches):
    tables = package_tables(c, "stdlib")
    ledger = []
    for form, t in CASES:
        impl = ids[name(form, t)]
        jobs = [j for j in report if j["implementation_hash"] == impl and "vector_call" in j]
        kinds = (
            ["body_conformance", "public_refinement"]
            if form in ("push", "extend")
            else ["vector_applications"]
        )
        assert sorted(j["kind"] for j in jobs) == kinds
        job = jobs[0]
        caller_contract = ids[form + "_provided"]
        for j in jobs:
            assert j["status"] == "VERIFIED" and j["contract_hash"] == caller_contract
            assert j["vector_call"] == job["vector_call"] and j["vector_providers"] == job["vector_providers"]
        row = tables["functions"][impl]
        tree = row["semanticBody"]
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", tree)
        node = tree["body"]
        assert node["type_arguments"] == [t]
        assert len(node["calls"]) == len(job["vector_providers"]) == len(FORMS[form])
        operands = {
            "push": [{"move": 1}],
            "extend": [{"shared": 1}],
            "both": [{"shared": 1}, {"move": 2}],
            "indexed": [{"copy_index": {"sequence": 1, "index": 2}}],
        }
        assert node["sites"] == [dict(exclusive=0, input=x, release="on_return") for x in operands[form]]
        assert node["guard"] == (
            dict(lt=[2, {"slice_len": 1}], hit=True, miss=False) if form == "indexed" else None
        )
        keys = []
        for i, role in enumerate(FORMS[form]):
            changed = role == P and batches[-1] and (form, t) in UPDATED
            pin = ids["replacement" if changed else role]
            contract_hash = ids[role + "_rule"]
            assert node["calls"][i] == dict(impl_hash=pin, required_contract_hash=contract_hash)
            ctx = {
                k: built["build_inputs"][k]
                for k in ["language_version", "language_component_registry_digest"]
            }
            ctx.update(
                caller_provided_contract_hash=caller_contract,
                callee_provided_contract_hash=contract_hash,
                dependencies={},
                type_arguments=[t],
            )
            context = hashed("llmlang-verification-context/v1", ctx)
            key = hashed(
                "llmlang-verification-obligation/v1",
                dict(
                    kind="call_compatibility",
                    caller_impl_hash=impl,
                    callee_impl_hash=pin,
                    caller_required_contract_hash=contract_hash,
                    verification_context_hash=context,
                ),
            )
            assert tables["verification_obligations"][key]["verificationContextHash"] == context
            keys.append(key)
            edge = job["vector_providers"][i]
            assert edge["implementation_hash"] == pin and edge["contract_hash"] == contract_hash
            for kind in ("body_conformance", "call_refinement"):
                assert any(
                    j["kind"] == kind
                    and j["status"] == "VERIFIED"
                    and all(j[k] == v for k, v in edge.items())
                    and (kind == "body_conformance" or j["caller_impl_hash"] == impl)
                    for j in report
                )
        assert job["vector_call"] == dict(form=form, type_argument=t, obligations=keys)
        ledger.append([form, t, impl, row["bodyHash"], keys])
    assert len({key for row in ledger for key in row[-1]}) == 46
    return ledger


def witness(work, built, store, extended):
    assert built["verification_status"] == "unchecked"
    imports = "".join(
        f"use restored::{built['exports']['stdlib.'+name(f,t)]} as {name(f,t)};\n" for f, t in CASES
    )
    source = imports + """fn main(){
    let owner=vec![9u8,8,7]; let ptr=owner.as_ptr(); let mut dst=vec![vec![1]];
    push_bytevec(&mut dst,owner); assert_eq!(dst[1].as_ptr(),ptr); assert_eq!(dst,[vec![1],vec![9,8,7]]);
    """
    for t in ITEMS:
        ty = t.lower()
        lo, hi = ("false", "true") if ty == "bool" else (ty + "::MIN", ty + "::MAX")
        source += f"""{{
           let mut v:Vec<{ty}>=vec![{hi}]; let a=[{lo},{hi},{lo}];
           extend_{ty}(&mut v,&[]); assert_eq!(v,[{hi}]);
           push_{ty}(&mut v,{lo}); extend_{ty}(&mut v,&a);
           assert_eq!(v,[{hi},{lo},{lo},{hi},{lo}]);
           assert!(!indexed_{ty}(&mut v,&[],0));
           assert!(!indexed_{ty}(&mut v,&a,3));
           assert!(!indexed_{ty}(&mut v,&a,u64::MAX));
           assert!(indexed_{ty}(&mut v,&a,1));
           assert!(indexed_{ty}(&mut v,&a,2));
           both_{ty}(&mut v,&a,{hi});
           assert_eq!(v,[{hi},{lo},{lo},{hi},{lo},{hi},{lo},{lo},{hi},{lo},{hi}]);
           assert_eq!(a,[{lo},{hi},{lo}]);
        }}"""
    level = "O3" if store == "sqlite" else "O0"
    label = "transfer" + str(int(extended))
    exe = io.compile_witness(work, built, level, label, source + "}")
    subprocess.run([exe], check=True, timeout=30)
    if not extended:
        return
    for i, (body, code) in enumerate(
        [
            ("let mut v=vec![1]; extend_i32(&mut v,&v);", "E0502"),
            ("let mut v=vec![]; let a=vec![1]; push_bytevec(&mut v,a); drop(a);", "E0382"),
            ("let mut v=vec![]; let a=&mut v; push_i32(&mut v,1); a.clear();", "E0499"),
        ]
    ):
        src = work / f"loan{i}.rs"
        src.write_text(imports + "fn main(){" + body + "}")
        proc = subprocess.run(
            [
                os.environ.get("RUSTC", "rustc"),
                "--edition=2021",
                "--target",
                "x86_64-unknown-linux-gnu",
                "--emit=metadata",
                str(src),
                "--extern",
                f"restored={work}/librestored_{label}_{level}.rlib",
                "--out-dir",
                str(work),
            ],
            capture_output=True,
            text=True,
            timeout=30,
        )
        assert proc.returncode and f"error[{code}]" in proc.stderr, proc.stderr


def run(server, work, store):
    ledger = replay(server, work, store, providers, controls, author, check, witness, False, True)
    for a, b in zip(ledger[0][1], ledger[1][1]):
        if tuple(a[:2]) in UPDATED:
            assert a[2] != b[2] and a[3] != b[3] and set(a[-1]).isdisjoint(b[-1])
        else:
            assert a == b
    print(store, [r[0] for r in ledger], hashed("vector-calls", ledger))
    return ledger


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("assertions required")
    with TemporaryDirectory() as d:
        results = [run(Path(sys.argv[1]).resolve(), Path(d) / store, store) for store in ["file", "sqlite"]]
        assert results[0] == results[1]
        assert (
            hashed("vector-calls", results[0])
            == "55db7dc6d1de17bc347734b2b62fb6173b038153571f1097607911ed08f55f30"
        )
