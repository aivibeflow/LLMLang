"""Replay independently regenerated current Linux dependencies and a shipped consumer."""

import argparse
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from bootstrap_current_frame_preflight_e2e import retain_types
from bootstrap_current_unified_boundary_e2e import archived_function_rows, check_source_identities
from bootstrap_current_unified_regenerate import COMPILER, io
from mcp_e2e import local, scope
from unified_cycle_e2e import entry
from unified_duplicates_e2e import create, session
from unified_first_block_e2e import package_tables
from unified_size_spelling_e2e import apply
from unified_stdlib_byte_sequence_e2e import clean_git_package

HELLO = "0001-hello-world"
SOURCE = Path(__file__).resolve().parents[3] / "examples" / HELLO
STORES = ("file", "sqlite")
HISTORY = {"verification_runs.dump", "verification_runs.index.pb"}
# The base compiler uses the stdlib value path. The shipped greeting uses
# the File transfer path. The declared graph is larger than either build.
REACHED = {
    "builtin": set(),
    "syscalls": {("syscalls", "builtin")},
    "stdlib": {("stdlib", "builtin"), ("stdlib", "syscalls"), ("syscalls", "builtin")},
    COMPILER: {(COMPILER, "stdlib"), ("stdlib", "builtin")},
    HELLO: {(HELLO, "stdlib"), ("stdlib", "syscalls"), ("syscalls", "builtin")},
}


def publication_graph(catalog):
    saved = json.loads((catalog / "replay.json").read_bytes())
    assert saved["schema"] == "llmlang-first-block-regeneration/v1"
    assert saved["target"] == io.TARGET
    publications = saved["publications"]
    ordered = {}

    def visit(name, parents):
        assert name not in parents, (name, parents)
        if name not in ordered:
            row = publications[name]
            for slot, pin in sorted(row["imports"].items()):
                provider, kind = slot.rsplit(":", 1)
                assert kind == "native_package" and publications[provider]["version_hash"] == pin
                visit(provider, (*parents, name))
            path = catalog / "packages" / name / "@unified"
            assert io.archive_files(path) == row["archive_files"], name
            ordered[name] = {**row, "package_name": name, "package_path": path}

    visit(COMPILER, ())
    assert ordered.keys() == publications.keys()
    return ordered


def restore(client, graph):
    assert client.call("inspect_spg", {})["packages"] == []
    for publication in graph.values():
        if publication["imports"]:
            refused = client.call("import_package", {"path": str(publication["package_path"])}, succeeds=False)
            assert refused["code"] == "MissingDependency", refused
    assert client.call("inspect_spg", {})["packages"] == []
    for name, publication in graph.items():
        restored = client.call("import_package", {"path": str(publication["package_path"])})
        for field in ("version_hash", "imports"):
            assert restored[field] == publication[field], (name, field)


def process_rule(row):
    """Express one stored process observation in the authoring API's input form."""
    assert row["kind"] == "process_case"
    case = row["predicate"]["process"]
    exit_rule = case["exit"]
    assert set(exit_rule) == {"code"} or exit_rule == {"nonzero": True}, exit_rule
    return {"kind": "process_case", "predicate": {
        "id": case["id"], "requirements": case["requirements"],
        "args": case.get("args", []), "stdin": case["stdin"],
        "stdout_sink": case["stdoutSink"], "exit": exit_rule.get("code", "nonzero"),
        **{stream: case[stream]["hexBytes"] for stream in ("stdout", "stderr") if stream in case},
    }}


def check_process_rules(report, expected):
    assert report["ok"], report
    cases = report["report"]["process_cases"]
    assert len(cases) == len(expected)
    assert {case["rule_hash"]: case["case"] for case in cases if case["status"] == "PASSED"} == expected, cases


