"""Closed nested substitutions, exact receipts and compatible provider changes."""

from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

from check_result_specializations import DRAFT, SIG, PORTABLE
from check_sum_calls import (
    FORMS,
    VERSION,
    apply,
    archived_function_rows,
    check_source_identities,
    clean_git_package,
    create,
    digest,
    hashed,
    io,
    operations,
    package_tables,
    pin,
    publish,
    session,
    verify,
)

PROVIDERS = {
    name: (sig, body) for name, sig, body in FORMS if name in {"or_else", "ok_or", "empty", "present"}
}
PROVIDERS["ok"] = (SIG, archived_function_rows(DRAFT / "packages/profiles/linux-core/stdlib")[PORTABLE][-1])
A = "Result<I32,U8>"
B = "Option<Bool>"
ROWS = [
    (
        "pick",
        "or_else",
        [A],
        f"(value: Option<{A}>, fallback: {A}) -> {A}",
        "value, fallback",
        [0, 1],
        "Some(Ok(7)),Err(42)",
        "Ok(7)",
    ),
    (
        "other",
        "or_else",
        ["Result<U8,I32>"],
        "(value: Option<Result<U8,I32>>, fallback: Result<U8,I32>) -> Result<U8,I32>",
        "value, fallback",
        [0, 1],
        "None,Err(-2)",
        "Err(-2)",
    ),
    (
        "join",
        "ok_or",
        [A, B],
        f"(reason: {B}, item: Option<{A}>) -> Result<{A},{B}>",
        "item, reason",
        [1, 0],
        "Some(false), Some(Err(9))",
        "Ok(Err(9))",
    ),
    ("empty_nested", "empty", [B], f"() -> Option<{B}>", "", [], "", "None"),
    (
        "extract",
        "ok",
        [A, B],
        f"(input: Result<{A},{B}>) -> Option<{A}>",
        "input",
        [0],
        "Ok(Err(5))",
        "Some(Err(5))",
    ),
    (
        "discard",
        "ok",
        [A, "Option<U8>"],
        f"(input: Result<{A},Option<U8>>) -> Option<{A}>",
        "input",
        [0],
        "Err(Some(2))",
        "None",
    ),
    (
        "own",
        "present",
        ["Option<ByteVec>"],
        "(items: Option<ByteVec>) -> Option<Option<ByteVec>>",
        "items",
        [0],
        "Some(vec![8])",
        "Some(Some(vec![8]))",
    ),
]


def make(owner, row):
    name, target, types, sig, args, *_ = row
    return io.linux_function(
        owner, name, sig, "{ options::" + target + "::<" + ", ".join(types) + ">(" + args + ") }"
    )


def controls(c, provider):
    _, _, _, sig, _, *_ = ROWS[0]
    for n, t in enumerate(
        [
            "",
            "::<_>",
            "::<Result<I32,T>>",
            "::<Result<I32,I8>>",
            "::<Result<U8,I32>>",
            "::<Result<I32,U8>, U8>",
        ]
    ):
        ops = io.linux_function("options", "invalid", sig, "{ options::or_else" + t + "(value, fallback) }")
        err = apply(c, provider, f"wrong{n}", [io.PLAIN, *ops], succeeds=False)
        if n < 3:
            assert err["code"] == "InvalidArguments", err
        else:
            assert ("complete and concrete" if n == 5 else "argument disagrees") in err["message"], err
    for n, (sig, body) in enumerate(
        [
            (
                sig.replace("fallback: " + A, "fallback: Result<I32,I8>"),
                "{ options::or_else::<Result<I32,U8>>(value, fallback) }",
            ),
            (ROWS[4][3], "{ options::ok::<Result<I32,U8>, Option<U8>>(input) }"),
            ("() -> Option<Option<Bool>>", "{ options::empty() }"),
            ("() -> Option<Option<Bool>>", "{ options::empty::<Option<U8>>() }"),
            ("<T>(value: Option<T>, fallback: T) -> T", "{ options::or_else::<_>(value, fallback) }"),
            ("<T>(value: Option<T>, fallback: T) -> T", "{ fallback + fallback }"),
            ("<T>(value: Option<T>, fallback: T) -> T", "{ options::or_else::<U>(value, fallback) }"),
            (
                "(a: Option<ByteVec>, b: Option<ByteVec>) -> Result<ByteVec,Option<ByteVec>>",
                "{ options::ok_or::<ByteVec, Option<ByteVec>>(a, a) }",
            ),
        ]
    ):
        err = apply(
            c,
            provider,
            f"invalid{n}",
            [io.PLAIN, *io.linux_function("options", "invalid", sig, body)],
            succeeds=False,
        )
        reason = [
            "argument disagrees",
            "argument disagrees",
            "does not admit",
            "result disagrees",
            "exact generic sum constructor",
            "by-value sum slot",
            "exact generic sum constructor",
            "move a slot twice",
        ][n]
        assert reason in err["message"], err
    for kind in ("requires", "ensures"):
        for n, call in enumerate([operations("promise", *PROVIDERS["present"]), make("options", ROWS[0])]):
            plain = dict(io.PLAIN, rules=[dict(kind=kind, predicate="false")])
            err = apply(c, provider, f"{kind}{n}", [plain, *call], succeeds=False)
            assert "empty" in err["message"], err


