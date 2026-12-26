"""ADR-045 traversal calls via ordinary source, selected proofs and clean Git imports."""

from pathlib import Path
from tempfile import TemporaryDirectory
import subprocess
import sys
from check_sum_calls import (
    VERSION,
    apply,
    create,
    io,
    session,
    verify,
    publish,
    clean_git_package,
    hashed,
    package_tables,
    digest,
)
from check_sum_chains import stale_receipts
from check_linux_iterators import provider

ROLES = ("position", "position_iter")
CONTRACT = dict(io.PLAIN, rules=[dict(kind="ensures", predicate="first_observation(value, predicate)")])


def providers(c):
    start = create(c, "stdlib")
    ops = [VERSION, CONTRACT]
    for role in ROLES:
        sig, src, rule = provider(role)
        assert rule == CONTRACT["rules"][0]["predicate"]
        ops.extend(io.public_function("stdlib", role, sig, src))
        for i, (old, new) in enumerate(
            [
                ("index + 1", "index + 2"),
                ("index + 1", "index.wrapping_add(1)"),
                ("Some(index)", "None"),
                (
                    "if predicate",
                    "if predicate"
                    + ("(item)" if role.endswith("iter") else "(&value[index])")
                    + " && predicate",
                ),
            ]
        ):
            assert old in src
            err = apply(
                c,
                start,
                role + str(i),
                [VERSION, CONTRACT, *io.public_function("stdlib", role, sig, src.replace(old, new))],
                succeeds=False,
            )
            assert err["code"] in ["InvalidArguments", "ValidationFailed"], err
    ws = apply(c, start, "providers", ops)
    ids = ws["identities"]
    assert ids["position_iter"] == "98ffd638e86aa16a997b72dc63bf399ef37583eea80b355a2ca8236f040070f4"
    assert ids["position"] == "34f8dc74f48460e75a09a18d07ecc15231b1cfdff4f487ae95959d1fbb34d715"
    assert ids["plain"] == "8c957cf72501319d03fc2f7e709890a97477ef8021e1675dfead896e8cb7dd3a"
    return ws, ids


def caller(ids, role, t):
    sig = provider(role)[0][3:].replace("<T>", f"<{t}>").replace("<T,", f"<{t},")
    text = f'{{ call::<{t}>("{ids[role]}", "{ids["plain"]}", value, predicate) }}'
    return io.linux_function("stdlib", role + "_" + t.lower(), sig, text)


def controls(c, ws, ids):
    for role in ROLES:
        fn, api, bind = caller(ids, role, "ByteVec")
        src = fn["canonical_body"]
        other = ROLES[role == "position"]
        cases = []
        for old, new in [
            (ids[role], "0" * 64),
            (ids[role], ids[other]),
            (ids["plain"], "f" * 64),
            ("::<ByteVec>", ""),
            ("::<ByteVec>", "::<I32>"),
            ("value, predicate", "predicate, value"),
            ("value, predicate", "value, value"),
            ("value, predicate", "value, &mut predicate"),
            ("value, predicate", "value, |x| predicate(x)"),
            ("{ ", "{ let alias = &mut value; "),
            ("{ ", "{ let saved = predicate; "),
            ("{ ", "{ " + src[2:-2] + "; "),
        ]:
            assert old in src
            cases.append([CONTRACT, dict(fn, canonical_body=src.replace(old, new, 1)), api, bind])
        sig = api["signature"]
        item = "ByteVec" if role.endswith("iter") else "Shared<ByteVec>"
        for old, new in [
            ("CallableMut", "Callable"),
            ("Bool", "I32"),
            ("CallableMut<" + item + ",", "CallableMut<I32,"),
            (
                "CallableMut<" + item + ",",
                "CallableMut<" + ("Shared<ByteVec>" if role.endswith("iter") else "ByteVec") + ",",
            ),
        ]:
            assert old in sig
            cases.append([CONTRACT, *io.linux_function("stdlib", "invalid", sig.replace(old, new), src)])
        # ADR-077 arrow callbacks cannot acquire a repeated-call guarantee
        # from this provider, even when the required contract exists.
        arrow = sig.replace(
            "CallableMut<" + item + ",Bool>", f'Callable<(v: {item}) -> Bool, "{ids["plain"]}">'
        )
        assert arrow != sig
        cases.append([CONTRACT, *io.linux_function("stdlib", "arrow", arrow, src)])
        cases.append([io.PLAIN, fn, api, bind])
        assert len(cases) == 18
        for i, ops in enumerate(cases):
            err = apply(c, ws, "bad" + role + str(i), ops, succeeds=False)
            assert err["code"] in ["InvalidArguments", "ValidationFailed"], err