def author_hello(client, stdlib):
    row, = json.loads((SOURCE / "functions.json").read_bytes())
    signature, = json.loads((SOURCE / "function_signatures.json").read_bytes())
    assert signature["functionSignatureHash"] == row["functionSignatureHash"]
    original_rules = [rule for rule in json.loads((SOURCE / "contract_rules.json").read_bytes())
                      if rule["contractHash"] == row["providedContractHash"]]
    assert len(original_rules) == 5
    providers = package_tables(client, "stdlib")
    workspace = apply(client, create(client, HELLO), "hello-import", [{
        "op": "put_import", "type": "native_package", "library": "stdlib", "version": stdlib["version_hash"],
    }])
    workspace, _ = retain_types(client, workspace, providers)
    declarations = [{"op": "put_contract", "id": "plain", "rules": []},
                    {"op": "put_contract", "id": "process", "rules": list(map(process_rule, original_rules))}]
    expected = {}
    for name in ("stdout", "write_all"):
        interface, = (item for item in providers["interfaces"].values()
                      if item["name"] == f"stdlib.io.{name}")
        text = providers["function_signatures"][interface["functionSignatureHash"]]["functionSignatureContent"]
        declarations.append({"op": "put_interface", "id": name, "name": interface["name"],
                             "signature": text, "public_contract": local("plain")})
        expected[name] = interface["interfaceHash"]
    prepared = apply(client, workspace, "hello-exact-prototypes", declarations)
    staged_rules = client.call("inspect_spg", {"workspace_id": workspace["workspace_id"], "mode": "raw"})
    selected = [rule["predicate"] for rule in staged_rules["tables"]["contract_rules"].values()
                if rule["contractHash"] == prepared["identities"]["process"]]
    predicates = [rule["predicate"] for rule in original_rules]
    assert {json.dumps(rule, sort_keys=True) for rule in selected} == {
        json.dumps(predicate, sort_keys=True) for predicate in predicates
    }, selected
    assert all(prepared["identities"][name] == pin for name, pin in expected.items())
    operations = entry(HELLO, "main", signature["functionSignatureContent"],
                       row["canonicalBody"], prepared["identities"]["process"])
    for operation in operations:
        if operation["op"] in ("put_function", "bind"):
            operation.update(io.TARGET)
    changed = row["canonicalBody"].replace("&mut output", "&output")
    assert changed != row["canonicalBody"]
    refused = apply(client, prepared, "hello-changed-file-borrow",
                    [{**operations[0], "canonical_body": changed}, *operations[1:]], succeeds=False)
    assert "changed its File borrow" in refused["message"], refused
    staged = apply(client, prepared, "hello-exact-body", operations)
    pending = client.call("verify_workspace", scope(staged))
    assert not pending["report"]["ok"], pending
    assert pending["report"]["report"]["status"] == "PROCESS_CASES_PENDING", pending
    request = {**scope(staged), "run_process_cases": True}
    checked = client.call("verify_workspace", request)
    rule_cases = {rule["ruleHash"]: process_rule(rule)["predicate"] for rule in original_rules}
    check_process_rules(checked["report"], rule_cases)
    report = checked["report"]["report"]
    assert report["stdio_entry_native_source"] == "CHECKED_CONDITIONAL", checked
    subject = report["stdio_entry"][staged["identities"]["main"]]
    assert subject["status"] == "CHECKED_CONDITIONAL"
    assert subject["stdlib"]["version_hash"] == stdlib["version_hash"]
    for name, pin in expected.items():
        selected_binding, = (row for row in providers["bindings"].values()
                             if row["interfaceHash"] == pin and (row["arch"], row["os"]) == ("x86_64", "linux"))
        assert subject[name]["implementation"] == selected_binding["implHash"], subject[name]
    return client.call("commit_workspace", request), subject, rule_cases


def check_dependencies(inputs, name, graph):
    expected = {
        (importer, provider): (graph[importer]["imports"][f"{provider}:native_package"],
                               graph[provider]["imports"])
        for importer, provider in REACHED[name]
    }
    actual = inputs["resolved_dependencies"]
    reached = {(edge["importer"], edge["library"]): (edge["version_hash"], edge["imports"])
               for edge in actual}
    assert len(actual) == len(expected) and reached == expected, (name, actual, expected)


def build_matrix(client, graph, previous, expected=None):
    evidence = {}
    for name, publication in graph.items():
        evidence[name] = {}
        for level in ("O0", "O3"):
            receipt = expected[name][level]["inputs"] if expected else None
            built = io.build(client, publication, level == "O3", receipt)
            inputs = built["build_inputs"]
            check_dependencies(inputs, name, graph)
            if name == HELLO:
                check_hello(client, publication, previous, level, built)
            evidence[name][level] = {"inputs": inputs, "exports": built["exports"]}
    assert expected is None or expected == evidence
    return evidence


def check_hello(client, publication, previous, level, built):
    args = {"package_name": HELLO, "target": "linux-x86_64", "optimize": level == "O3",
            "expected_version_hash": publication["version_hash"]}
    stale_import = client.call("build_package", {
        **args, "expected_imports": {"stdlib:native_package": previous},
    }, succeeds=False)
    stale_receipt = deepcopy(built["build_inputs"])
    edge, = (row for row in stale_receipt["resolved_dependencies"] if row["importer"] == HELLO)
    edge["version_hash"] = previous
    stale_build = client.call("build_package", {
        **args, "expected_build_inputs": stale_receipt,
    }, succeeds=False)
    for refused in (stale_import, stale_build):
        assert refused["code"] == "MissingDependency" and "recorded build inputs" in refused["message"], refused
    observed = subprocess.run([built["artifact"]], capture_output=True, timeout=15)
    assert (observed.returncode, observed.stdout, observed.stderr) == (0, b"Hello, world!\n", b""), observed
    with Path("/dev/full").open("wb") as full:
        observed = subprocess.run([built["artifact"]], stdout=full, stderr=subprocess.PIPE, timeout=15)
    assert (observed.returncode, observed.stderr) == (1, b""), observed


