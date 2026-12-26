"""Recheck the current Linux applications with the combined syscall dependency."""

import argparse
from copy import deepcopy
import json
from pathlib import Path
import sys

import check_linux_descriptors as combined
import check_linux_descriptor_transfer as transfer
import check_linux_raw_write as raw
import check_linux_numeric_entries as numeric
import check_linux_echo as echo
from active_size_closure import io, catalog, frames
from bootstrap_current_dependency_e2e import HELLO, author_hello, process_rule, check_process_rules
from unified_first_block_e2e import package_tables
from check_linux_result import PORTABLE
from bootstrap_current_unified_boundary_e2e import archived_function_rows, check_source_identities
from unified_cycle_e2e import verify

sys.path.insert(0, str(io.ROOT / "tools"))
from bootstrap.native_example_cases import read_cases, observe_cases

DRAFT = io.ROOT / "draft"
EXAMPLES = DRAFT / "examples/profiles/linux-descriptors"
NUMBERS = {row[0]: key for key, row in numeric.ENTRIES.items()}
# The unbound positive helper is not covered by the selected VersionHash.
HELPERS = {
    "balance_ops": "43f9f92fa6a73ce0b234c2ae3f5adb674debeaacb6398f760b121f8666ff3619",
    "calculator_ops": "c58c0280cdebaaee9cdc671d8bfe1addfbcd31fba1f8281ddbf5dc82d6a7a431",
}
ROOTS = ["stdlib", raw.NAME, HELLO, echo.NAME, *NUMBERS]
VERSIONS = {
    **combined.VERSIONS,
    **{n: numeric.GROUPS[n][2] for n in numeric.ENTRIES},
    "stdlib": numeric.STD,
    raw.NAME: "22cfe17d1111b2041888d78d5cf8d48344d0ed85889a2b00ebe37c43b52496cc",
    HELLO: "6b9f2b950f94fc38a9b570094b34597e6576ea654fcddd47f37d586e86a685dc",
    echo.NAME: "1bb6826585e3dce78a42b49d2ba9d5bbabc618916cdedce6709c85fa79ebf2c0",
    **{n: numeric.PUBLISHED[k] for n, k in NUMBERS.items()},
}
DIRECT = {
    "builtin": (),
    "syscalls": ("builtin",),
    "libc": ("builtin", "syscalls"),
    **{n: () for n in numeric.ENTRIES},
    "stdlib": ("builtin", "syscalls"),
    raw.NAME: ("syscalls",),
    HELLO: ("stdlib",),
    echo.NAME: ("stdlib",),
    **{n: ("stdlib", k) for n, k in NUMBERS.items()},
}


def imports(name):
    return {k + ":native_package": VERSIONS[k] for k in DIRECT[name]}


def checked(c, path):
    name = path.name
    pub = c.call("import_package", dict(path=str(path)))
    assert (
        pub["package_name"] == name
        and pub["version_hash"] == VERSIONS[name]
        and pub["imports"] == imports(name)
    )
    print("imported", name, flush=True)
    return dict(pub, package_path=path)


def proof(c, name, t):
    ws = combined.workspace(c, name)
    if name == "stdlib":
        report = verify(c, ws)["report"]["report"]
        assert report["status"] == "PARTIALLY_VERIFIED"
        assert report["file_write_all_native_source"] == "CHECKED_CONDITIONAL"
        for key, count, status in [
            ("generic_arithmetic_checks", 6, "VERIFIED"),
            ("sequence_checks", 52, "VERIFIED"),
            ("record_result_checks", 3, "VERIFIED"),
            ("primitive_boundaries", 2, "ASSUMED"),
            ("syscall_checks", 2, "PROVED_UNDER_ASSUMPTION"),
        ]:
            assert len(report[key]) == count and all(r["status"] == status for r in report[key])
        return transfer.check_transfers(report, syscalls=VERSIONS["syscalls"], stdlib=numeric.STD)
    (main,) = t["functions"]
    if name == raw.NAME:
        evidence = verify(c, ws)["report"]["report"]["literal_write_loop"][main]
        assert evidence["provider"]["ordinary_implementation_hash"] == raw.WRITER
        assert evidence["call"]["binding"]["interface"]["version_hash"] == VERSIONS["syscalls"]
    else:
        rules = json.loads((DRAFT / "examples" / name / "contract_rules.json").read_bytes())
        expected = {r["ruleHash"]: process_rule(r)["predicate"] for r in rules if r["kind"] == "process_case"}
        result = c.call("verify_workspace", dict(io.scope(ws), run_process_cases=True))["report"]
        check_process_rules(result, expected)
        evidence = result["report"]["stdio_entry"][main]
        assert evidence["stdlib"]["version_hash"] == numeric.STD and evidence["stdlib"]["imports"] == imports(
            "stdlib"
        )
    assert evidence["status"] == "CHECKED_CONDITIONAL"
    return {main: catalog.fingerprint(evidence)}


