"""ADR-046 cross-publication forwarding with independently pinned intermediate calls."""

from pathlib import Path
from tempfile import TemporaryDirectory
import sys
import subprocess
import json
import shutil
from check_sum_calls import (
    scope,
    VERSION,
    apply,
    create,
    io,
    package_tables,
    publish,
    session,
    verify,
    clean_git_package,
    digest,
    hashed,
)
from unified_size_spelling_e2e import public_function

LEAF = "<T, E>(item: Option<T>, spare: E) -> Option<T>"
SIG = "<Left, Right>(spare: Result<Left,Right>, item: Option<Right>) -> Option<Right>"


def pin(pub):
    return dict(
        op="put_import", type="native_package", library=pub["package_name"], version=pub["version_hash"]
    )


def choose(which):
    return io.linux_function(
        "bridge", "route", SIG, "{ " + which + "::choose::<Right, Result<Left,Right>>(item, spare) }"
    )


def forward(name, slot, callee):
    return io.linux_function(
        "relay", name, SIG, "{ " + slot + "::" + callee + "::<Left, Right>(spare, item) }"
    )


def observe(c, work, store, pub, replaced):
    built = io.build(c, pub, store == "sqlite")
    assert built["verification_status"] == "unchecked"
    sym = built["exports"]["client.pick"]
    program = "fn main() {"
    for value in ("Some(Some(-42))", "Some(None)", "None"):
        expected = "None" if replaced else value
        program += f"assert_eq!(restored::{sym}(Err(Some(5)),{value}),{expected});"
    program += "}"
    subprocess.run(
        [io.compile_witness(work, built, "O3" if store == "sqlite" else "O0", "chain", program)],
        check=True,
        timeout=30,
    )
    return built["build_inputs"]


def evidence(c, states, pubs, checks, inputs, leaf):
    edges = []
    for owner, name, slot, target, types, positions in [
        ("client", "pick", "relay", "top", ["U8", "Option<I32>"], [0, 1]),
        ("relay", "top", "relay", "middle", ["T", "U"], [0, 1]),
        ("relay", "middle", "bridge", "route", ["T", "U"], [0, 1]),
        ("bridge", "route", leaf, "choose", ["U", "Result<T,U>"], [1, 0]),
    ]:
        caller = states[owner][name]
        provider = states[slot][target]
        tables = package_tables(c, owner)
        row = tables["functions"][caller]
        ast = row["semanticBody"]
        assert row["bodyHash"] == digest("llmlang-semantic-ast/v1", ast)
        call = ast["body"]["call"]
        assert call["type_arguments"] == types and call["arguments"] == positions
        contract = states[slot]["plain"]
        version = pubs[slot]["version_hash"]
        portable = slot in ("red", "blue")
        binding = dict(
            target_arch="x86_64",
            target_os="linux",
            binding_arch="" if portable else "x86_64",
            binding_os="" if portable else "linux",
            interface=dict(
                name=slot + "." + target,
                version_hash=version,
                interface_hash=states[slot][target + "_api"],
                required_contract_hash=contract,
            ),
        )
        if owner != slot:
            assert call["reference"]["package_slot"] == slot
            binding["provider_inputs_hash"] = hashed(
                "llmlang-dependent-provider-inputs/v1", version, pubs[slot]["imports"]
            )
        context = {k: inputs[k] for k in ("language_version", "language_component_registry_digest")}
        context.update(
            binding=binding,
            type_arguments=types,
            caller_provided_contract_hash=contract,
            callee_provided_contract_hash=contract,
        )
        ctx = hashed("llmlang-verification-context/v1", context)
        oid = hashed(
            "llmlang-verification-obligation/v1",
            dict(
                kind="call_compatibility",
                caller_impl_hash=caller,
                callee_impl_hash=provider,
                caller_required_contract_hash=contract,
                verification_context_hash=ctx,
            ),
        )
        receipt = tables["verification_obligations"][oid]
        assert receipt["verificationContextHash"] == ctx and receipt["calleeImplHash"] == provider
        edge = dict(
            owner=owner, caller=caller, provider=provider, arguments=types, context=ctx, obligation=oid
        )
        if owner != slot:
            check = next(x for x in checks if x["caller_impl_hash"] == caller)
            assert check["implementation_proof"] == dict(
                backend="parametric_sum", provider=provider, type_arguments=types, obligation_hash=oid
            )
            assert check["refinement_proof"] == "identical_empty_contract" and check["status"] == "VERIFIED"
            edge["dependency_context"] = check["verification_context_hash"]
        edges.append(edge)
    assert all(x["status"] == "VERIFIED" and not x["assumptions"] for x in checks)
    # The first binding becomes unselected after replacement. Its stored
    # declaration still gets checked, but is outside this selected path.
    assert len(checks) == (3 if leaf == "red" else 4)
    return edges