def cycle(server, work, graph, author_store, previous):
    work.mkdir()
    with TemporaryDirectory(dir=work, prefix="author-") as directory, \
            session(server, Path(directory) / "state", author_store, shutdown_timeout=60) as client:
        restore(client, graph)
        publication, proof, rule_cases = author_hello(client, graph["stdlib"])
        hello_archive = clean_git_package(work / "git-hello", publication)
        graph = {**graph, HELLO: {**publication, "package_path": hello_archive}}
        authored = {name: package_tables(client, name)["functions"] for name in graph}
        expected = build_matrix(client, graph, previous)
    wire = {}
    for name, package in graph.items():
        ast_only = None if name == HELLO else set()
        wire[name] = archived_function_rows(package["package_path"], ast_only=ast_only)
        assert not ast_only or not ast_only.intersection(wire[name]), name
        assert (ast_only or set()) == authored[name].keys() - wire[name].keys(), name
    for store in STORES:
        with TemporaryDirectory(dir=work, prefix=f"cold-{store}-") as directory, \
                session(server, Path(directory) / "state", store, shutdown_timeout=60) as client:
            restore(client, graph)
            built = build_matrix(client, graph, previous, expected)
            for name in graph:
                tables = package_tables(client, name)
                assert tables["functions"] == authored[name], name
                assert wire[name].keys() == {
                    pin for pin, row in tables["functions"].items() if row.get("canonicalTextVersion") == 1
                }, name
                named = {pin: tables["functions"][pin] for pin in wire[name]}
                check_source_identities({**tables, "functions": named}, built[name]["O0"]["inputs"], wire[name])
            workspace = client.call("open_workspace", {"package_name": HELLO})
            rerun = client.call("verify_workspace", {**scope(workspace), "run_process_cases": True})
            check_process_rules(rerun["report"], rule_cases)
            assert list(rerun["report"]["report"]["stdio_entry"].values()) == [proof], rerun
            print(f"{author_store} author, {store} restore: exact O0/O3 closure and process cases passed",
                  flush=True)
    return {
        "builds": expected,
        "hello": {"version_hash": publication["version_hash"], "imports": publication["imports"],
                  "proof": proof, "named_rows": wire[HELLO],
                  "files": io.archive_files(hello_archive)},
        "function_presentation": {
            name: {"total": len(rows), "named": sum(row.get("canonicalTextVersion") == 1 for row in rows.values())}
            for name, rows in authored.items()
        },
    }


def stable_files(files):
    return {name: digest for name, digest in files.items() if name not in HISTORY}


def exercise(args):
    graphs = [publication_graph(path) for path in (args.file_catalog, args.sqlite_catalog)]
    assert graphs[0].keys() == graphs[1].keys()
    for name, left in graphs[0].items():
        right = graphs[1][name]
        assert (left["version_hash"], left["imports"]) == (right["version_hash"], right["imports"]), name
        assert left["archive_files"].keys() == right["archive_files"].keys(), name
        assert stable_files(left["archive_files"]) == stable_files(right["archive_files"]), name
    previous = json.loads((args.reviewed_io / "replay.json").read_bytes())["publications"]["stdlib"]["version_hash"]
    assert previous != graphs[0]["stdlib"]["version_hash"]
    with TemporaryDirectory(prefix="llmlang-current-dependency-", dir=args.receipt.parent) as work:
        results = {store: cycle(args.server, Path(work) / store, graph, store, previous)
                   for store, graph in zip(STORES, graphs, strict=True)}
    left, right = (results[store] for store in STORES)
    for field in ("builds", "function_presentation"):
        assert left[field] == right[field], field
    for field in ("version_hash", "imports", "proof", "named_rows"):
        assert left["hello"][field] == right["hello"][field], field
    assert left["hello"]["files"].keys() == right["hello"]["files"].keys()
    assert stable_files(left["hello"]["files"]) == stable_files(right["hello"]["files"])
    args.receipt.write_text(json.dumps({
        "server_sha256": sha256(args.server.read_bytes()).hexdigest(),
        "stale_stdlib_version": previous,
        "dependency_order": list(graphs[0]),
        "cycles": results,
    }, sort_keys=True, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "file_catalog", "sqlite_catalog", "reviewed_io", "receipt"):
        parser.add_argument(name, type=Path)
    if not __debug__:
        parser.error("replay requires Python assertions")
    exercise(parser.parse_args())
