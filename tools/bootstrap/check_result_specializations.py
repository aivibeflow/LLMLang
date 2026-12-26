"""ADR-046 explicit Result projection calls via the ordinary MCP graph."""

from pathlib import Path
from tempfile import TemporaryDirectory
import json
import subprocess
import sys
import shutil
from concurrent.futures import ThreadPoolExecutor
from check_parametric_sums import FORMS

from check_sum_calls import (
    VERSION,
    apply,
    archived_function_rows,
    check_source_identities,
    clean_git_package,
    create,
    hashed,
    io,
    package_tables,
    publish,
    scope,
    session,
    verify,
)
from unified_size_spelling_e2e import public_function

DRAFT = Path(__file__).resolve().parents[2] / "draft"
SIG = "<T, E>(value: Result<T,E>) -> Option<T>"
PORTABLE = "6e9922db409a09f8bfaccd7f7f1932b0553e9e388f60bf96f31aa54695984353"
LINUX = "1947213cf368f2656ee0d83f25f0f9561395c974f29fdde9be3d48e35bcdfca6"
FIXED = "420e6a31cbf8788344f53895aa3b39a2c067e6c91f30b368a9eec4c48e5f1354"
TYPES = {
    "boolean": ("Bool", "I32"),
    "signed": ("I32", "U8"),
    "unsigned": ("U32", "U8"),
    "same": ("I32", "I32"),
    "reverse": ("U8", "I32"),
}


def request(provider):
    return dict(
        op="put_import",
        type="native_package",
        library=provider["package_name"],
        version=provider["version_hash"],
    )


def selected(c, profile):
    pins = json.loads((DRAFT / "build/server/tests/fixtures/maintained_feature_profiles.json").read_bytes())[
        "pins"
    ]
    for name in ("linux-framing/builtin", "linux-framing/syscalls", profile + "/stdlib"):
        path = "packages/profiles/" + name
        pub = c.call("import_package", dict(path=str(DRAFT / path)))
        assert pub["version_hash"] == pins[path]
    return pub


def call(name, method, a, b):
    return io.linux_function(
        "extract",
        name,
        f"(outcome: Result<{a},{b}>) -> Option<{a}>",
        f"{{ stdlib::{method}::<{a},{b}>(outcome) }}",
    )


def author(c, provider):
    ops = [VERSION, io.PLAIN, request(provider)]
    for method in ("ok", "result_ok"):
        ops.append(public_function("stdlib", method, SIG, "")[1])
    base = apply(c, create(c, "extract"), "retain", ops)
    ops = []
    for name, (a, b) in TYPES.items():
        for method in ("ok", "result_ok"):
            ops.extend(call(name + "_" + method, method, a, b))
    stage = apply(c, base, "specialize", [io.PLAIN, *ops])
    checks = verify(c, stage)["dependency_upgrade"]["checks"]
    checks = [r for r in checks if r["caller_package"] == "extract"]
    assert len(checks) == 10
    return publish(c, stage), stage["identities"], {r["caller_impl_hash"]: r for r in checks}


