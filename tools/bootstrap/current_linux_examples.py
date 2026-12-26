"""Publish the shared Linux example selection, then replay its clean Git checkout."""

import argparse
from pathlib import Path
import json
import shutil
import sys

import regenerate_linux_io as io
import check_linux_raw_write as raw
import check_linux_numeric_entries as numeric
import check_linux_byte_output as byte
import check_linux_arithmetic as arithmetic
import check_linux_iterators as iterators
import check_linux_echo as echo
import check_stdlib_search_selection as search
from check_linux_result import PORTABLE, IMPLEMENTATION
from check_linux_checked_integer import KINDS
from bootstrap_current_dependency_e2e import (
    HELLO,
    author_hello,
    process_rule,
    check_process_rules,
    restore,
    check_hello,
)
from bootstrap_current_unified_regenerate import OPEN_STDLIB
from bootstrap_stock_launcher_process_e2e import session
from unified_first_block_e2e import archived, stock_body, current_spelling, package_tables
from unified_cycle_e2e import verify
from bootstrap_current_unified_boundary_e2e import archived_function_rows, check_source_identities

sys.path.insert(0, str(io.ROOT / "tools"))
from bootstrap.native_example_cases import observe_cases, read_cases

DRAFT = io.ROOT / "draft"
BASE = DRAFT / "packages/profiles/linux-framing"
PROVIDERS = DRAFT / "packages/profiles/linux-examples"
PROGRAMS = DRAFT / "examples/profiles/linux-x86_64"


def restore_base(c):
    for name, version in {**raw.BASE, "stdlib": OPEN_STDLIB}.items():
        pub = c.call("import_package", dict(path=str(BASE / name)))
        assert pub["version_hash"] == version
        print("restored", name, version, flush=True)


def extend(c):
    """Apply all 18 additions to the 25-row selection in one revision."""
    current = package_tables(c, "stdlib")
    assert len(current["functions"]) == 25
    workspace = c.call("open_workspace", dict(package_name="stdlib"))
    ops = []
    expected = {}

    def add(name, signature, body, rules, contract=None, *, linux=False):
        key = "rule_" + name
        ops.append(dict(io.PLAIN, id=key, rules=rules))
        if contract:
            expected[key] = contract
        fn, api, bind = (io.linux_function if linux else io.public_function)("stdlib", name, signature, body)
        fn["provided_contract"] = api["public_contract"] = io.local(key)
        ops.append(fn)
        if name in PORTABLE:
            (old,) = (r for r in current["interfaces"].values() if r["name"] == api["name"])
            assert old["publicContractHash"] == contract
            bind["interface"] = old["interfaceHash"]
            expected[name] = PORTABLE[name][1]
        else:
            ops.append(api)
        ops.append(bind)

    selections = {
        **arithmetic.GROUPS["stdlib"][1],
        "ok": "0f467c51513bf4048e65f9486d336700bf5cf49ad382b6788d6c016a55cbbff1",
        **{k: v[0] for k, v in PORTABLE.items()},
    }
    for name in ("checked_add", "checked_mul", "checked_sub", "is_empty"):
        (api,) = (a for a in archived("interfaces") if a["name"] == "stdlib." + name)
        (binding,) = (b for b in archived("bindings") if b["interfaceHash"] == api["interfaceHash"])
        selections[name] = binding["implHash"]
    for name, pin in selections.items():
        signature, body, contract = stock_body(pin)
        if name == "is_ascii_digit":
            assert body == "{ value >= 48u8 && value <= 57u8 }"
            body = "{ if value >= 48u8 { return value <= 57u8; } return false; }"
        rules = []
        for rule in archived("contract_rules"):
            if rule["contractHash"] == contract:
                op = {"kind": rule["kind"]}
                if "predicate" in rule:
                    op["predicate"] = rule["predicate"]["expression"]
                if "errorLabel" in rule:
                    op["error_label"] = rule["errorLabel"]
                rules.append(op)
        add(name, current_spelling(signature), current_spelling(body), rules, contract)
    role, sig, predicate, key, _ = byte.OPS["stdlib"]
    add(role, sig, byte.SOURCE[key]["canonicalBody"], [dict(kind="ensures", predicate=predicate)], linux=True)
    for name in iterators.NAMES:
        sig, body, predicate = iterators.provider(name)
        add(name, sig, body, [dict(kind="ensures", predicate=predicate)])
    ws = io.apply(c, workspace, "example-providers", ops)
    print("applied", len(ops), flush=True)
    assert all(ws["identities"][k] == v for k, v in expected.items())
    report = verify(c, ws)["report"]["report"]
    assert ws["identities"]["ok"] == IMPLEMENTATION
    check_stdlib(report)
    for role in (*iterators.NAMES, "join", *PORTABLE, "checked_add", "checked_mul", "checked_sub"):
        family = "generic_arithmetic_checks" if role.startswith("checked_") else "sequence_checks"
        rows = [r for r in report[family] if r["implementation_hash"] == ws["identities"][role]]
        assert sorted((r["kind"], r["status"]) for r in rows) == [
            ("body_conformance", "VERIFIED"),
            ("public_refinement", "VERIFIED"),
        ], role
    pub = io.publish(c, ws)
    assert pub["version_hash"] == numeric.STD
    return pub


