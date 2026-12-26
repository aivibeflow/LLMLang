"""Explicit binder forwarding and closed incoming specializations over HTTP MCP."""

from pathlib import Path
from tempfile import TemporaryDirectory
import sys
import json
import subprocess
import shutil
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

LEAVES = [row for row in FORMS if row[0] in {"or_else", "ok_or"}] + [
    ("alternative", "<T>(value: Option<T>, fallback: T) -> T", "{ fallback }"),
    ("choose", "<T, E>(item: Option<T>, spare: E) -> Option<T>", "{ item }"),
]
SIG = "<Item>(value: Option<Item>, fallback: Item) -> Item"
BODY = "{ options::or_else::<Item>(value, fallback) }"
REV = "<Left, Right>(spare: Left, item: Option<Right>) -> Option<Right>"
SWAP = "{ options::choose::<Right, Left>(item, spare) }"


def declarations(ids):
    return [
        ("pick", SIG, BODY),
        ("alias_pick", SIG.replace("Item", "Value"), BODY.replace("Item", "Value")),
        ("opposite", REV, SWAP),
        (
            "wrapped",
            REV.replace("spare: Left", "spare: Option<Left>"),
            SWAP.replace("Right, Left", "Right, Option<Left>"),
        ),
        (
            "outcome",
            REV.replace("spare: Left", "spare: Result<Left,Right>"),
            SWAP.replace("Right, Left", "Right, Result<Left,Right>"),
        ),
        (
            "pair",
            "<Val, Fault>(error: Fault, value: Option<Val>) -> Result<Val,Fault>",
            f'{{ call::<Val, Fault>("{ids["ok_or"]}", "{ids["plain"]}", value, error) }}',
        ),
    ]


CLOSED = [
    (
        "one",
        "(value: Option<Result<I32,U8>>, fallback: Result<I32,U8>) -> Result<I32,U8>",
        "{ options::pick::<Result<I32,U8>>(value, fallback) }",
        "Some(Ok(7)),Err(42)",
        "Ok(7)",
    ),
    (
        "two",
        "(spare: Option<U8>, item: Option<Result<I32,U8>>) -> Option<Result<I32,U8>>",
        "{ options::opposite::<Option<U8>, Result<I32,U8>>(spare, item) }",
        "Some(9),Some(Ok(-1))",
        "Some(Ok(-1))",
    ),
    (
        "three",
        "(reason: Option<Bool>, item: Option<ByteVec>) -> Result<ByteVec,Option<Bool>>",
        "{ options::pair::<ByteVec, Option<Bool>>(reason, item) }",
        "Some(true),None",
        "Err(Some(true))",
    ),
    (
        "four",
        "(spare: Option<Option<Bool>>, item: Option<U8>) -> Option<U8>",
        "{ options::wrapped::<Option<Bool>, U8>(spare, item) }",
        "Some(None),Some(42)",
        "Some(42)",
    ),
    (
        "five",
        "(spare: Result<U8,Option<I32>>, item: Option<Option<I32>>) -> Option<Option<I32>>",
        "{ options::outcome::<U8, Option<I32>>(spare, item) }",
        "Err(Some(-2)),Some(None)",
        "Some(None)",
    ),
]


def controls(c, stage, ids):
    bad = [
        (SIG, BODY.replace("::<Item>", "")),
        (SIG, BODY.replace("Item", "Unknown")),
        (SIG, BODY.replace("Item", "_")),
        (SIG, BODY.replace("Item", "I32")),
        (SIG.replace("Item", "Bool"), BODY.replace("Item", "Bool")),
        (SIG, BODY.replace("or_else", "absent")),
        (REV, SWAP.replace("Right, Left", "Left, Right")),
        (REV, SWAP.replace("Right, Left", "Right, Right")),
        (REV, SWAP.replace("Right, Left", "Right, Option<Left>")),
        (REV, SWAP.replace("item, spare", "spare, item")),
        (REV.replace("Left", "Right"), SWAP.replace("Left", "Right")),
        (SIG, "{ fallback + fallback }"),
        (SIG, '{ call::<Item>("' + "0" * 64 + '", "' + ids["plain"] + '", value, fallback) }'),
        (SIG, '{ call::<Item>("' + ids["or_else"] + '", "' + "0" * 64 + '", value, fallback) }'),
    ]
    for i, (sig, text) in enumerate(bad):
        err = apply(
            c, stage, f"bad{i}", [io.PLAIN, *io.linux_function("options", "bad", sig, text)], succeeds=False
        )
        reason = (
            ["exact generic sum constructor"] * 4
            + ["shadows a built-in", "missing generic sum interface"]
            + ["argument disagrees"] * 4
            + [
                "duplicate type parameter",
                "by-value sum slot",
                "missing exact sum provider",
                "contract differs",
            ]
        )[i]
        assert reason in err["message"], err
    for kind in ("requires", "ensures"):
        err = apply(
            c,
            stage,
            kind,
            [
                dict(io.PLAIN, rules=[dict(kind=kind, predicate="false")]),
                *io.linux_function("options", "bad", SIG, BODY),
            ],
            succeeds=False,
        )
        assert "empty contract" in err["message"], err