def validate(c, client, provider, ids, checks, archive, work, opt):
    version = provider["version_hash"]
    assert client["version_hash"] == "19dbd9e413902416f3a023b77087a1ef9114b536555caf772e070e10b71059bf"
    built = io.build(c, client, opt)
    assert built["verification_status"] == "unchecked"
    tables = package_tables(c, "extract")
    inputs = built["build_inputs"]
    check_source_identities(tables, inputs, archived_function_rows(archive))
    contracts = package_tables(c, "stdlib")["interfaces"]
    api = {row["name"]: pin for pin, row in contracts.items()}
    edges = {
        r["callerImplHash"]: r
        for r in tables["verification_obligations"].values()
        if r["kind"] == "call_compatibility"
    }
    assert len(edges) == len(set(r["verificationContextHash"] for r in edges.values())) == 10
    rust = ["fn main() {"]
    for name, (a, b) in TYPES.items():
        for method, pin in (("ok", PORTABLE), ("result_ok", LINUX)):
            key = name + "_" + method
            caller = ids[key]
            required = ids["plain"]
            qualified = "stdlib." + method
            row = tables["functions"][caller]
            ref = dict(
                package_slot="stdlib",
                qualified_interface=qualified,
                required_interface_hash=api[qualified],
                required_contract_hash=required,
                function_signature_hash=FIXED,
            )
            sig = dict(parameters=["Result<T, U>"], result="Option<T>")
            call = dict(
                kind="package_call", reference=ref, type_arguments=[a, b], arguments=[0], signature=sig
            )
            expected = dict(
                kind="parametric_sum_call", parameters=[f"Result<{a},{b}>"], result=f"Option<{a}>", call=call
            )
            assert row["semanticBody"] == dict(encoding_version=1, body=expected)
            assert row["canonicalBody"] == f"{{\n    stdlib::{method}::<{a}, {b}>(outcome)\n}}"
            arch, os = ("", "") if method == "ok" else ("x86_64", "linux")
            binding = dict(
                target_arch="x86_64",
                target_os="linux",
                binding_arch=arch,
                binding_os=os,
                interface=dict(
                    name=qualified,
                    version_hash=version,
                    interface_hash=api[qualified],
                    required_contract_hash=required,
                ),
                provider_inputs_hash=hashed(
                    "llmlang-dependent-provider-inputs/v1", version, provider["imports"]
                ),
            )
            context = {k: inputs[k] for k in ("language_version", "language_component_registry_digest")}
            context.update(
                binding=binding,
                type_arguments=[a, b],
                caller_provided_contract_hash=required,
                callee_provided_contract_hash=required,
            )
            ctx = hashed("llmlang-verification-context/v1", context)
            edge = edges[caller]
            assert edge["verificationContextHash"] == ctx, (edge, context)
            assert edge["calleeImplHash"] == pin
            assert edge["obligationHash"] == hashed(
                "llmlang-verification-obligation/v1",
                dict(
                    kind="call_compatibility",
                    caller_impl_hash=caller,
                    callee_impl_hash=pin,
                    caller_required_contract_hash=required,
                    verification_context_hash=ctx,
                ),
            )
            proof = checks[caller]
            assert proof["status"] == "VERIFIED" and proof["refinement_proof"] == "identical_empty_contract"
            assert proof["implementation_proof"] == dict(
                backend="parametric_sum",
                provider=pin,
                type_arguments=[a, b],
                obligation_hash=edge["obligationHash"],
            )
            symbol = "restored::" + built["exports"]["extract." + key]
            value = "false" if a == "Bool" else a.lower() + "::MAX"
            rust.extend(
                [
                    f"assert_eq!({symbol}(Ok({value})),Some({value}));",
                    f"assert_eq!({symbol}(Err({b.lower()}::MIN)),None);",
                ]
            )
    rust.append("}")
    exe = io.compile_witness(work, built, "O3" if opt else "O0", "extract", "\n".join(rust))
    subprocess.run([exe], check=True, timeout=10)
    return edges, inputs