VERSIONS = {
    **raw.BASE,
    "stdlib": search.VERSION,
    **{k: arithmetic.GROUPS[k][2] for k in numeric.ENTRIES},
    raw.NAME: "22cfe17d1111b2041888d78d5cf8d48344d0ed85889a2b00ebe37c43b52496cc",
    HELLO: "6b9f2b950f94fc38a9b570094b34597e6576ea654fcddd47f37d586e86a685dc",
    echo.NAME: "1bb6826585e3dce78a42b49d2ba9d5bbabc618916cdedce6709c85fa79ebf2c0",
    **{row[0]: numeric.PUBLISHED[k] for k, row in numeric.ENTRIES.items()},
}
DIRECT = {
    "builtin": (),
    "syscalls": ("builtin",),
    "stdlib": ("builtin", "syscalls"),
    **{k: () for k in numeric.ENTRIES},
    raw.NAME: ("syscalls",),
    HELLO: ("stdlib",),
    echo.NAME: ("stdlib",),
    **{row[0]: ("stdlib", k) for k, row in numeric.ENTRIES.items()},
}


def selected(name):
    return dict(
        package_name=name,
        version_hash=VERSIONS[name],
        imports={dep + ":native_package": VERSIONS[dep] for dep in DIRECT[name]},
    )


def validate(name, pub):
    for k, v in selected(name).items():
        assert pub[k] == v, (name, k, pub[k], v)
    print(name, pub["version_hash"], pub.get("build_inputs", {}).get("optimize", "published"), flush=True)


CONSUMERS = (HELLO, echo.NAME, *(row[0] for row in numeric.ENTRIES.values()))
SLOT = "stdlib:native_package"