def author(c, ws, ids, t):
    stage = apply(c, ws, "use" + t, [CONTRACT, *[op for role in ROLES for op in caller(ids, role, t)]])
    ids.update(stage["identities"])
    report = verify(c, stage)["report"]["report"]["sequence_checks"]
    return publish(c, stage), report


def check(c, built, ids, report, types):
    tables = package_tables(c, "stdlib")
    ledger = []
    for role in ROLES:
        pin = ids[role]
        contract = ids["plain"]
        base = [j for j in report if j["implementation_hash"] == pin]
        assert all(j["status"] == "VERIFIED" and j["contract_hash"] == contract for j in base)
        assert sorted(j["kind"] for j in base) == sorted(
            ["body_conformance", "public_refinement"] + ["call_refinement"] * len(types)
        )
        rule = base[0]["rule_hash"]
        for t in types:
            impl = ids[role + "_" + t.lower()]
            row = tables["functions"][impl]
            ast = row["semanticBody"]
            assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", ast)
            node = ast["body"]
            assert node["call"] == dict(impl_hash=pin, required_contract_hash=contract)
            assert node["type_arguments"] == [t] and node["arguments"] == [0, 1]
            assert node["callback_input"] == ("move" if role.endswith("iter") else "shared_for_call")
            assert [j["rule_hash"] for j in base if j.get("caller_impl_hash") == impl] == [rule]
            ctx = {
                k: built["build_inputs"][k]
                for k in ["language_version", "language_component_registry_digest"]
            }
            ctx.update(
                caller_provided_contract_hash=contract,
                callee_provided_contract_hash=contract,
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
                    caller_required_contract_hash=contract,
                    verification_context_hash=context,
                ),
            )
            assert tables["verification_obligations"][key]["verificationContextHash"] == context
            checks = [j for j in report if j["implementation_hash"] == impl]
            assert sorted(j["kind"] for j in checks) == ["body_conformance", "public_refinement"], checks
            for j in checks:
                assert j["status"] == "VERIFIED" and j["rule_hash"] == rule
                assert j["observation_call"] == dict(
                    profile="stdlib." + role, type_argument=t, obligation_hash=key
                )
                assert j["iterator_providers"] == [
                    dict(implementation_hash=pin, contract_hash=contract, rule_hash=rule)
                ]
            ledger.append([impl, pin, contract, rule, row["bodyHash"], key])
    return ledger