def local_projection(c):
    source = archived_function_rows(DRAFT / "packages/profiles/linux-core/stdlib")[PORTABLE][-1]
    initial = create(c, "choices")
    for n, (sig, body) in enumerate(
        [
            (SIG.replace("T", "I32"), source),
            (SIG.replace("E", "T"), source),
            (SIG, source.replace("Some(item)", "Some(item + item)")),
            (SIG, source.replace("Some(item)", "None")),
            (SIG, source.replace("Err(_)", "Ok(_)")),
        ]
    ):
        err = apply(
            c,
            initial,
            f"abstract{n}",
            [io.PLAIN, *public_function("choices", "ok", sig, body)],
            succeeds=False,
        )
        assert err["code"] in ("InvalidArguments", "ValidationFailed"), err
    for method, signature in (("ok", SIG), ("again", SIG.replace("T", "Item").replace("E", "Fault"))):
        ops = public_function("choices", method, signature, source)
        if method == "ok":
            base = apply(c, initial, "declare", [VERSION, io.PLAIN, *ops])
            ids = base["identities"]
            assert ids["ok"] == PORTABLE
        else:
            base = apply(c, base, "renamed", [io.PLAIN, *ops])
            ids.update(base["identities"])
            assert ids["again"] != PORTABLE
    sig = "(outcome: Result<Bool,I32>) -> Option<Bool>"
    correct = "{ choices::ok::<Bool,I32>(outcome) }"
    alias = public_function("choices", "alternate", SIG.replace("E", "Problem"), source)
    alias[1]["name"] = "choices.ok"
    conflict = apply(
        c,
        base,
        "ambiguous",
        [io.PLAIN, *alias, *io.linux_function("choices", "bad", sig, correct)],
        succeeds=False,
    )
    assert conflict == dict(code="ValidationFailed", message="ambiguous generic sum interface or contract")
    for n, sub in enumerate(
        [
            "",
            "::<>",
            "::<Bool>",
            "::<Bool,I32,I64>",
            "::<Bool,_>",
            "::<Bool,T>",
            "::<I32,Bool>",
            "::<Bool,U32>",
        ]
    ):
        bad = correct.replace("::<Bool,I32>", sub)
        err = apply(
            c, base, f"wrong{n}", [io.PLAIN, *io.linux_function("choices", "bad", sig, bad)], succeeds=False
        )
        assert err["code"] in ("InvalidArguments", "ValidationFailed"), err
    strong = dict(io.PLAIN, rules=[dict(kind="ensures", predicate="result == true")])
    apply(c, base, "contract", [strong, *io.linux_function("choices", "bad", sig, correct)], succeeds=False)
    direct = '{ call::<Bool,I32>("' + PORTABLE + '","' + ids["plain"] + '",outcome) }'
    _, ordered, choose = next(row for row in FORMS if row[0] == "or_result")
    base = apply(c, base, "ordered", [io.PLAIN, *public_function("choices", "pick", ordered, choose)])
    ordered = "(left: Result<I32,U8>, right: Result<I32,U8>) -> Result<I32,U8>"
    calls = []
    for label, operands in [("forward", "left,right"), ("reverse", "right,left")]:
        calls.extend(
            io.linux_function("choices", label, ordered, "{ choices::pick::<I32,U8>(" + operands + ") }")
        )
    staged = apply(
        c,
        base,
        "calls",
        [
            io.PLAIN,
            *calls,
            *io.linux_function("choices", "selected", sig, correct),
            *io.linux_function("choices", "direct", sig, direct),
            *io.linux_function("choices", "renamed", sig, correct.replace("::ok", "::again")),
        ],
    )
    verify(c, staged)
    pub = publish(c, staged)
    tables = package_tables(c, "choices")
    original, changed = [tables["functions"][ids[name]] for name in ("ok", "again")]
    assert (
        original["bodyHash"] == changed["bodyHash"]
        and original["functionSignatureHash"] != changed["functionSignatureHash"]
    )
    for method, pin in (("selected", PORTABLE), ("direct", PORTABLE), ("renamed", ids["again"])):
        row = tables["functions"][staged["identities"][method]]
        assert row["semanticBody"]["body"]["call"]["reference"]["impl_hash"] == pin
    for name, slots in [("forward", [0, 1]), ("reverse", [1, 0])]:
        row = tables["functions"][staged["identities"][name]]
        assert row["semanticBody"]["body"]["call"]["arguments"] == slots
    print("local", pub["version_hash"], flush=True)
    return pub


def local_run(server, root, store):
    with session(server, root / "stage", store) as c:
        pub = local_projection(c)
        archive = clean_git_package(root / "local", pub)
    with session(server, root / "restore", store) as c:
        imported = c.call("import_package", dict(path=str(archive)))
        assert imported["version_hash"] == pub["version_hash"]
        built = io.build(c, imported, store == "sqlite")
        check_source_identities(
            package_tables(c, "choices"), built["build_inputs"], archived_function_rows(archive)
        )
        rust = ["fn main() {"]
        for method in ("direct", "selected", "renamed"):
            symbol = "restored::" + built["exports"]["choices." + method]
            rust.extend(
                [f"assert_eq!({symbol}(Ok(true)),Some(true));", f"assert_eq!({symbol}(Err(-1)),None);"]
            )
        for name, n in [("forward", 7), ("reverse", 11)]:
            symbol = "restored::" + built["exports"]["choices." + name]
            rust.append(f"assert_eq!({symbol}(Ok(7),Ok(11)),Ok({n}));")
        rust.append("}")
        exe = io.compile_witness(root, built, "O3" if store == "sqlite" else "O0", "choices", "\n".join(rust))
        subprocess.run([exe], check=True, timeout=10)