def upgrade(c, work):
    """Re-pin just the four existing direct importers, retaining their source and contracts."""
    before = {}
    for name in CONSUMERS:
        old = selected(name)
        old["imports"][SLOT] = numeric.STD
        table = package_tables(c, name)
        proof = check_entry(c, name, table, numeric.STD)
        inputs = io.build(c, old, False)["build_inputs"]
        before[name] = table, proof, inputs
    std = search.stage(c)
    validate("stdlib", std)
    publications = [std]
    for name in CONSUMERS:
        table, prior, inputs = before[name]
        ws = c.call("open_workspace", dict(package_name=name))
        op = dict(op="put_import", type="native_package", library="stdlib", version=search.VERSION)
        wrong = io.apply(c, ws, "wrong-import", [dict(op, version=numeric.STD)], succeeds=False)
        assert wrong["code"] == "MissingDependency", wrong
        ws = io.apply(c, ws, "search-import", [op])
        proof = check_entry(c, name, table, search.VERSION, ws)
        assert proof["stdlib"]["imports"] == prior["stdlib"]["imports"] == std["imports"]
        assert proof["query_hash"] != prior["query_hash"]
        assert proof["native"]["query_hash"] != prior["native"]["query_hash"]
        assert proof["native"]["rust_source"] == prior["native"]["rust_source"]

        def check_provider(old, new):
            assert old["implementation"] == new["implementation"]
            assert old["binding"]["interface"]["version_hash"] == numeric.STD
            assert new["binding"]["interface"]["version_hash"] == search.VERSION
            for provider, version in [(old, numeric.STD), (new, search.VERSION)]:
                digest = search.active.catalog.identity(
                    ["llmlang-dependent-provider-inputs/v1", version, std["imports"]]
                )
                assert provider["binding"]["provider_inputs_hash"] == digest.removeprefix("sha256:")

        for role in ("stdout", "write_all"):
            check_provider(prior[role], proof[role])
        if name == echo.NAME:
            check_provider(prior["join"], proof["join"])
            assert proof["reservation"]["query_hash"] != prior["reservation"]["query_hash"]
            assert proof["reservation"]["context"]["stdlib"] == search.VERSION
        if name in (row[0] for row in numeric.ENTRIES.values()):
            for role, row in prior["numeric"]["providers"].items():
                current = proof["numeric"]["providers"][role]
                if role.startswith("stdlib."):
                    check_provider(row, current)
                else:
                    assert current == row
        pub = c.call("commit_workspace", dict(io.scope(ws), run_process_cases=True))
        validate(name, pub)
        fresh = package_tables(c, name)
        for key in (
            "functions",
            "function_signatures",
            "interfaces",
            "bindings",
            "contracts",
            "contract_rules",
        ):
            assert fresh[key] == table[key], (name, key)
        search.active.catalog.refuse(c, pub, expected_build_inputs=inputs)
        after = io.build(c, pub, False)["build_inputs"]
        assert inputs.keys() == after.keys()
        assert {key for key in inputs if inputs[key] != after[key]} == {
            "imports",
            "resolved_dependencies",
            "capability_graph_digest",
        }
        (work / (name + ".json")).write_text(
            json.dumps(
                dict(before=prior, after=proof, old_inputs=inputs, new_inputs=after), sort_keys=True, indent=2
            )
            + "\n"
        )
        publications.append(pub)
    return publications


def generate(server, work, backend="file"):
    def save(pub):
        name = pub["package_name"]
        validate(name, pub)
        shutil.copytree(pub["package_path"], work / "generated" / name)

    with session(server, work / "author", backend) as c:
        restore_base(c)
        std = extend(c)
        for k in numeric.ENTRIES:
            save(arithmetic.author(c, k))
        save(raw.author(c))
        author_hello(c, std)
        echo.echo(c, std)
        for k in numeric.ENTRIES:
            numeric.author(c, k)
        for pub in upgrade(c, work):
            save(pub)


def semantic_files(path):
    # The two verification_runs files capture the individual authoring run.
    files = io.archive_files(path)
    for name in io.HISTORY_FILES:
        files.pop(name)
    return files


def refresh_consumers(server, work, backend, graph):
    """Reissue caller evidence against the active providers without importing stale callers."""
    providers = {name: pub for name, pub in graph.items() if name not in CONSUMERS}
    with session(server, work / "author", backend) as c:
        restore(c, providers)
        std = providers["stdlib"]
        assert len(package_tables(c, "stdlib")["functions"]) == 44
        publications = [author_hello(c, std)[0], echo.echo(c, std)]
        publications.extend(numeric.author(c, k, stdlib=std["version_hash"]) for k in numeric.ENTRIES)
        assert tuple(pub["package_name"] for pub in publications) == CONSUMERS
        for pub in publications:
            name = pub["package_name"]
            validate(name, pub)
            original = io.archive_files(graph[name]["package_path"])
            fresh = io.archive_files(Path(pub["package_path"]))
            assert original.keys() == fresh.keys(), name
            changed = {key for key in original if original[key] != fresh[key]}
            assert changed <= io.HISTORY_FILES | {
                "verification_obligations.dump", "verification_obligations.index.pb"
            }, (name, changed)
            output = work / "generated" / name
            shutil.copytree(pub["package_path"], output)
            graph[name] = dict(selected(name), package_path=io.clean_git_package(
                work / "refreshed" / name, dict(pub, package_path=output)
            ))
            assert io.archive_files(graph[name]["package_path"]) == fresh