def reject(c, base):
    for i, text in enumerate(
        [
            "{ missing::choose::<Right, Result<Left,Right>>(item, spare) }",
            "{ red::choose(item, spare) }",
            "{ red::choose::<Right>(item, spare) }",
            "{ red::choose::<Left, Result<Left,Right>>(item, spare) }",
            "{ red::choose::<Right, Result<Right,Left>>(item, spare) }",
            "{ red::choose::<Right, Result<Left,Right>>(spare, item) }",
            "{ red::choose::<Unknown, Result<Left,Right>>(item, spare) }",
        ]
    ):
        err = apply(
            c, base, f"bad{i}", [io.PLAIN, *io.linux_function("bridge", "bad", SIG, text)], succeeds=False
        )
        reason = [
            "exact missing version pin",
            "exact generic sum constructor",
            "complete and concrete",
            "argument disagrees",
            "argument disagrees",
            "argument disagrees",
            "exact generic sum constructor",
        ][i]
        assert reason in err["message"], err
    for kind in ("requires", "ensures"):
        err = apply(
            c,
            base,
            kind,
            [dict(io.PLAIN, rules=[dict(kind=kind, predicate="false")]), *choose("red")],
            succeeds=False,
        )
        assert "empty contract" in err["message"], err


def stale_receipts(server, work, store, original, current, owner, *, include_runs=False):
    stale = work / ("bad_" + owner)
    shutil.copytree(current[owner], stale)
    tables = ["verification_obligations"]
    if include_runs:
        tables.append("verification_runs")
    for table in tables:
        for suffix in ("dump", "index.pb"):
            filename = table + "." + suffix
            shutil.copyfile(original[owner] / filename, stale / filename)
    with session(server, work / ("stale_" + owner), store) as c:
        for name, path in {**original, **current}.items():
            if name == owner:
                break
            c.call("import_package", {"path": str(path)})
        err = c.call("import_package", {"path": str(stale)}, succeeds=False)
        assert "call obligations disagree" in err["message"], err