def observe(work, c, pub, store, changed):
    level = "O3" if store == "sqlite" else "O0"
    built = io.build(c, pub, level == "O3")
    assert built["verification_status"] == "unchecked"
    program = ["fn main() {"]
    for name, *_, inputs, result in ROWS:
        sym = built["exports"]["client." + name]
        if changed and name == "pick":
            result = "Err(42)"
        program.append(f"assert_eq!(restored::{sym}({inputs}), {result});")
    program.append("}")
    subprocess.run(
        [io.compile_witness(work, built, level, "nested", "\n".join(program))], check=True, timeout=30
    )
    return built["build_inputs"]


def receipts(tables, ids, providers, version, inputs, checks):
    edges = {
        r["callerImplHash"]: r
        for r in tables["verification_obligations"].values()
        if r["kind"] == "call_compatibility"
    }
    proofs = {r["implementation_proof"]["obligation_hash"]: r for r in checks}
    assert len(edges) == len(proofs) == len(ROWS)
    contract = providers["plain"]
    for name, target, args, sig, _, slots, *_ in ROWS:
        caller = ids[name]
        row = tables["functions"][caller]
        body = row["semanticBody"]
        assert body["body"]["call"]["arguments"] == slots
        assert body["body"]["call"]["type_arguments"] == args
        assert body["body"]["result"] == sig.split(" -> ")[1]
        assert "::<" + ", ".join(args) + ">" in row["canonicalBody"]
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", body)
        binding = dict(
            target_arch="x86_64",
            target_os="linux",
            binding_arch="",
            binding_os="",
            interface=dict(
                name="options." + target,
                version_hash=version,
                interface_hash=providers[target + "_api"],
                required_contract_hash=contract,
            ),
            provider_inputs_hash=hashed("llmlang-dependent-provider-inputs/v1", version, {}),
        )
        context = {k: inputs[k] for k in ("language_version", "language_component_registry_digest")}
        context.update(
            binding=binding,
            type_arguments=args,
            caller_provided_contract_hash=contract,
            callee_provided_contract_hash=contract,
        )
        ctx = hashed("llmlang-verification-context/v1", context)
        edge = edges[caller]
        assert ctx == edge["verificationContextHash"]
        obligation = hashed(
            "llmlang-verification-obligation/v1",
            dict(
                kind="call_compatibility",
                caller_impl_hash=caller,
                callee_impl_hash=providers[target],
                caller_required_contract_hash=contract,
                verification_context_hash=ctx,
            ),
        )
        assert edge["obligationHash"] == obligation
        proof = proofs[obligation]
        assert proof["refinement_proof"] == "identical_empty_contract"
        assert proof["implementation_proof"] == dict(
            backend="parametric_sum",
            provider=providers[target],
            type_arguments=args,
            obligation_hash=obligation,
        )