def observe(c, work, store, pub, replaced):
    opt = store == "sqlite"
    built = io.build(c, pub, opt)
    assert built["verification_status"] == "unchecked"
    program = ["fn main() {"]
    for name, _, _, inputs, result in CLOSED:
        if replaced and name == "one":
            result = "Err(42)"
        program.append(f"assert_eq!(restored::{built['exports']['client.'+name]}({inputs}),{result});")
    program.append("}")
    subprocess.run(
        [io.compile_witness(work, built, "O3" if opt else "O0", "relay", "\n".join(program))],
        check=True,
        timeout=30,
    )
    return built["build_inputs"]


def evidence(c, providers, clients, version, inputs, checks, replaced):
    options = package_tables(c, "options")
    client = package_tables(c, "client")
    leaves = options["functions"]
    if not replaced:
        assert providers["alias_pick"] != providers["pick"]
        assert leaves[providers["alias_pick"]]["bodyHash"] == leaves[providers["pick"]]["bodyHash"]
    assert "::<Right, Left>" in leaves[providers["opposite"]]["canonicalBody"]
    contract = providers["plain"]
    keys = []

    def edge(tables, caller, target, types, slots, local):
        pin = providers[target]
        row = tables["functions"][caller]
        ast = row["semanticBody"]
        assert digest("llmlang-semantic-ast/v1", ast) == row["bodyHash"]
        call = ast["body"]["call"]
        assert call["type_arguments"] == types and call["arguments"] == slots
        ctx = {k: inputs[k] for k in ("language_version", "language_component_registry_digest")}
        ctx.update(
            type_arguments=types,
            caller_provided_contract_hash=contract,
            callee_provided_contract_hash=contract,
        )
        if call["kind"] == "direct_call":
            assert local and call["reference"]["impl_hash"] == pin
            ctx["dependencies"] = {}
        else:
            binding = dict(
                target_arch="x86_64",
                target_os="linux",
                binding_arch="" if local else "x86_64",
                binding_os="" if local else "linux",
                interface=dict(
                    name="options." + target,
                    version_hash=version,
                    interface_hash=providers[target + "_api"],
                    required_contract_hash=contract,
                ),
            )
            if not local:
                binding["provider_inputs_hash"] = hashed("llmlang-dependent-provider-inputs/v1", version, {})
            ctx["binding"] = binding
        context = hashed("llmlang-verification-context/v1", ctx)
        oid = hashed(
            "llmlang-verification-obligation/v1",
            dict(
                kind="call_compatibility",
                caller_impl_hash=caller,
                callee_impl_hash=pin,
                caller_required_contract_hash=contract,
                verification_context_hash=context,
            ),
        )
        receipt = tables["verification_obligations"][oid]
        assert receipt["verificationContextHash"] == context and receipt["calleeImplHash"] == pin
        keys.append((caller, pin, types, context, oid))
        if not local:
            check = next(x for x in checks if x["implementation_proof"]["obligation_hash"] == oid)
            assert check["implementation_proof"] == dict(
                backend="parametric_sum", provider=pin, type_arguments=types, obligation_hash=oid
            )
            assert check["refinement_proof"] == "identical_empty_contract"

    for name, leaf, args, slots in [
        ("pick", "alternative" if replaced else "or_else", ["T"], [0, 1]),
        ("alias_pick", "or_else", ["T"], [0, 1]),
        ("opposite", "choose", ["U", "T"], [1, 0]),
        ("pair", "ok_or", ["T", "U"], [1, 0]),
        ("wrapped", "choose", ["U", "Option<T>"], [1, 0]),
        ("outcome", "choose", ["U", "Result<T,U>"], [1, 0]),
    ]:
        edge(options, providers[name], leaf, args, slots, True)
    for name, target, args in [
        ("one", "pick", ["Result<I32,U8>"]),
        ("two", "opposite", ["Option<U8>", "Result<I32,U8>"]),
        ("three", "pair", ["ByteVec", "Option<Bool>"]),
        ("four", "wrapped", ["Option<Bool>", "U8"]),
        ("five", "outcome", ["U8", "Option<I32>"]),
    ]:
        edge(client, clients[name], target, args, [0, 1], False)
    assert len(checks) == len(CLOSED)
    for check in checks:
        assert check["status"] == "VERIFIED" and check["assumptions"] == []
    print("context/obligation ledger", hashed("forwarding-driver-v1", keys))
    return keys


