"""Author the compatible descriptor bootstrap imports and check both exact Linux graphs."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from copy import deepcopy
import json
from pathlib import Path

import check_linux_descriptors as combined
from active_size_closure import io, catalog
from check_linux_numeric_entries import STD as APPLICATION
import check_linux_descriptor_transfer as transfer
import current_compiler_catalog_e2e as cc
import current_framing_catalog_e2e as framing
import current_stdio_catalog_e2e as streams
from bootstrap_current_unified_boundary_e2e import archived_function_rows, check_source_identities
from unified_first_block_e2e import package_tables

GROUP = combined.PROFILES / "linux-descriptor-bootstrap"
BASE = combined.BASE
STDIO = streams.stdio.OWNER
FRAME = framing.FRAMING
COMPILER = cc.COMPILER
STOCK = json.loads(cc.FIXTURE.read_bytes())
ORIGINAL = {**framing.VERSIONS, STDIO: streams.VERSION, COMPILER: STOCK["version"]}
COMBINED = {**combined.VERSIONS, "stdlib": framing.OPEN_STDLIB, STDIO: streams.VERSION}
PINS = {
    "builtin": (),
    "syscalls": ("builtin",),
    "libc": ("builtin", "syscalls"),
    "stdlib": ("builtin", "syscalls"),
    STDIO: ("stdlib",),
    FRAME: ("stdlib",),
    COMPILER: ("stdlib",),
}
TIPS = {STDIO: streams.CURRENT, FRAME: framing.CURRENT, COMPILER: cc.CURRENT}
INPUTS = {
    False: cc.recipe.OPEN_INPUTS,
    True: "4f059fa0b74ea4fc10211b95da9c1c2dd1026bfc79e1f9d1e96f7bb703224477",
}
REFUSALS = {
    STDIO: "call obligations disagree with the resolved source",
    FRAME: "incorrect File buffer selection",
    COMPILER: "ordinary frame selected different I/O requirement",
}
RECEIPT = combined.RECEIPT.with_name("implementation-080-descriptor-bootstrap.json")


def imports(name, versions):
    return {p + ":native_package": versions[p] for p in PINS[name]}


def source(name, new):
    if new:
        if name in ("syscalls", "libc"):
            return combined.GROUP / name
        if name in ("stdlib", STDIO):
            return GROUP / name
    return TIPS.get(name, BASE / name)


def restore(c, path, versions):
    n = path.name
    p = c.call("import_package", dict(path=str(path)))
    assert (p["package_name"], p["version_hash"], p["imports"]) == (n, versions[n], imports(n, versions))
    print("restored", n, versions[n], flush=True)
    return p


def checked_build(c, p, versions, level=0, *, archive=None):
    n = p["package_name"]
    b = io.build(c, p, level == 3)
    inputs = b["build_inputs"]
    edges = inputs["resolved_dependencies"]
    expected = {(n, "stdlib"), ("stdlib", "syscalls"), ("syscalls", "builtin")}
    # Build receipts trim package edges that no selected implementation reaches.
    trap = json.loads(combined.RECEIPT.read_bytes())["builtin"]["selected"]["builtin.trap"]["implementation"]
    if any(r["impl_hash"] == trap for r in inputs["bindings"]):
        expected.add(("stdlib", "builtin"))
    assert len(edges) == len(expected) and {(e["importer"], e["library"]) for e in edges} == expected, edges
    for e in edges:
        k = e["library"]
        assert e["version_hash"] == versions[k] and e["imports"] == imports(k, versions)
    tables = package_tables(c, n)
    check_source_identities(tables, inputs, archived_function_rows(archive or TIPS[n]))
    assert {r["impl_hash"] for r in inputs["bindings"] if r["package_name"] == n} == tables[
        "functions"
    ].keys()
    assert {r["package_name"] for r in inputs["bindings"]} == {n, "builtin", "stdlib", "syscalls"}
    print(
        "built",
        n,
        level,
        len(inputs["bindings"]),
        b["verification_status"],
        inputs["generated_source_sha256"],
        flush=True,
    )
    return b, tables


def stock(server, work, store):
    versions = ORIGINAL
    with cc.session(server, work / "state", store, request_timeout=1800) as c:
        paths = {
            n: io.clean_git_package(work / n, dict(package_name=n, package_path=source(n, False)))
            for n in versions
        }
        pubs = {n: restore(c, paths[n], versions) for n in versions}
        b, t = checked_build(c, pubs[FRAME], versions)
        inp = b["build_inputs"]
        assert inp["generated_source_sha256"] == framing.FIXTURE["generated_source_sha256"]
        assert b["verification_status"] == framing.FIXTURE["build_verification"]
        framing.inspect(c, inp)
        buffers = {
            k
            for k, r in t["functions"].items()
            if r["semanticBody"]["body"].get("provider_inputs") == INPUTS[False]
        }
        assert buffers == {framing.PINS["1fad"], framing.PINS["0f72"]}
        framing.check_framing(b["artifact"], [paths[FRAME] / "functions.dump"])
        print("framing passed", flush=True)
        compiler, t = checked_build(c, pubs[COMPILER], versions)
        inputs = compiler["build_inputs"]
        entry = compiler["bootstrap_package_entry"]
        cc.check_members(t, archived_function_rows(paths[COMPILER]), entry["members"])
        cc.check_link_selection(
            inputs,
            entry["bundle"],
            {n: package_tables(c, n) for n in ("builtin", "syscalls", "stdlib", COMPILER)},
        )
        rows = cc.projection(t, entry["members"])
        assert rows == STOCK["rows"]
        assert inputs["generated_source_sha256"] == entry["rust_sha256"] == STOCK["seed"]
        main = rows["main"]["implementation"]
        frame = rows["run_frame"]["implementation"]
        assert t["functions"][frame]["semanticBody"]["body"]["stdlib"] == dict(
            version_hash=framing.OPEN_STDLIB, provider_inputs_hash=INPUTS[False]
        )
        assert (
            t["functions"][main]["semanticBody"]["body"]["local_calls"][0]["reference"]["impl_hash"] == frame
        )
        proof = compiler["ordinary_compiler_launcher"][main]
        assert proof["status"] == "CHECKED_LINKED_RUST"
        receipt = cc.digest(json.dumps(proof, sort_keys=True).encode())
        assert receipt == STOCK["launcher"]
        print("launcher", receipt, flush=True)
        assert compiler["verification_status"] == STOCK["status"]
        cc.process_controls(compiler["artifact"], work)
        return dict(framing=catalog.fingerprint(inp), compiler=catalog.fingerprint(inputs), launcher=receipt)


def dependency_proof(c):
    report = combined.verify(c, combined.workspace(c, "stdlib"))["report"]["report"]
    assert report["status"] == "PARTIALLY_VERIFIED"
    assert len(report["primitive_boundaries"]) == 2 and all(
        r["status"] == "ASSUMED" for r in report["primitive_boundaries"]
    )
    assert len(report["syscall_checks"]) == 2 and all(
        r["status"] == "PROVED_UNDER_ASSUMPTION" for r in report["syscall_checks"]
    )
    for role in ("acquisition", "open", "read", "write", "write_all", "seek", "close"):
        assert report[f"file_{role}_native_source"] == "CHECKED_CONDITIONAL"
    return transfer.check_transfers(report, syscalls=COMBINED["syscalls"], stdlib=COMBINED["stdlib"])


def author(server, work):
    # Publish the changed transitive input even though the stdlib public version is unchanged.
    with cc.session(server, work / "provider", "sqlite", request_timeout=1800) as c:
        for n in ("builtin", "syscalls", "stdlib"):
            restore(c, BASE / n, ORIGINAL)
        new = io.publish(c, combined.extend_syscalls(c))
        assert new["version_hash"] == COMBINED["syscalls"]
        ws = io.apply(
            c,
            combined.workspace(c, "stdlib"),
            "combined",
            [dict(op="put_import", type="native_package", library="syscalls", version=new["version_hash"])],
        )
        combined.verify(c, ws)
        std = io.publish(c, ws)
        assert std["version_hash"] == COMBINED["stdlib"] and std["imports"] == imports("stdlib", COMBINED)
        assert catalog.semantics(Path(std["package_path"])) == catalog.semantics(GROUP / "stdlib")
    with cc.session(server, work / "forward", "file", request_timeout=1800) as c:
        for n in ("builtin", "syscalls", "libc"):
            restore(c, source(n, True), COMBINED)
        std = restore(c, GROUP / "stdlib", COMBINED)
        std["build_inputs"] = {"O0": io.build(c, std, False)["build_inputs"]}
        stdio = streams.stdio
        pub, proof = stdio.author_forwards(c, std, package_tables(c, "stdlib"), stdio.archive_sources())
        assert pub["version_hash"] == streams.VERSION and pub["imports"] == imports(STDIO, COMBINED)
        assert catalog.semantics(Path(pub["package_path"])) == catalog.semantics(GROUP / STDIO)
        return proof


def inventory(c, paths):
    upstream = json.loads(combined.RECEIPT.read_bytes())
    result = {}
    for n, path in paths.items():
        t = package_tables(c, n)
        rows = t["verification_obligations"]
        result[n] = dict(
            version=COMBINED[n],
            imports=imports(n, COMBINED),
            functions=len(t["functions"]),
            bindings=len(t["bindings"]),
            calls=sum(r["kind"] == "call_compatibility" for r in rows.values()),
            obligations=catalog.fingerprint(rows),
            semantic_files=catalog.semantics(path),
            runs=catalog.fingerprint(combined.runs(t)),
        )
        if n in upstream:
            for key in ["semantic_files", "obligations", "runs"]:
                assert result[n][key] == upstream[n][key], (n, key)
        else:
            old = {
                k: v
                for k, v in io.archive_files(source(n, False)).items()
                if k not in ("README.md", ".gitattributes")
            }
            new = io.archive_files(path)
            assert old.keys() == new.keys()
            changed = {k for k in old if old[k] != new[k]}
            fields = ["verification_obligations", "verification_runs"]
            if n == "stdlib":
                fields.append("imports")
            assert changed == {k + suffix for k in fields for suffix in [".dump", ".index.pb"]}, changed
    return result


def controls(c, p, inputs):
    catalog.refuse(c, p, expected_imports={"stdlib:native_package": APPLICATION})
    stale = deepcopy(inputs)
    for edge in stale["resolved_dependencies"]:
        if edge["library"] == "syscalls":
            edge["version_hash"] = framing.OPEN_SYSCALLS
        if edge["library"] == "stdlib":
            edge["imports"] = imports("stdlib", ORIGINAL)
    catalog.refuse(c, p, expected_build_inputs=stale)
    wrong = deepcopy(inputs)
    owners = [b for b in wrong["bindings"] if b["package_name"] == STDIO]
    owners[0]["impl_hash"] = owners[1]["impl_hash"]
    catalog.refuse(c, p, expected_build_inputs=wrong)


def replay(server, work, store):
    paths = {
        n: io.clean_git_package(work / n, dict(package_name=n, package_path=source(n, True)))
        for n in COMBINED
    }
    state = work / "state"
    with cc.session(server, state, store, request_timeout=1800) as c:
        for n, path in paths.items():
            if n == STDIO:
                before = c.call("inspect_spg", {})["packages"]
                for name in TIPS:
                    error = c.call("import_package", dict(path=str(TIPS[name])), succeeds=False)
                    print(store, name, error, flush=True)
                    assert (error["code"], error["message"]) == ("ValidationFailed", REFUSALS[name])
                    assert c.call("inspect_spg", {})["packages"] == before
            pub = restore(c, path, COMBINED)
            if n == STDIO:
                p = pub
        result = dict(packages=inventory(c, paths), descriptors=dependency_proof(c))
        proof = combined.verify(c, combined.workspace(c, STDIO))
        report = proof["report"]["report"]
        old = json.loads(streams.RECEIPT.read_bytes())
        pins = {n: r["implementation"] for n, r in old.items()}
        checks = proof["dependency_upgrade"]["checks"]
        assert len(checks) == 36
        for row in checks:
            slot = row["package_slot"]
            assert slot in PINS[row["caller_package"]] and row["status"] == "VERIFIED"
            assert row["candidate_version"] == COMBINED[slot] and row["candidate_imports"] == imports(
                slot, COMBINED
            )
        result["upgrade"] = catalog.fingerprint(checks)
        result["forwards"] = {}
        for role, pin in pins.items():
            item = report["bootstrap_" + role][pin]
            edge = item["native"]["caller_edge"]
            assert report["bootstrap_" + role + "_native_source"] == "CHECKED_CONDITIONAL"
            assert edge["binding"]["provider_inputs_hash"] == INPUTS[True]
            assert edge["callee_impl_hash"] == old[role]["provider"]
            (check,) = [r for r in checks if r["caller_impl_hash"] == pin]
            key = {"read": "read_query_hash", "write_all": "write_query_hash"}.get(
                role, "ownership_query_hash"
            )
            query = item["borrowed_transfer" if role in ("read", "write_all") else "ownership"]["query_hash"]
            assert check["implementation_proof"][key] == query != old[role][key]
            assembly = item["native"]["query_hash"]
            assert assembly != old[role]["assembly_query_hash"]
            result["forwards"][role] = dict(old[role], **{key: query, "assembly_query_hash": assembly})
            result.setdefault("evidence", {})[role] = catalog.fingerprint(item)
        for level in (0, 3):
            b, t = checked_build(c, p, COMBINED, level)
            inputs = b["build_inputs"]
            assert b["verification_status"] == "unchecked"
            assert len(inputs["bindings"]) == 14 and len(inputs["resolved_dependencies"]) == 3
            assert (
                inputs["generated_source_sha256"]
                == "b5839f792eb98b0abc75d07e1966813205ead778bc509613f404ab1ccd367914"
            )
            result["O" + str(level)] = catalog.fingerprint(inputs)
            if not level:
                retained = inputs
                controls(c, p, inputs)
                result["bindings"] = inputs["bindings"]
            stdio = streams.stdio
            for role in ("stdin", "stdout"):
                stdio.observe(work, level, b, role, pins[role])
            stdio.observe_read(work, level, b, pins["read"], pins["stdin"])
            stdio.observe_write_all(work, level, b, pins["write_all"], pins["stdin"], pins["stdout"])
            streams.check_host(work, b, t, old, level)
    with combined.frames.graph_session(server, state, store) as c:
        assert io.build(c, p, False, retained)["build_inputs"] == retained
    return result


def check_inputs():
    for active, versions in [(False, ORIGINAL), (True, COMBINED)]:
        assert (
            catalog.fingerprint(
                ["llmlang-dependent-provider-inputs/v1", versions["stdlib"], imports("stdlib", versions)]
            )
            == INPUTS[active]
        )
    assert ORIGINAL["stdlib"] == COMBINED["stdlib"] != APPLICATION and INPUTS[False] != INPUTS[True]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("work", type=Path)
    args = parser.parse_args()
    server = args.server.resolve()
    work = args.work.resolve()
    work.mkdir(parents=True, exist_ok=False)
    check_inputs()
    expected = json.loads(RECEIPT.read_bytes())
    assert author(server, work / "author") == expected["combined"]["forwards"]
    for label, run in [("combined", replay), ("original", stock)]:
        with ThreadPoolExecutor(2) as pool:
            file, sqlite = pool.map(
                lambda store: run(server, work / label / store, store), ("file", "sqlite")
            )
        assert file == sqlite == expected[label], label
        print("File and SQLite agree", label, catalog.fingerprint(file))


if __name__ == "__main__":
    main()