def native(work, level, name, built):
    folder = work / name / level
    folder.mkdir(parents=True)
    if name == "stdlib":
        transfer.observe(folder, built, True, level)
    elif name == raw.NAME:
        raw.execute(built["artifact"])
    elif name in NUMBERS:
        numeric.observe(folder, NUMBERS[name], built["artifact"])
    else:
        cases = read_cases(DRAFT / "examples" / name)
        observed = observe_cases(built["artifact"], cases, folder)
        assert all(r["matched"] for r in observed)
        if name == echo.NAME:
            echo.observe(folder, built["artifact"])


def consumer(c, work, name, pub, tables):
    t = tables[name]
    result = dict(
        version=pub["version_hash"],
        imports=pub["imports"],
        proof=proof(c, name, t),
        obligations=catalog.fingerprint(t["verification_obligations"]),
        semantic=catalog.semantics(pub["package_path"]),
    )
    for level in ("O0", "O3"):
        built = io.build(c, pub, level == "O3")
        assert built["verification_status"] == "unchecked"
        inputs = built["build_inputs"]
        deps = inputs["resolved_dependencies"]
        for e in deps:
            k = e["library"]
            assert (
                k in DIRECT[e["importer"]] and e["version_hash"] == VERSIONS[k] and e["imports"] == imports(k)
            )
        (edge,) = [e for e in deps if e["library"] == "syscalls"]
        assert edge["importer"] == (raw.NAME if name == raw.NAME else "stdlib")
        assert (
            len(inputs["bindings"])
            == {
                "stdlib": 51,
                raw.NAME: 3,
                HELLO: 8,
                echo.NAME: 9,
                "0003-calculator": 29,
                "0010-balance-transfer": 20,
            }[name]
        )
        for b in inputs["bindings"]:
            table = tables[b["package_name"]]
            choices = [
                r
                for r in table["bindings"].values()
                if r["interfaceHash"] == b["interface_hash"]
                and r["arch"] in ("", "x86_64")
                and r["os"] in ("", "linux")
            ]

            def rank(row):
                return bool(row["arch"]) + bool(row["os"])

            best = max(map(rank, choices))
            (winner,) = [r for r in choices if rank(r) == best]
            assert winner["implHash"] == b["impl_hash"]
        result[level] = catalog.fingerprint(inputs)
        if level == "O0":
            rows = archived_function_rows(pub["package_path"])
            check_source_identities(t, inputs, rows)
            absent = set(rows) - {r["impl_hash"] for r in inputs["bindings"] if r["package_name"] == name}
            assert absent == ({pin for _, pin in PORTABLE.values()} if name == "stdlib" else set())
            result["bindings"] = inputs["bindings"]
            stale = deepcopy(inputs)
            for dep in stale["resolved_dependencies"]:
                if dep["library"] == "syscalls":
                    dep["version_hash"] = raw.BASE["syscalls"]
            catalog.refuse(c, pub, expected_build_inputs=stale)
            wrong = deepcopy(inputs)
            row = next(
                r
                for r in wrong["bindings"]
                if r["package_name"] == "syscalls" and r["impl_hash"] == raw.WRITER
            )
            row["impl_hash"] = next(
                b["implHash"]
                for b in tables["syscalls"]["bindings"].values()
                if tables["syscalls"]["interfaces"][b["interfaceHash"]]["name"] == "syscalls.dup"
            )
            catalog.refuse(c, pub, expected_build_inputs=wrong)
        native(work, level, name, built)
        print(name, level, len(inputs["bindings"]), flush=True)
    return result


def previous(root, name):
    directory = "examples/profiles/linux-x86_64" if name[0].isdigit() else "packages/profiles/linux-examples"
    return root / directory / name


