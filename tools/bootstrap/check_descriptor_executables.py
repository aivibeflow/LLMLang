"""Regenerate both exact bootstrap executables via public named-source operations."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import check_descriptor_bootstrap as base
from check_descriptor_bootstrap import (
    cc,
    framing,
    combined,
    io,
    catalog,
    package_tables,
    FRAME,
    COMPILER,
    INPUTS,
    ORIGINAL as STOCK_VERSIONS,
    COMBINED,
    GROUP,
    TIPS as STOCK_TIPS,
    source,
    restore,
    archived_function_rows,
)
from unified_duplicates_e2e import create
from unified_file_buffer_e2e import retain_open, retain_types
from bootstrap_current_unified_boundary_e2e import digest

RECEIPT = base.RECEIPT.with_name("implementation-080-descriptor-executables.json")


# The descriptor graph was derived from the pre-selfbuild compiler.
# Keep that exact input available to --author without selecting it as a product.
ARCHIVE = cc.FIXTURE.parent / "descriptor_preimage"
PREIMAGE = json.loads((ARCHIVE / "compiler_publication.json").read_bytes())
ORIGINAL = {**STOCK_VERSIONS, COMPILER: PREIMAGE["version"]}
TIPS = {**STOCK_TIPS, COMPILER: ARCHIVE / COMPILER}


def author(c, n, t):
    ws = io.apply(
        c,
        create(c, n),
        "provider",
        [dict(op="put_import", type="native_package", library="stdlib", version=framing.OPEN_STDLIB)],
    )
    ws, _ = (retain_open if n == FRAME else retain_types)(c, ws, package_tables(c, "stdlib"))
    contracts = [
        dict(
            op="put_contract",
            id="c" + str(i),
            rules=[
                dict(kind=r["kind"], predicate=r["predicate"]["expression"])
                for r in t["contract_rules"].values()
                if r["contractHash"] == h
            ],
        )
        for i, h in enumerate(t["contracts"])
    ]
    ws = io.apply(c, ws, "contracts", contracts)
    assert set(ws["identities"].values()) == set(t["contracts"])

    def sig(r):
        return t["function_signatures"][r["functionSignatureHash"]]["functionSignatureContent"]

    ops = [
        dict(
            op="put_interface",
            id="i" + str(i),
            name=r["name"],
            signature=sig(r),
            public_contract=r["publicContractHash"],
        )
        for i, r in enumerate(t["interfaces"].values())
    ]
    ws = io.apply(c, ws, "interfaces", ops)
    assert set(ws["identities"].values()) == set(t["interfaces"])
    bindings = {b["implHash"]: b for b in t["bindings"].values()}
    names = {pin: t["interfaces"][b["interfaceHash"]]["name"].split(".")[-1] for pin, b in bindings.items()}
    pending = set(bindings)
    changes = {INPUTS[False]: INPUTS[True]}
    rules = {
        k: {
            r["calleeImplHash"]
            for r in t["verification_obligations"].values()
            if r["kind"] == "call_compatibility" and r["callerImplHash"] == k
        }
        for k in pending
    }
    ordered = []
    while pending:
        ready = sorted(k for k in pending if not rules[k] & pending)
        assert ready
        for k in ready:
            ordered.append(k)
            pending.remove(k)
    assert len(ordered) == len(t["functions"])
    ops = []
    expected = {}
    for i, pin in enumerate(ordered):
        r = t["functions"][pin]
        b = bindings[pin]
        body = r["canonicalBody"]
        if INPUTS[False] in str(r["semanticBody"]) or (n == COMPILER and names[pin] == "main"):
            body = f"// stdlib {framing.OPEN_STDLIB} inputs {INPUTS[True]}\n" + body
        ast = json.dumps(r["semanticBody"])
        for a, d in changes.items():
            ast = ast.replace(a, d)
            body = body.replace(a, d)
        semantic = json.loads(ast)
        if semantic["body"].get("kind") == "checked_stream_dispatch":
            # The dispatch encodes the direct-reference set in implementation order.
            semantic["body"]["direct"].sort(key=lambda item: item["reference"]["impl_hash"])
        if n == COMPILER and names[pin] == "main":
            semantic["body"]["stdlib"] = dict(
                version_hash=framing.OPEN_STDLIB, provider_inputs_hash=INPUTS[True]
            )
        bh = digest("llmlang-semantic-ast/v1", semantic)
        obj = dict(
            function_signature_hash=r["functionSignatureHash"],
            body_hash=bh,
            provided_contract_hash=r["providedContractHash"],
        )
        target = dict(arch=r["arch"], os=r["os"]) if r["arch"] or r["os"] else {}
        val = digest("llmlang-implementation/v2", dict(obj, **target))
        if val != pin:
            changes[pin] = val
        label = "fn%03d" % i
        expected[label] = val
        ops.extend(
            [
                dict(
                    op="put_function",
                    id=label,
                    signature=sig(r),
                    canonical_body=body,
                    provided_contract=r["providedContractHash"],
                    **target,
                ),
                dict(
                    op="bind",
                    interface=b["interfaceHash"],
                    implementation=dict(local=label),
                    expected_implementation=None,
                    **target,
                ),
            ]
        )
        if names[pin] == "main":
            ops.append(
                dict(op="set_entry_point", implementation=dict(local=label), expected_implementation=None)
            )
        if i == len(ordered) - 1 or (
            i + 1 < len(ordered)
            and names[ordered[i + 1]] in ("command", "main", "run_frame", "project_helper", "render_reserved")
        ):
            print("staging", n, i, names[pin], flush=True)
            for op in ops:
                if op["op"] != "put_function" or not op["canonical_body"].startswith("// stdlib "):
                    continue
                wrong = op["canonical_body"].replace(INPUTS[True], "0" * 64)
                assert wrong != op["canonical_body"]
                failure = io.apply(
                    c, ws, "stale-" + op["id"], [dict(op, canonical_body=wrong)], succeeds=False
                )
                assert (
                    failure["code"] in ("InvalidArguments", "ValidationFailed")
                    and "receipt" in failure["message"]
                ), failure
            ws = io.apply(c, ws, "batch" + str(i), ops)
            assert ws["identities"] == expected, [
                (k, expected[k], z) for k, z in ws["identities"].items() if expected[k] != z
            ]
            ops = []
            expected = {}
    print("verifying")
    verified = combined.verify(c, ws)
    report = verified["report"]["report"]
    if n == FRAME:
        assert report["file_cleanup_native_source"] == "CHECKED"
        assert report["file_buffer_native_source"] == "CHECKED_CONDITIONAL"
    print("publishing")
    pub = io.publish(c, ws)
    assert pub["version_hash"] == verified["publication_projection"]["version_hash"]
    print(pub["version_hash"], pub["package_path"])
    return pub, changes


def changed_rows(n, t, path):
    # Decode both named archives independently of the MCP build.
    old = archived_function_rows(TIPS[n])
    new = archived_function_rows(path)
    expected = {FRAME: {"read_file", "write_bytes", "command", "main"}, COMPILER: {"run_frame", "main"}}[n]
    retained = old.keys() & new.keys()
    assert len(old) == len(new) == len(t["bindings"]) and len(retained) == len(old) - len(expected)
    assert all(old[p] == new[p] for p in retained)
    result = {}
    for b in t["bindings"].values():
        pin = b["implHash"]
        role = t["interfaces"][b["interfaceHash"]]["name"].split(".")[-1]
        if role not in expected:
            assert pin in retained
            continue
        assert pin not in old
        before = (
            PREIMAGE["rows"][role]["implementation"]
            if n == COMPILER
            else framing.PINS[
                {"command": "4ed2", "main": "2285", "read_file": "1fad", "write_bytes": "0f72"}[role]
            ]
        )
        assert before not in new and old[before][0] == new[pin][0] and old[before][2:5] == new[pin][2:5]
        result[role] = dict(
            previous=before,
            implementation=pin,
            body=new[pin][1],
            contract=new[pin][2],
            interface=b["interfaceHash"],
        )
    assert result.keys() == expected
    for role, r in result.items():
        text = old[r["previous"]][-1]
        if role in ("run_frame", "read_file", "write_bytes") or n == COMPILER:
            text = f"// stdlib {framing.OPEN_STDLIB} inputs {INPUTS[True]}\n" + text
        for pair in result.values():
            text = text.replace(pair["previous"], pair["implementation"])
        assert text == new[r["implementation"]][-1], role
    return result


def build(c, work, p, versions, path):
    n = p["package_name"]
    b, t = base.checked_build(c, p, versions, archive=path)
    inputs = b["build_inputs"]
    assert b["verification_status"] == "unchecked" and len(inputs["bindings"]) == {FRAME: 73, COMPILER: 49}[n]
    changes = changed_rows(n, t, path)
    result = dict(
        version=versions[n],
        previous=ORIGINAL[n],
        imports=p["imports"],
        changes=changes,
        input_hash=catalog.fingerprint(inputs),
        source=inputs["generated_source_sha256"],
        bindings=len(inputs["bindings"]),
        functions=len(t["functions"]),
        semantic_files=catalog.semantics(path),
        obligations=catalog.fingerprint(t["verification_obligations"]),
        runs=catalog.fingerprint(combined.runs(t)),
    )
    if n == FRAME:
        framing.check_framing(b["artifact"], [path / "functions.dump"])
    else:
        entry = b["bootstrap_package_entry"]
        cc.check_members(t, archived_function_rows(path), entry["members"])
        cc.check_link_selection(
            inputs, entry["bundle"], {k: package_tables(c, k) for k in ("builtin", "syscalls", "stdlib", n)}
        )
        rows = cc.projection(t, entry["members"])
        for k, row in rows.items():
            if k not in changes:
                assert row == PREIMAGE["rows"][k]
        assert entry["rust_sha256"] == inputs["generated_source_sha256"]
        result["linked"] = {}
        for role, key in [
            ("run_frame", "ordinary_run_frame"),
            ("main", "ordinary_compiler_launcher"),
            ("project_helper", "ordinary_project_helper"),
            ("validator", "ordinary_frame_validator"),
            ("render_reserved", "ordinary_reserved_renderer"),
        ]:
            proof = b[key][rows[role]["implementation"]]
            assert proof["status"] == "CHECKED_LINKED_RUST"
            result["linked"][role] = catalog.fingerprint(proof)
            if role in ("run_frame", "main"):
                calls = proof["subject"]["calls"][:4]
                assert len(calls) == 4 and all(
                    call["binding"]["provider_inputs_hash"] == INPUTS[True] for call in calls
                )
        cc.process_controls(b["artifact"], work)
    catalog.refuse(c, p, expected_version_hash=ORIGINAL[n])
    return result


def replay(server, work, store, versions):
    paths = {
        n: io.clean_git_package(
            work / n,
            dict(package_name=n, package_path=GROUP / n if n in (FRAME, COMPILER) else source(n, True)),
        )
        for n in versions
    }
    with cc.session(server, work / "state", store, request_timeout=1800) as c:
        pubs = {n: restore(c, path, versions) for n, path in paths.items()}
        assert len(c.call("inspect_spg", {})["packages"]) == 7
        selected = base.inventory(c, {n: paths[n] for n in COMBINED})
        assert selected == json.loads(base.RECEIPT.read_bytes())["combined"]["packages"]
        return {n: build(c, work, pubs[n], versions, paths[n]) for n in (FRAME, COMPILER)}


def original(server, work):
    """Observe the maintained preimages, then reject the new rows on the old graph."""
    with cc.session(server, work / "state", "file", request_timeout=1800) as c:
        for n in ("builtin", "syscalls", "stdlib"):
            restore(c, source(n, False), ORIGINAL)
        before = c.call("inspect_spg", {})["packages"]
        for n in (FRAME, COMPILER):
            failed = c.call("import_package", dict(path=str(GROUP / n)), succeeds=False)
            assert (failed["code"], failed["message"]) == ("ValidationFailed", base.REFUSALS[n]), failed
            assert c.call("inspect_spg", {})["packages"] == before
        for n in (FRAME, COMPILER):
            restore(c, TIPS[n], ORIGINAL)
        return {n: package_tables(c, n) for n in (FRAME, COMPILER)}


def regenerate(server, work, expected):
    rows = original(server, work / "original")
    for n, t in rows.items():
        with cc.session(server, work / n, "sqlite", request_timeout=1800) as c:
            for dep in ("builtin", "syscalls", "stdlib"):
                restore(c, source(dep, True), COMBINED)
            pub, pins = author(c, n, t)
            assert pub["version_hash"] == expected[n]["version"]
            assert pub["imports"] == expected[n]["imports"]
            assert catalog.semantics(Path(pub["package_path"])) == expected[n]["semantic_files"]
            assert pins == {
                INPUTS[False]: INPUTS[True],
                **{r["previous"]: r["implementation"] for r in expected[n]["changes"].values()},
            }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("--author", action="store_true")
    args = parser.parse_args()
    base.check_inputs()
    expected = json.loads(RECEIPT.read_bytes())
    versions = {**COMBINED, **{n: expected[n]["version"] for n in (FRAME, COMPILER)}}
    server = args.server.resolve()
    work = args.work.resolve()
    work.mkdir(parents=True, exist_ok=False)
    if args.author:
        regenerate(server, work / "author", expected)
    with ThreadPoolExecutor(2) as pool:
        file, sqlite = pool.map(
            lambda store: replay(server, work / store, store, versions), ("file", "sqlite")
        )
    assert file == sqlite == expected
    print("File and SQLite agree", catalog.fingerprint(file))


if __name__ == "__main__":
    main()