def run(server, work, store):
    with session(server, work / "author", store) as c:
        pubs = {}
        states = {}

        def finish(name, state):
            proof = verify(c, state)
            states[name] = state["identities"]
            pubs[name] = publish(c, state)
            print(name, pubs[name]["version_hash"], flush=True)
            return proof.get("dependency_upgrade", {}).get("checks", [])

        imports = []
        for name, body in [("red", "{ item }"), ("blue", "{ None }")]:
            ops = public_function(name, "choose", LEAF, body)
            finish(name, apply(c, create(c, name), "leaves", [VERSION, io.PLAIN, *ops]))
            imports.extend([pin(pubs[name]), dict(ops[1], id=name + "_api")])
        start = create(c, "bridge")
        wrong = dict(pin(pubs["red"]), version=pubs["blue"]["version_hash"])
        err = apply(c, start, "wrong_pin", [VERSION, io.PLAIN, wrong, *imports[1:]], succeeds=False)
        assert err["code"] == "MissingDependency" and wrong["version"] in err["message"], err
        base = apply(c, start, "imports", [VERSION, io.PLAIN, *imports])
        reject(c, base)
        route = choose("red")
        finish("bridge", apply(c, base, "route", [io.PLAIN, *route]))
        base = apply(c, create(c, "relay"), "pin", [VERSION, io.PLAIN, pin(pubs["bridge"]), route[1]])
        mid = forward("middle", "bridge", "route")
        top = forward("top", "relay", "middle")
        staged = apply(c, base, "mid", [io.PLAIN, *mid])
        finish("relay", apply(c, staged, "top", [io.PLAIN, *top]))
        states["relay"] = {**staged["identities"], **states["relay"]}
        base = apply(c, create(c, "client"), "pin", [VERSION, io.PLAIN, pin(pubs["relay"]), top[1]])
        run = io.linux_function(
            "client",
            "pick",
            "(spare: Result<U8,Option<I32>>, item: Option<Option<I32>>) -> Option<Option<I32>>",
            "{ relay::top::<U8, Option<I32>>(spare, item) }",
        )
        checks = finish("client", apply(c, base, "run", [io.PLAIN, *run]))

        prior = dict(pubs)
        assert states["red"]["choose"] != states["blue"]["choose"]
        previous = observe(c, work, store, pubs["client"], False)
        first = evidence(c, states, pubs, checks, previous, "red")
        original = {name: clean_git_package(work / ("original_" + name), pub) for name, pub in pubs.items()}
        change = choose("blue")
        change[2]["expected_implementation"] = states["bridge"]["route"]

        def update(name, ops):
            current = c.call("open_workspace", {"package_name": name})
            earlier = states[name]
            result = finish(name, apply(c, current, "change", [io.PLAIN, *ops]))
            states[name] = {**earlier, **states[name]}
            return result

        cycle = apply(
            c,
            c.call("open_workspace", {"package_name": "red"}),
            "cycle",
            [pin(pubs["client"])],
            succeeds=False,
        )
        assert "red -> client -> relay -> bridge -> red" in cycle["message"], cycle
        update("bridge", change)
        candidate = apply(
            c,
            c.call("open_workspace", {"package_name": "relay"}),
            "conflict",
            [io.PLAIN, pin(pubs["bridge"]), mid[0], top[0]],
        )
        failure = c.call("verify_workspace", scope(candidate))
        assert not failure["report"]["ok"] and "obligation differs" in failure["report"]["message"], failure
    with session(server, work / "replace", store) as c:
        for name in ["red", "blue", "bridge", "relay"]:
            c.call("import_package", {"path": str(original[name])})
        # This isolated restart excludes the old client. Replay its original
        # source only once the replacement and its direct importer agree.
        update("bridge", change)
        update("relay", [pin(pubs["bridge"]), mid[0], top[0]])
        assert prior["relay"]["version_hash"] == pubs["relay"]["version_hash"]
        base = apply(c, create(c, "client"), "pin", [VERSION, io.PLAIN, pin(pubs["relay"]), top[1]])
        checks = finish("client", apply(c, base, "run", [io.PLAIN, *run]))
        assert prior["client"]["version_hash"] == pubs["client"]["version_hash"]
        current = {
            name: clean_git_package(work / ("current_" + name), pub)
            for name, pub in pubs.items()
            if name not in ("red", "blue")
        }
    with session(server, work / "reopen", store) as c:
        for name, archive in {**original, **current}.items():
            pub = c.call("import_package", {"path": str(archive)})
            assert pub["version_hash"] == pubs[name]["version_hash"]
        latest = observe(c, work, store, pubs["client"], True)
        second = evidence(c, states, pubs, checks, latest, "blue")
        assert previous != latest
        assert first[1] == second[1]
        for i in [0, 2, 3]:
            assert first[i]["dependency_context"] != second[i]["dependency_context"]
            assert first[i]["obligation"] != second[i]["obligation"]
        for i in (0, 2):
            assert first[i]["caller"] == second[i]["caller"]
        err = c.call(
            "build_package",
            dict(
                package_name="client",
                target="linux-x86_64",
                expected_version_hash=pubs["client"]["version_hash"],
                expected_imports=pubs["client"]["imports"],
                expected_build_inputs=previous,
                optimize=store == "sqlite",
            ),
            succeeds=False,
        )
        assert err["code"] == "MissingDependency", err
    for owner in ("bridge", "relay", "client"):
        stale_receipts(server, work, store, original, current, owner)
    print("success", store)
    return dict(
        before=first,
        after=second,
        versions={k: [prior[k]["version_hash"], pubs[k]["version_hash"]] for k in pubs},
    )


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
        path = Path(__file__).resolve().parents[2] / "draft/reports/implementation-046-chains.json"
        text = json.dumps(result, indent=2, sort_keys=True) + "\n"
        if sys.argv[2:] == ["--write-ledger"]:
            path.write_text(text)
        assert path.read_text() == text