def publication(name):
    if name in numeric.ENTRIES:
        return previous(DRAFT, name)
    if name == "builtin":
        return combined.BASE / name
    return (EXAMPLES if name[0].isdigit() else combined.GROUP) / name


def check_files(root, name):
    old = io.archive_files(previous(root, name))
    new = io.archive_files(publication(name))
    assert old and set(old) == set(new)
    changed = {k for k in old if old[k] != new[k]} - set(io.HISTORY_FILES)
    expected = {"verification_obligations.dump", "verification_obligations.index.pb"}
    if name in ("stdlib", raw.NAME):
        expected |= {"imports.dump", "imports.index.pb"}
    assert changed == expected, (name, changed)


def generate(server, work, root):
    def match(pub):
        name = pub["package_name"]
        assert pub["version_hash"] == VERSIONS[name] and pub["imports"] == imports(name)
        assert catalog.semantics(Path(pub["package_path"])) == catalog.semantics(publication(name))
        return pub

    with frames.graph_session(server, work, "file") as c:
        checked(c, combined.BASE / "builtin")
        for name, path, version in [
            ("syscalls", combined.BASE / "syscalls", raw.BASE["syscalls"]),
            ("stdlib", previous(root, "stdlib"), numeric.STD),
            (raw.NAME, previous(root, raw.NAME), VERSIONS[raw.NAME]),
        ]:
            pub = c.call("import_package", dict(path=str(path)))
            assert pub["version_hash"] == version and pub["package_name"] == name
        ws = combined.extend_syscalls(c)
        match(io.publish(c, ws))

        def repin(name):
            op = dict(
                op="put_import", type="native_package", library="syscalls", version=VERSIONS["syscalls"]
            )
            ws = io.apply(c, combined.workspace(c, name), "combined", [op])
            verify(c, ws)
            return match(io.publish(c, ws))

        repin(raw.NAME)
        std = repin("stdlib")
        checked(c, combined.GROUP / "libc")
        for name in numeric.ENTRIES:
            checked(c, publication(name))
        match(author_hello(c, std)[0])
        match(echo.echo(c, std))
        for helper in numeric.ENTRIES:
            match(numeric.author(c, helper))


def replay(server, work, store, root):
    pinned = json.loads((DRAFT / "reports/implementation-080-descriptor-consumers.json").read_text())
    tables = {}
    with frames.graph_session(server, work / "state", store) as c:
        for name in VERSIONS:
            path = publication(name)
            if name in ROOTS and root is not None:
                check_files(root, name)
                error = c.call("import_package", dict(path=str(previous(root, name))), succeeds=False)
                if name in (raw.NAME, "stdlib"):
                    assert error["code"] == "MissingDependency" and raw.BASE["syscalls"] in error["message"]
                else:
                    assert (
                        error["code"] == "ValidationFailed"
                        and "call obligations disagree" in error["message"]
                    )
            clone = io.clean_git_package(work / "git" / name, dict(package_path=path, package_name=name))
            assert io.archive_files(path) == io.archive_files(clone)
            pub = checked(c, clone)
            tables[name] = package_tables(c, name)
            if name in HELPERS:
                assert catalog.semantics(path) == HELPERS[name]
            if name in combined.VERSIONS:
                prior = json.loads(combined.RECEIPT.read_text())[name]
                assert catalog.semantics(path) == prior["semantic_files"]
                assert (
                    sorted(
                        set(tables[name]["functions"])
                        - {b["implHash"] for b in tables[name]["bindings"].values()}
                    )
                    == prior["private"]
                )
            if name in ROOTS:
                assert consumer(c, work, name, pub, tables) == pinned[name], name


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ["server", "work"]:
        parser.add_argument(key, type=Path)
    parser.add_argument("--previous-draft", type=Path, help="Enable comparison and stale archive controls")
    parser.add_argument("--regenerate", action="store_true")
    parser.add_argument("--store", choices=["file", "sqlite"])
    args = parser.parse_args()
    if not __debug__ or args.work.exists():
        parser.error("requires assertions and fresh output")
    server, work = args.server.resolve(), args.work.resolve()
    root = args.previous_draft.resolve() if args.previous_draft else None
    if args.regenerate and root is None:
        parser.error("--regenerate needs --previous-draft")
    if args.regenerate:
        generate(server, work / "author", root)
    for store in [args.store] if args.store else ["file", "sqlite"]:
        replay(server, work / store, store, root)