def witness(work, built, store, extended):
    assert built["verification_status"] == "unchecked"
    names = [role + "_" + t for role in ROLES for t in (["bytevec", "i32"] if extended else ["bytevec"])]
    source = (
        "".join(f"use restored::{built['exports']['stdlib.'+name]} as {name};\n" for name in names) + r"""
fn main(){
    for stop in 0..=4usize {
        let values:Vec<Vec<u8>>=(0..4).map(|_|vec![7]).collect();
        let addresses:Vec<_>=values.iter().map(|v|v.as_ptr()).collect();
        let mut observed=Vec::new();
        let expected=(stop<4).then_some(stop as u64);
        let end=(stop+1).min(4);
        assert_eq!(position_bytevec(&values,|v|{
            observed.push(v.as_ptr());
            observed.len()==stop+1
        }),expected);
        assert_eq!(observed,addresses[..end]);
        assert_eq!(values.iter().map(|v|v.as_ptr()).collect::<Vec<_>>(),addresses);
        let mut received=Vec::new();
        let mut input=values.into_iter();
        assert_eq!(position_iter_bytevec(&mut input,|v|{
            received.push(v);
            received.len()==stop+1
        }),expected);
        assert_eq!(received.iter().map(|v|v.as_ptr()).collect::<Vec<_>>(),addresses[..end]);
        assert_eq!(input.as_slice().iter().map(|v|v.as_ptr()).collect::<Vec<_>>(),addresses[end..]);
    }
    assert_eq!(position_bytevec(&[],|_|panic!()),None);
    let mut events=[Some(vec![3]),None,Some(vec![4]),Some(vec![9])].into_iter();
    let mut pulls=0;
    let mut it=std::iter::from_fn(||{pulls+=1;events.next().unwrap()});
    let mut seen=vec![];
    assert_eq!(position_iter_bytevec(&mut it,|v|{seen.push(v);false}),None);
    assert_eq!(seen,[vec![3]]);
    assert_eq!(position_iter_bytevec(&mut it,|v|{seen.push(v);true}),Some(0));
    assert_eq!(seen,[vec![3],vec![4]]);
    assert_eq!(pulls,3);
"""
    )
    if extended:
        source += r"""
    assert_eq!(position_i32(&[-2,9],|v|*v==9),Some(1));
    let mut it=[-2,9,3].into_iter();
    assert_eq!(position_iter_i32(&mut it,|v|v==9),Some(1));
    assert_eq!(it.next(),Some(3));
"""
    exe = io.compile_witness(
        work, built, "O3" if store == "sqlite" else "O0", "search" + str(int(extended)), source + "}\n"
    )
    subprocess.run([exe], check=True, timeout=30)


def replay(server, work, store, providers, controls, author, check, witness, initial, added):
    """Restore each selection in a fresh store and reject the first selection's evidence on the second."""
    with session(server, work / "author", store) as c:
        ws, ids = providers(c)
        controls(c, ws, ids)
        pub, report = author(c, ws, ids, initial)
        archive = clean_git_package(work / "first", pub)
    types = [initial]
    ledger = []
    for step in range(2):
        with session(server, work / ("reload" + str(step)), store) as c:
            path = updated if step else archive
            assert c.call("import_package", {"path": str(path)})["version_hash"] == pub["version_hash"]
            if step:
                err = c.call(
                    "build_package",
                    dict(
                        package_name="stdlib",
                        target="linux-x86_64",
                        optimize=store == "sqlite",
                        expected_version_hash=pub["version_hash"],
                        expected_imports=pub["imports"],
                        expected_build_inputs=built["build_inputs"],
                    ),
                    succeeds=False,
                )
                assert err["code"] == "MissingDependency", err
            built = io.build(c, pub, store == "sqlite")
            rows = check(c, built, ids, report, types)
            reopened = c.call("open_workspace", {"package_name": "stdlib"})
            restored = verify(c, reopened)["report"]["report"]["sequence_checks"]
            assert rows == check(c, built, ids, restored, types)
            witness(work, built, store, bool(step))
            ledger.append([pub["version_hash"], rows])
            if not step:
                types.append(added)
                pub, report = author(c, reopened, ids, added)
                updated = clean_git_package(work / "updated", pub)
    stale_receipts(server, work, store, {"stdlib": archive}, {"stdlib": updated}, "stdlib", include_runs=True)
    return ledger


def run(server, work, store):
    ledger = replay(server, work, store, providers, controls, author, check, witness, "ByteVec", "I32")
    assert ledger[0][1] == ledger[1][1][::2]
    assert len({r[-1] for r in ledger[1][1]}) == 4
    print(store, [r[0] for r in ledger], hashed("adr045-observation-call", ledger))
    return ledger


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("assertions required")
    with TemporaryDirectory() as d:
        results = [run(Path(sys.argv[1]).resolve(), Path(d) / store, store) for store in ["file", "sqlite"]]
        assert results[0] == results[1]
        assert (
            hashed("adr045-observation-call", results[0])
            == "1d454a6ccdef0ad445cf328a7efacc46e5e1567fc74508c55f7cbbc8d61c06b9"
        )
