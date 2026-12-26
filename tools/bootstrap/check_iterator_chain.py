"""Ordinary local direct ADR-045/046 shared iteration and consumer calls."""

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
from check_sum_contracts import public_function
from check_linux_iterators import provider
from check_borrow_inputs import OPT


def providers(c):
    ws = create(c, "stdlib")
    pins = {}
    for name in ["iter", "next"]:
        sig, source, rule = provider(name)
        contract = dict(io.PLAIN, rules=[dict(kind="ensures", predicate=rule)])
        ws = apply(
            c,
            ws,
            name,
            ([VERSION] if not pins else []) + [contract, *public_function("stdlib", name, sig, source)],
        )
        pins[name] = (ws["identities"][name], ws["identities"]["plain"])
    ws = apply(
        c,
        ws,
        "consumers",
        [
            io.PLAIN,
            *public_function("stdlib", "keep", OPT, "{ let payload = item?; Some(payload) }"),
            *public_function("stdlib", "clear", OPT, "{ None }"),
        ],
    )
    for name in ["keep", "clear"]:
        pins[name] = (ws["identities"][name], ws["identities"]["plain"])
    return ws, pins


def caller(pins, t, consumer):
    def pair(name):
        return '"' + '", "'.join(pins[name]) + '"'

    sig = f"(source: Sequence<{t}>, item: Option<{t}>) -> Option<{t}>"
    source = f"""{{
      let mut cursor=call::<{t}>({pair("iter")},source);
      match call::<Shared<{t}>>({pair("next")},cursor) {{
          Some(view)=>call::<{t}>({pair(consumer)},view,item),
          None=>item,
      }}
    }}"""
    return io.linux_function("stdlib", "probe" + t, sig, source)


def controls(c, ws, pins):
    original = caller(pins, "U8", "keep")
    source = original[0]["canonical_body"]
    for i, (old, new) in enumerate(
        [
            ('", "'.join(pins["iter"]), '", "'.join(pins["next"])),
            ('", "'.join(pins["next"]), '", "'.join(pins["iter"])),
            ('", "'.join(pins["keep"]), '", "'.join(pins["iter"])),
            (pins["iter"][0], "0" * 64),
            (pins["iter"][1], pins["next"][1]),
            (pins["next"][0], pins["iter"][0]),
            (pins["keep"][0], pins["next"][0]),
            ("Shared<U8>", "U8"),
            ("Shared<U8>", "Shared<I32>"),
            ("::<U8>", ""),
            ("view,item", "item,view"),
            ("view,item", "*view,item"),
            ("view,item", "view,view"),
            ("Some(view)", "Some(item)"),
            ("None=>item", "None=>view"),
            ("None=>item", "None=>cursor"),
            ("None=>item", "None=>Some(*view)"),
            ("match call", "let saved=cursor; match call"),
            ("match call", "let escaped=&mut source; match call"),
            ("match call", "let alias=&mut cursor; match call"),
            ("Some(view)=>", "Some(view) if true=>"),
            ("cursor) {", "source) {"),
            ("view,item", "view,Some(*view)"),
        ]
    ):
        assert old in source
        wrong = dict(original[0], canonical_body=source.replace(old, new))
        error = apply(c, ws, "wrong" + str(i), [io.PLAIN, wrong, *original[1:]], succeeds=False)
        assert error["code"] in ("InvalidArguments", "ValidationFailed"), error