def run(server, work, store):
    with session(server, work / "author", store) as c:
        provider = apply(
            c,
            create(c, "options"),
            "provider",
            [VERSION, io.PLAIN, *(op for k, v in PROVIDERS.items() for op in operations(k, *v))],
        )
        ids = provider["identities"]
        assert ids["ok"] == PORTABLE
        controls(c, provider)
        local = apply(
            c,
            provider,
            "local",
            [
                io.PLAIN,
                *make("options", ROWS[2]),
                *io.linux_function(
                    "options",
                    "wrap",
                    f"(arg: {A}) -> Option<{A}>",
                    f'{{ call::<{A}>("{ids["present"]}", "{ids["plain"]}", arg) }}',
                ),
            ],
        )
        verify(c, local)
        first = publish(c, local)
        base = apply(
            c,
            create(c, "client"),
            "requirements",
            [
                VERSION,
                io.PLAIN,
                pin(first["version_hash"]),
                *(operations(k, *v)[1] for k, v in PROVIDERS.items()),
            ],
        )
        calls = [make("client", row) for row in ROWS]
        staged = apply(c, base, "calls", [io.PLAIN, *(op for call in calls for op in call)])
        before = verify(c, staged)["dependency_upgrade"]["checks"]
        original = publish(c, staged)
        print(store, original["version_hash"], len(before))
        old = clean_git_package(work / "old", original)
        previous = observe(work, c, original, store, False)
        receipts(
            package_tables(c, "client"), staged["identities"], ids, first["version_hash"], previous, before
        )
        sig, _ = PROVIDERS["or_else"]
        replacement = operations("or_else", sig, "{ fallback }")
        replacement[2]["expected_implementation"] = ids["or_else"]
        changed = apply(
            c, c.call("open_workspace", {"package_name": "options"}), "update", [io.PLAIN, *replacement]
        )
        verify(c, changed)
        second = publish(c, changed)
        updated = apply(
            c,
            c.call("open_workspace", {"package_name": "client"}),
            "repin",
            [io.PLAIN, pin(second["version_hash"]), *(call[0] for call in calls)],
        )
        after = verify(c, updated)["dependency_upgrade"]["checks"]
        current = publish(c, updated)
        assert (
            first["version_hash"] != second["version_hash"]
            and original["version_hash"] == current["version_hash"]
        )
        assert all(updated["identities"][r[0]] == staged["identities"][r[0]] for r in ROWS)
        assert not {x["verification_context_hash"] for x in before} & {
            x["verification_context_hash"] for x in after
        }
        archives = [
            (clean_git_package(work / p["package_name"], p), package_tables(c, p["package_name"]), p)
            for p in (second, current)
        ]
        print(store, first["version_hash"], second["version_hash"])
    with session(server, work / "restore", store) as c:
        for archive, tables, p in archives:
            assert c.call("import_package", {"path": str(archive)})["version_hash"] == p["version_hash"]
            assert tables == package_tables(c, p["package_name"])
            if p == current:
                inputs = observe(work, c, p, store, True)
            else:
                level = "O3" if store == "sqlite" else "O0"
                built = io.build(c, p, level == "O3")
                inputs = built["build_inputs"]
                wrap, join = [built["exports"]["options." + k] for k in ("wrap", "join")]
                witness = f"fn main() {{ assert_eq!(restored::{wrap}(Err(5)),Some(Err(5))); assert_eq!(restored::{join}(Some(true),None),Err(Some(true))); }}"
                subprocess.run(
                    [io.compile_witness(work, built, level, "local", witness)], check=True, timeout=30
                )
            check_source_identities(tables, inputs, archived_function_rows(archive))
        receipts(
            tables,
            updated["identities"],
            {**ids, **changed["identities"]},
            second["version_hash"],
            inputs,
            after,
        )
        assert inputs != previous
        for args in [dict(expected_build_inputs=previous), dict(expected_imports=original["imports"])]:
            params = dict(
                package_name="client",
                target="linux-x86_64",
                expected_version_hash=current["version_hash"],
                expected_imports=current["imports"],
                optimize=store == "sqlite",
            )
            assert c.call("build_package", {**params, **args}, succeeds=False)["code"] == "MissingDependency"
    stale = work / "stale"
    shutil.copytree(archive, stale)
    for suffix in ("dump", "index.pb"):
        filename = "verification_obligations." + suffix
        shutil.copyfile(old / filename, stale / filename)
    with session(server, work / "stalecheck", store) as c:
        c.call("import_package", {"path": str(archives[0][0])})
        err = c.call("import_package", {"path": str(stale)}, succeeds=False)
        assert "call obligations disagree" in err["message"], err
    print(store, "passed")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("assertions required")
    with TemporaryDirectory() as d:
        for store in ["file", "sqlite"]:
            run(Path(sys.argv[1]).resolve(), Path(d) / store, store)