def graph_from_checkout(work, regenerate):
    graph = {}
    for name in VERSIONS:
        root = BASE if name in raw.BASE else PROGRAMS if name[0].isdigit() else PROVIDERS
        path = root / name
        if regenerate and name not in raw.BASE:
            generated = work / "generated" / name
            assert semantic_files(generated) == semantic_files(path), name
        publication = dict(selected(name), package_path=path)
        clone = io.clean_git_package(work / "git" / name, publication)
        assert io.archive_files(clone) == io.archive_files(path)
        graph[name] = dict(publication, package_path=clone)
    return graph


def check_build(name, built, tables):
    assert built["verification_status"] == "unchecked"
    validate(name, built)
    inputs = built["build_inputs"]
    reached = {}

    def visit(owner):
        # The stdlib library build includes its direct builtin edge. These
        # entries only reach builtin via syscalls. The stdlib receipt still
        # carries both declared imports and is checked in full below.
        deps = ("syscalls",) if owner == "stdlib" and name != owner else DIRECT[owner]
        for dep in deps:
            reached[owner, dep] = (VERSIONS[dep], selected(dep)["imports"])
            visit(dep)

    visit(name)
    edges = inputs["resolved_dependencies"]
    assert len(edges) == len(reached)
    assert {(e["importer"], e["library"]): (e["version_hash"], e["imports"]) for e in edges} == reached
    rows = inputs["bindings"]
    if name[0].isdigit():
        assert (
            len(rows)
            == {HELLO: 8, echo.NAME: 9, raw.NAME: 3, "0010-balance-transfer": 20, "0003-calculator": 29}[name]
        )
    assert {r["package_name"] for r in rows} == {name} | {dep for _, dep in reached}
    assert len(rows) == len({(r["package_name"], r["interface_hash"]) for r in rows})
    for r in rows:
        t = tables[r["package_name"]]

        def matches(row):
            return row["arch"] in ("", "x86_64") and row["os"] in ("", "linux")

        candidates = [
            b
            for b in t["bindings"].values()
            if b["interfaceHash"] == r["interface_hash"]
            and matches(b)
            and matches(t["functions"][b["implHash"]])
        ]

        def rank(b):
            return bool(b["arch"]) + bool(b["os"])

        best = max(map(rank, candidates))
        (winner,) = (b for b in candidates if rank(b) == best)
        assert winner["implHash"] == r["impl_hash"]


def check_stdlib(report):
    assert report["status"] == "PARTIALLY_VERIFIED"
    assert len(report["generic_arithmetic_checks"]) == 6
    for check in report["generic_arithmetic_checks"]:
        assert check["status"] == "VERIFIED"
        assert [
            r["integer_type"].lower() for r in check["specializations"] if r["status"] == "VERIFIED"
        ] == list(KINDS)
    assert report["file_write_all_native_source"] == "CHECKED_CONDITIONAL"


def report_unselected(tables):
    """Compare role names only. A name match cannot establish compatibility."""
    available = {
        t["interfaces"][b["interfaceHash"]]["name"] for t in tables.values() for b in t["bindings"].values()
    }
    names = {}
    for pkg in ("builtin", "syscalls", "stdlib", "libc", "linux_net"):
        root = DRAFT / "packages" / pkg
        interfaces = {
            r["interfaceHash"]: r["name"] for r in json.loads((root / "interfaces.json").read_bytes())
        }
        for row in json.loads((root / "bindings.json").read_bytes()):
            role = interfaces[row["interfaceHash"]]
            names[row["implHash"]] = role if "." in role else pkg + "." + role
    for path in sorted((DRAFT / "examples").glob("000[4-8]-*")):
        calls = json.loads((path / "verification_obligations.json").read_bytes())
        required = {names[row["calleeImplHash"]] for row in calls if row["kind"] == "call_compatibility"}
        print(path.name, "absent roles", sorted(required - available), flush=True)