def check(c, built, ids, pins, report, changed):
    tables = package_tables(c, "stdlib")
    inputs = built["build_inputs"]
    results = []
    for t in ("U8", "I32"):
        impl = ids["probe" + t]
        row = tables["functions"][impl]
        ast = row["semanticBody"]
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", ast)
        node = ast["body"]
        consumer = "clear" if changed and t == "U8" else "keep"
        args = [t, "Shared<" + t + ">", t]
        assert node["type_arguments"] == args
        assert node["some"] == dict(shared_binding=3, source=0, arguments=[3, 1])
        assert node["none"] == dict(move=1)
        edges = []
        for i, name in enumerate(["iter", "next", consumer]):
            pin, contract = pins[name]
            assert node["calls"][i] == dict(impl_hash=pin, required_contract_hash=contract)
            ctx = {k: inputs[k] for k in ["language_version", "language_component_registry_digest"]}
            ctx.update(
                caller_provided_contract_hash=pins["keep"][1],
                callee_provided_contract_hash=contract,
                dependencies={},
                type_arguments=[args[i]],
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
            receipt = tables["verification_obligations"][key]
            assert receipt["verificationContextHash"] == context and receipt["calleeImplHash"] == pin
            edges.append(key)
        (job,) = [
            j for j in report if j["implementation_hash"] == impl and j["kind"] == "scoped_iterator_event"
        ]
        assert job["status"] == "VERIFIED" and job["call_obligations"] == sorted(edges)
        assert [x["implementation_hash"] for x in job["iterator_providers"]] == [
            pins["iter"][0],
            pins["next"][0],
        ]
        assert job["shared_consumer"] == node["calls"][2]
        for provider in job["iterator_providers"]:
            assert {
                j["kind"]
                for j in report
                if j["status"] == "VERIFIED"
                and j["implementation_hash"] == provider["implementation_hash"]
                and j["rule_hash"] == provider["rule_hash"]
                and j["contract_hash"] == provider["contract_hash"]
                and j.get("caller_impl_hash", impl) == impl
            } == {"body_conformance", "public_refinement", "call_refinement"}
        results.append([impl, row["bodyHash"], edges])
    return results


def witness(work, built, store, changed):
    assert built["verification_status"] == "unchecked"
    imports = "".join(
        f"use restored::{built['exports']['stdlib.probe'+t]} as probe{t};\n" for t in ["U8", "I32"]
    )
    source = imports + r"""
fn main(){
    for n in 0..=4 {
        let mut data=vec![19u8;n];
        for owned in [None,Some(0u8),Some(255)] {
            assert_eq!(probeU8(&data,owned),if CHANGED && n!=0 {None} else {owned});
            assert_eq!(data,vec![19u8;n]);
            data.push(1);
            data.pop();
        }
        let signed=vec![i32::MIN;n];
        assert_eq!(probeI32(&signed,Some(i32::MAX)),Some(i32::MAX));
    }
}
""".replace("CHANGED", str(changed).lower())
    exe = io.compile_witness(
        work, built, "O3" if store == "sqlite" else "O0", "cursor" + str(int(changed)), source
    )
    subprocess.run([exe], check=True, timeout=30)


def run(server, work, store):
    with session(server, work / "author", store) as c:
        ws, pins = providers(c)
        controls(c, ws, pins)
        stage = apply(c, ws, "use", [io.PLAIN, *caller(pins, "U8", "keep"), *caller(pins, "I32", "keep")])
        ids = stage["identities"]
        report = verify(c, stage)["report"]["report"]["sequence_checks"]
        pub = publish(c, stage)
        archive = clean_git_package(work / "first", pub)
    with session(server, work / "reload", store) as c:
        assert c.call("import_package", {"path": str(archive)})["version_hash"] == pub["version_hash"]
        built = io.build(c, pub, store == "sqlite")
        before = check(c, built, ids, pins, report, False)
        reopened = c.call("open_workspace", {"package_name": "stdlib"})
        restored = verify(c, reopened)["report"]["report"]["sequence_checks"]
        assert before == check(c, built, ids, pins, restored, False)
        witness(work, built, store, False)
        replacement = caller(pins, "U8", "clear")
        replacement[2]["expected_implementation"] = ids["probeU8"]
        new = apply(c, reopened, "change", [io.PLAIN, *replacement])
        ids.update(new["identities"])
        report = verify(c, new)["report"]["report"]["sequence_checks"]
        revised = publish(c, new)
        assert revised["version_hash"] != pub["version_hash"]
        updated = clean_git_package(work / "updated", revised)
    with session(server, work / "again", store) as c:
        assert c.call("import_package", {"path": str(updated)})["version_hash"] == revised["version_hash"]
        err = c.call(
            "build_package",
            dict(
                package_name="stdlib",
                target="linux-x86_64",
                optimize=store == "sqlite",
                expected_version_hash=revised["version_hash"],
                expected_imports=revised["imports"],
                expected_build_inputs=built["build_inputs"],
            ),
            succeeds=False,
        )
        assert err["code"] == "MissingDependency", err
        built = io.build(c, revised, store == "sqlite")
        after = check(c, built, ids, pins, report, True)
        assert (
            before[1] == after[1]
            and before[0][:2] != after[0][:2]
            and set(before[0][2]).isdisjoint(after[0][2])
        )
        witness(work, built, store, True)
    stale_receipts(server, work, store, {"stdlib": archive}, {"stdlib": updated}, "stdlib", include_runs=True)
    result = [pub["version_hash"], revised["version_hash"], before, after]
    print(store, result[:2], hashed("adr046-iterator-chain", result))
    return result


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("assertions required")
    with TemporaryDirectory() as d:
        results = [run(Path(sys.argv[1]).resolve(), Path(d) / store, store) for store in ["file", "sqlite"]]
        assert results[0] == results[1]
        assert (
            hashed("adr046-iterator-chain", results[0])
            == "01ad5174fa2c6c0f72393adb0c73c3a1ae0f29fd6b8e617bf3fe60c879708cca"
        )