def run(server, work, store):
    with session(server, work / "author", store) as c:
        leaves = apply(
            c,
            create(c, "options"),
            "leaf",
            [VERSION, io.PLAIN, *(op for row in LEAVES for op in operations(*row))],
        )
        ids = leaves["identities"]
        forwarded = [io.linux_function("options", *row) for row in declarations(ids)]
        stage = apply(c, leaves, "forward", [io.PLAIN, *(op for ops in forwarded for op in ops)])
        controls(c, stage, ids)
        verify(c, stage)
        first = publish(c, stage)
        print(store, first["version_hash"])
        old_provider = clean_git_package(work / "old_provider", first)
        required = [op[1] for op in forwarded]
        calls = [io.linux_function("client", *row[:3]) for row in CLOSED]
        base = apply(
            c, create(c, "client"), "imports", [VERSION, io.PLAIN, pin(first["version_hash"]), *required]
        )
        for i, bad in enumerate(["", "::<Option<U8>>", "::<Result<I32,U8>,Option<U8>>"]):
            name, sig, text, *_ = CLOSED[1]
            text = text.replace("::<Option<U8>, Result<I32,U8>>", bad)
            err = apply(
                c,
                base,
                f"closed{i}",
                [io.PLAIN, *io.linux_function("client", name, sig, text)],
                succeeds=False,
            )
            assert ["does not admit", "complete and concrete", "argument disagrees"][i] in err["message"], err
        caller = apply(c, base, "calls", [io.PLAIN, *(op for ops in calls for op in ops)])
        before = verify(c, caller)["dependency_upgrade"]["checks"]
        original = publish(c, caller)
        print(store, original["version_hash"], len(before))
        previous = observe(c, work, store, original, False)
        old = clean_git_package(work / "old", original)
        providers = {**ids, **stage["identities"]}
        keys = evidence(c, providers, caller["identities"], first["version_hash"], previous, before, False)
        change = io.linux_function("options", "pick", SIG, BODY.replace("or_else", "alternative"))
        change[2]["expected_implementation"] = providers["pick"]
        changed = apply(
            c, c.call("open_workspace", {"package_name": "options"}), "replace", [io.PLAIN, *change]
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
        assert all(updated["identities"][r[0]] == caller["identities"][r[0]] for r in CLOSED)
        assert not {x["verification_context_hash"] for x in before} & {
            x["verification_context_hash"] for x in after
        }
        archives = [
            (clean_git_package(work / p["package_name"], p), package_tables(c, p["package_name"]), p)
            for p in (second, current)
        ]
        print(store, second["version_hash"])
    with session(server, work / "restore", store) as c:
        for archive, tables, p in archives:
            assert c.call("import_package", {"path": str(archive)})["version_hash"] == p["version_hash"]
            assert tables == package_tables(c, p["package_name"])
        inputs = observe(c, work, store, current, True)
        check_source_identities(tables, inputs, archived_function_rows(archive))
        latest = evidence(
            c,
            {**providers, **changed["identities"]},
            updated["identities"],
            second["version_hash"],
            inputs,
            after,
            True,
        )
        assert keys[0][:2] != latest[0][:2] and keys[3] == latest[3]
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
    bad_provider = work / "wrong_provider"
    shutil.copytree(archives[0][0], bad_provider)
    for suffix in ("dump", "index.pb"):
        filename = "verification_obligations." + suffix
        shutil.copyfile(old_provider / filename, bad_provider / filename)
    with session(server, work / "bad_inner", store) as c:
        err = c.call("import_package", {"path": str(bad_provider)}, succeeds=False)
        assert "call obligations disagree" in err["message"], err

    def ledger(keys, checks):
        result = []
        for caller, provider, types, ctx, oid in keys:
            row = dict(caller=caller, provider=provider, arguments=types, context=ctx, obligation=oid)
            for check in checks:
                if check["caller_impl_hash"] == caller:
                    row["dependency_context"] = check["verification_context_hash"]
                    leaf = next(k for k in keys if k[0] == provider)
                    by_position = dict(zip(("T", "U"), types))
                    if len(types) == 2:
                        by_position.update(
                            {
                                "Option<T>": f"Option<{types[0]}>",
                                "Result<T,U>": f"Result<{types[0]},{types[1]}>",
                            }
                        )
                    row["closed_leaf"] = [leaf[1], [by_position[v] for v in leaf[2]]]
            result.append(row)
        return result

    print(store, "passed")
    return {
        "client": original["version_hash"],
        first["version_hash"]: ledger(keys, before),
        second["version_hash"]: ledger(latest, after),
    }


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("assertions required")
    with TemporaryDirectory() as d:
        for store in ["file", "sqlite"]:
            result = run(Path(sys.argv[1]).resolve(), Path(d) / store, store)
            if store == "file":
                first = result
            else:
                assert result == first
        path = Path(__file__).resolve().parents[2] / "draft/reports/implementation-046-forwarding.json"
        text = json.dumps(result, indent=2, sort_keys=True) + "\n"
        if sys.argv[2:] == ["--write-ledger"]:
            path.write_text(text)
        assert path.read_text() == text