def check_entry(c, name, t, version=search.VERSION, ws=None):
    ws = ws or c.call("open_workspace", dict(package_name=name))
    (main,) = t["functions"]
    if name == raw.NAME:
        proof = verify(c, ws)["report"]["report"]["literal_write_loop"][main]
        assert proof["provider"]["ordinary_implementation_hash"] == raw.WRITER
    else:
        rules = json.loads((DRAFT / "examples" / name / "contract_rules.json").read_bytes())
        expected = {r["ruleHash"]: process_rule(r)["predicate"] for r in rules if r["kind"] == "process_case"}
        result = c.call("verify_workspace", dict(io.scope(ws), run_process_cases=True))["report"]
        check_process_rules(result, expected)
        proof = result["report"]["stdio_entry"][main]
        assert proof["stdlib"]["version_hash"] == version
    assert proof["status"] == "CHECKED_CONDITIONAL"
    return proof


def repin_core(c, graph):
    """Exercise a real same-size selection in this disposable replay store."""
    before = {}
    for pkg, (name, _, _) in numeric.ENTRIES.items():
        table = package_tables(c, name)
        before[name] = (table, check_entry(c, name, table), io.build(c, graph[name], False)["build_inputs"])
    std = graph["stdlib"]
    pins = dict(version_hash=std["version_hash"], imports=std["imports"])
    core = c.call(
        "import_package", dict(path=str(search.BASE / search.CORE / "stdlib"), expected_current=pins)
    )
    assert core["version_hash"] == search.CORE_VERSION and core["imports"] == pins["imports"]
    for name in CONSUMERS:
        if name == HELLO:
            continue
        ws = c.call("open_workspace", dict(package_name=name))
        op = dict(op="put_import", type="native_package", library="stdlib", version=search.CORE_VERSION)
        unavailable = c.call("inspect_spg", dict(package_name=name, table="imports"), succeeds=False)
        assert unavailable["code"] == "MissingDependency" and search.VERSION in unavailable["message"]
        stale = io.apply(c, ws, "stale", [dict(op, version=search.VERSION)], succeeds=False)
        assert stale["code"] == "MissingDependency"
        if name == echo.NAME:
            error = io.apply(c, ws, "different-join", [op], succeeds=False)
            assert error["code"] == "ValidationFailed", error
            assert error["message"].startswith("package call membership rejected for interface stdlib.join"), error
            assert c.call("inspect_workspace", {"workspace_id": ws["workspace_id"]})["revision"] == ws["revision"]
            continue
        table, prior, inputs = before[name]
        ws = io.apply(c, ws, "different-join", [op])
        proof = check_entry(c, name, table, search.CORE_VERSION, ws)
        assert proof["query_hash"] != prior["query_hash"]
        assert proof["native"]["query_hash"] != prior["native"]["query_hash"]
        assert proof["native"]["rust_source"] == prior["native"]["rust_source"]
        expected = search.active.catalog.identity(
            ["llmlang-dependent-provider-inputs/v1", search.CORE_VERSION, core["imports"]]
        ).removeprefix("sha256:")
        for role, row in proof["numeric"]["providers"].items():
            old = prior["numeric"]["providers"][role]
            if role.startswith("stdlib."):
                assert row["implementation"] == old["implementation"]
                assert row["binding"]["provider_inputs_hash"] == expected
            else:
                assert row == old
        for role in ("stdout", "write_all"):
            assert proof[role]["binding"]["provider_inputs_hash"] == expected
        pub = c.call("commit_workspace", dict(io.scope(ws), run_process_cases=True))
        assert pub["version_hash"] == graph[name]["version_hash"]
        assert pub["imports"] == graph[name]["imports"] | {SLOT: search.CORE_VERSION}
        after = package_tables(c, name)
        for field in ("functions", "bindings", "contracts", "contract_rules", "interfaces", "function_signatures"):
            assert after[field] == table[field]
        search.active.catalog.refuse(c, pub, expected_build_inputs=inputs)
        built = io.build(c, pub, False)
        assert built["verification_status"] == "unchecked"
        assert {k for k, v in inputs.items() if v != built["build_inputs"][k]} == {
            "imports", "resolved_dependencies", "capability_graph_digest"}
        print("repinned", name, proof["query_hash"], flush=True)
    return core