def run(server, root, store, profile):
    local_run(server, root, store)
    with session(server, root / "author", store) as c:
        provider = selected(c, profile)
        client, ids, checks = author(c, provider)
        archive = clean_git_package(root / "archive", client)
        print(store, "published", profile, provider["version_hash"], flush=True)
    with session(server, root / "cold", store) as c:
        provider = selected(c, profile)
        restored = c.call("import_package", dict(path=str(archive)))
        assert restored["imports"] == client["imports"] and restored["version_hash"] == client["version_hash"]
        evidence = validate(c, restored, provider, ids, checks, archive, root, store == "sqlite")
        print("verified", store, restored["version_hash"], hashed(evidence[0]), flush=True)
        return restored, ids, checks, archive, evidence


def replace(server, root, first, other):
    original, ids, checks, archive, (edges, inputs) = first
    new, new_ids, new_checks, expected, (new_edges, _) = other
    assert ids == new_ids and original["imports"] != new["imports"]
    assert edges.keys() == new_edges.keys() == checks.keys() == new_checks.keys()
    for key in edges:
        assert edges[key]["obligationHash"] != new_edges[key]["obligationHash"]
        assert checks[key]["verification_context_hash"] != new_checks[key]["verification_context_hash"]
    with session(server, root / "file" / "cold", "file") as c:
        stdlib = c.call("inspect_spg", dict(package_name="stdlib", mode="raw"))
        current = {k: stdlib[k] for k in ("version_hash", "imports")}
        provider = c.call(
            "import_package",
            dict(path=str(DRAFT / "packages/profiles/linux-examples/stdlib"), expected_current=current),
        )
        assert new["imports"]["stdlib:native_package"] == provider["version_hash"]
        ws = c.call("open_workspace", dict(package_name="extract"))
        update = apply(c, ws, "repin", [request(provider)])
        result = verify(c, update)["dependency_upgrade"]["checks"]
        observed = {r["caller_impl_hash"]: r for r in result if r["caller_package"] == "extract"}
        assert observed.keys() == new_checks.keys()
        for key, row in observed.items():
            # Cold Git import retained the caller's direct pin, without
            # the authoring daemon's previous provider report.
            expected_row = dict(
                new_checks[key], previous_version=current["version_hash"], previous_imports=None
            )
            assert row == expected_row, {
                k: (v, expected_row.get(k)) for k, v in row.items() if v != expected_row.get(k)
            }
        client = publish(c, update)
        assert client["version_hash"] == original["version_hash"] and client["imports"] == new["imports"]
        assert {
            r["callerImplHash"]: r
            for r in package_tables(c, "extract")["verification_obligations"].values()
            if r["kind"] == "call_compatibility"
        } == new_edges
        for stale in (dict(expected_imports=original["imports"]), dict(expected_build_inputs=inputs)):
            err = c.call(
                "build_package", dict(package_name="extract", target="linux-x86_64", **stale), succeeds=False
            )
            assert err["code"] == "MissingDependency", err
        damaged = root / "stale"
        shutil.copytree(expected, damaged)
        for suffix in ("dump", "index.pb"):
            name = "verification_obligations." + suffix
            shutil.copyfile(archive / name, damaged / name)
        err = c.call(
            "import_package",
            dict(path=str(damaged), expected_current={k: client[k] for k in ("version_hash", "imports")}),
            succeeds=False,
        )
        assert err["code"] == "ValidationFailed" and "obligations" in err["message"], err
        assert package_tables(c, "extract")["functions"].keys() == new_edges.keys()
        print("compatible repin passed and stale inputs rejected")


if __name__ == "__main__":
    with TemporaryDirectory() as tmp, ThreadPoolExecutor(2) as pool:
        root = Path(tmp)
        binary = Path(sys.argv[1]).resolve()
        jobs = [
            pool.submit(run, binary, root / store, store, profile)
            for store, profile in [("file", "linux-core"), ("sqlite", "linux-examples")]
        ]
        replace(binary, root, *(job.result() for job in jobs))