def negative_selection(server, work, backend, graph):
    # Provider replacement intentionally invalidates pre-existing application
    # pins. Keep this counterexample separate from the usable restored store.
    from tempfile import TemporaryDirectory

    with TemporaryDirectory(dir=work) as directory:
        with session(server, Path(directory) / "state", backend) as c:
            restore(c, {k: v for k, v in graph.items() if k not in (HELLO, raw.NAME)})
            repin_core(c, graph)


def replay(server, work, backend, graph, previous=None):
    evidence = {}
    with session(server, work / backend, backend) as c:
        restore(c, graph)
        print("restored", backend, flush=True)
        tables = {name: package_tables(c, name) for name in graph}
        report_unselected(tables)
        for name, pub in graph.items():
            if name == "stdlib" or name in numeric.ENTRIES:
                ws = c.call("open_workspace", dict(package_name=name))
                report = verify(c, ws)["report"]["report"]
                if name == "stdlib":
                    check_stdlib(report)
                    search.check(report)
                else:
                    assert report["status"] == "VERIFIED"
            if name[0].isdigit():
                check_entry(c, name, tables[name])
            evidence[name] = {}
            for level in ("O0", "O3"):
                expected = previous[name][level] if previous else None
                built = io.build(c, pub, level == "O3", expected)
                inputs = built["build_inputs"]
                check_build(name, built, tables)
                if name in CONSUMERS:
                    assert all(b["impl_hash"] != search.PIN for b in inputs["bindings"])
                    if level == "O0" and (work / (name + ".json")).exists():
                        assert inputs == json.loads((work / (name + ".json")).read_text())["new_inputs"]
                    for wrong in (numeric.STD, OPEN_STDLIB, search.CORE_VERSION):
                        search.active.catalog.refuse(
                            c, pub, optimize=level == "O3", expected_imports=pub["imports"] | {SLOT: wrong}
                        )
                    stale = json.loads(json.dumps(inputs))
                    (edge,) = [e for e in stale["resolved_dependencies"] if e["library"] == "stdlib"]
                    assert edge["version_hash"] == search.VERSION
                    edge["version_hash"] = numeric.STD
                    search.active.catalog.refuse(c, pub, optimize=level == "O3", expected_build_inputs=stale)
                if level == "O0":
                    check_source_identities(tables[name], inputs, archived_function_rows(pub["package_path"]))
                evidence[name][level] = inputs
                folder = work / "runs" / backend / name / level
                folder.mkdir(parents=True)
                if name in numeric.ENTRIES:
                    arithmetic.witness(folder, name, built, level)
                elif name == raw.NAME:
                    raw.execute(built["artifact"])
                elif name[0].isdigit():
                    cases = read_cases(DRAFT / "examples" / name)
                    observations = observe_cases(built["artifact"], cases, folder)
                    assert all(r["matched"] for r in observations), observations
                    if name == HELLO:
                        check_hello(c, pub, OPEN_STDLIB, level, built)
                    elif name == echo.NAME:
                        echo.observe(folder, built["artifact"])
                    else:
                        numeric.observe(folder, DIRECT[name][1], built["artifact"])
    negative_selection(server, work, backend, graph)
    assert previous is None or evidence == previous
    (work / (backend + ".json")).write_text(json.dumps(evidence, sort_keys=True, indent=2) + "\n")
    return evidence


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("work", type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--regenerate", action="store_true")
    mode.add_argument("--refresh-consumers", action="store_true",
                      help="reissue only caller evidence in WORK/generated and replay those Git restores")
    parser.add_argument("--author-store", choices=["file", "sqlite"], default="file")
    args = parser.parse_args()
    if not __debug__:
        parser.error("run with Python assertions enabled")
    server = args.server.resolve()
    work = args.work.resolve()
    work.mkdir(parents=True)
    if args.regenerate:
        generate(server, work, args.author_store)
    graph = graph_from_checkout(work, args.regenerate)
    if args.refresh_consumers:
        refresh_consumers(server, work, args.author_store, graph)
    first = replay(server, work, "file", graph)
    replay(server, work, "sqlite", graph, first)


if __name__ == "__main__":
    main()
