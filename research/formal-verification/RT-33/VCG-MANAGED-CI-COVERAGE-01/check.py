"""Inventory retained managed CI selections and replay two small ABI entry points."""

import argparse
import ast
from hashlib import file_digest, sha256
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
import tomllib
from unittest.mock import patch

import yaml

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "8f804190a034b47ecaf943e918ca89586bbbf13c"
MAIN = "6cde2554e638bd9cd9027eb991c2488b218580ee"
BUILD = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
TESTS = "draft/build/server/tests"
WORKFLOWS = ".github/workflows"
AUDIT = HERE.parent / "VCG-CLEAN-CI-ACCEPTANCE-01"
TOOLS = ("sh", "bash", "git", "cc", "gcc", "as", "ld", "ar", "ranlib", "nm", "objcopy", "strip", "readelf")
LEGACY = ("dotnet", "boogie", "java", "why3")
EVIDENCE = {
    "managed_ci": "VCG-CLEAN-CI-ACCEPTANCE-01/public.json",
    "clean_ci_pilot": "VCG-CLEAN-CI-ACCEPTANCE-01/local.json",
    "scalar_role_equivalence": "VCG-MANDATORY-SCALAR-CALL-01/evidence.json",
    "scalar_cold_import": "VCG-SCALAR-COLD-IMPORT-01/evidence.json",
    "sequence_direct_and_reuse": "VCG-MIGRATION-GATE-01/evidence.json",
    "state_and_native_baseline": "NATIVE-VCG-ROUTE-INVENTORY-01/evidence.json",
    "state_certificate_replay": "VCG-STATE-CERTIFICATE-DEADLINE-01/evidence.json",
    "fp8_classification": "FP8-CLASSIFICATION-CORRESPONDENCE-01/evidence.json",
    "exact_dual_abi": "EXACT-LAYOUT-DUAL-ABI-01/evidence.json",
    "f32_deadline_admission": "../RT-36/TOOLCHAIN-DEADLINE-PUBLICATION-01/evidence.json",
}
CROSSWALK = {
    "authoring": {
        "detached_and_blocked_production": ["scalar_role_equivalence", "scalar_cold_import", "clean_ci_pilot"],
        "exact_existing_subroute": ["sequence_direct_and_reuse"],
        "unqualified": "Complete scalar and modular CI coverage, production native receipts, remaining admission and language-edition controls.",
    },
    "numeric": {
        "exact_route_or_distinct_control": ["state_and_native_baseline", "f32_deadline_admission"],
        "related_fixture": ["fp8_classification", "state_certificate_replay"],
        "unqualified": "Full width conversions and square-root domains, numeric target dispatch, aggregate C exports, and state/build oracles outside the selected controls.",
    },
    "abi": {
        "exact_existing_subroute": ["state_and_native_baseline", "this_abipilot"],
        "related_fixture": ["exact_dual_abi"],
        "unqualified": "Record size scalar guarantee still requires Boogie. Full C interface, memory region, layout, and cleanup matrix lacks a clean native replay.",
    },
    "io": {
        "related_fixture": ["state_and_native_baseline"],
        "unqualified": "Neither maintained libc I/O fixture nor the independently linked shared-errno fixture has exact clean evidence in this crosswalk.",
    },
    "scheduling": {
        "related_fixture": ["clean_ci_pilot"],
        "unqualified": "The nine scheduling callsites need exact replay. The separate native concurrency job does not select them.",
    },
    "linux_rust": {
        "related_fixture": ["clean_ci_pilot"],
        "unqualified": "The complete locked library and server Cargo test target collections have not been rebuilt and exercised without managed verification.",
    },
    "linux_packages": {
        "exact_existing_subroute": ["clean_ci_pilot", "state_and_native_baseline"],
        "related_fixture": ["sequence_direct_and_reuse", "exact_dual_abi"],
        "unqualified": "The syscall catalogue is covered. The complete package graph still needs qualified scalar, stateful, ABI and exact publication coverage.",
    },
    "linux_migrations": {
        "related_fixture": ["fp8_classification", "exact_dual_abi"],
        "unqualified": "No same-source clean native replay covering the v8/v9 builds, v11 upgrade and archived f64/f80 alias compilation was identified in this crosswalk.",
    },
}

sys.path.insert(0, str(ROOT / TESTS))
from dependent_record_target import check_dependent_records
from mcp_e2e import TestSession, shutdown_suite_daemons
from record_layout_size_target import check_record_layout_size


def git(*args):
    """Read fixed source and directory entries without a second checkout."""
    return subprocess.check_output(["git", *args], cwd=ROOT)


def exact(name, revision=MAIN):
    """Return pinned bytes after comparing every selected live input."""
    blob = git("show", f"{revision}:{name}")
    assert (ROOT / name).read_bytes() == blob, name
    return blob


def file_hash(path):
    """Hash a selected binary or archived receipt without reading a large binary into memory."""
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def workflow(name):
    """Load the exact YAML source without treating GitHub's on key as a Boolean."""
    path = f"{WORKFLOWS}/{name}.yml"
    blob = exact(path)
    return yaml.load(blob, Loader=yaml.BaseLoader), sha256(blob).hexdigest()


def parser_tree(path):
    """Read a maintained Python test script and its exact source identity."""
    blob = exact(path)
    return ast.parse(blob), sha256(blob).hexdigest()


def functions(tree):
    """Retain top-level maintained function definitions."""
    return {node.name: node for node in tree.body if isinstance(node, ast.FunctionDef)}


def selected_truth(test, suite):
    """Resolve literal suite comparisons while retaining other conditions as residuals."""
    if not isinstance(test, ast.Compare) or len(test.comparators) != 1:
        return None
    if not isinstance(test.left, ast.Name) or test.left.id != "suite":
        return None
    try:
        literal = ast.literal_eval(test.comparators[0])
    except (ValueError, TypeError):
        return None
    operator = test.ops[0]
    if isinstance(operator, ast.Eq):
        return suite == literal
    if isinstance(operator, ast.NotEq):
        return suite != literal
    if isinstance(operator, ast.In):
        return suite in literal
    if isinstance(operator, ast.NotIn):
        return suite not in literal
    return None


def calls_at_source(statements, suite=None, conditions=()):
    """Inventory scenario and literal MCP callsites with preserved non-selector branches."""
    for node in statements:
        if isinstance(node, ast.If):
            known = selected_truth(node.test, suite) if suite is not None else None
            if known is None:
                test = ast.unparse(node.test)
                yield from calls_at_source(node.body, suite, conditions + (test,))
                yield from calls_at_source(node.orelse, suite, conditions + (f"else ({test})",))
            elif known:
                yield from calls_at_source(node.body, suite, conditions)
            else:
                yield from calls_at_source(node.orelse, suite, conditions)
            continue
        if isinstance(node, (ast.For, ast.AsyncFor)):
            fragment = f"for {ast.unparse(node.target)} in {ast.unparse(node.iter)}"
            yield from calls_at_source(node.body, suite, conditions + (fragment,))
            yield from calls_at_source(node.orelse, suite, conditions + (f"else ({fragment})",))
            continue
        if isinstance(node, (ast.Lambda, ast.FunctionDef)):
            continue
        if isinstance(node, ast.Call):
            name = ast.unparse(node.func)
            if name == "run_timing.scenario":
                yield ("scenario", node, conditions)
            elif name in ("client.call", "client.request") and node.args and isinstance(node.args[0], ast.Constant):
                yield ("mcp", node, conditions)
            elif name == "check_native_concurrency":
                yield ("subdispatch", node, conditions)
        yield from calls_at_source(ast.iter_child_nodes(node), suite, conditions)


def fixture_calls(path, dispatch, suite=None):
    """Connect exact selector-active callsites to local maintained fixture modules where possible."""
    tree, source_digest = parser_tree(path)
    function = functions(tree)[dispatch]
    imports = dict((alias.asname or alias.name, node.module)
                   for area in (tree.body, ast.walk(function)) for node in area
                   if isinstance(node, ast.ImportFrom) and node.level == 0 and node.module
                   for alias in node.names)
    rows, direct = [], []
    for kind, call, guards in sorted(calls_at_source(function.body, suite), key=lambda item: item[1].lineno):
        args = [ast.unparse(arg) for arg in call.args]
        if kind == "mcp":
            direct.append({"line": call.lineno, "operation": call.args[0].value, "guards": guards})
            continue
        target = args[0] if kind == "scenario" else ast.unparse(call.func)
        module = imports.get(target)
        source = f"{TESTS}/{module}.py" if module else path
        assert (ROOT / source).is_file(), (target, source)
        defs, blob_hash = parser_tree(source)
        callback = functions(defs).get(target)
        assert callback is not None, (target, source)
        rows.append({"callee": target, "kind": kind, "callsite_line": call.lineno, "arguments": args,
                     "guards": guards, "module": source, "module_sha256": blob_hash,
                     "definition_line": callback.lineno})
    return {"source": path, "sha256": source_digest, "dispatch": dispatch,
            "dispatch_line": function.lineno, "scenarios": rows, "literal_mcp_calls": direct}


def rust_targets(package):
    """Retain exact Cargo root configuration and automatically discovered integration targets."""
    root = f"draft/build/{package}"
    raw = exact(f"{root}/Cargo.toml")
    manifest = tomllib.loads(raw.decode())
    tests = git("ls-tree", "--name-only", MAIN, f"{root}/tests/").decode().splitlines()
    return {
        "manifest": f"{root}/Cargo.toml", "manifest_sha256": sha256(raw).hexdigest(),
        "library": manifest["lib"]["path"], "binaries": manifest.get("bin", []),
        "root_integration_tests": [entry for entry in tests if entry.endswith(".rs")],
    }


def recipes(job):
    """Record named workflow commands and guards verbatim."""
    return [{"name": row.get("name"), "if": row.get("if"), "run": row["run"]}
            for row in job["steps"] if "run" in row]


def inventory():
    """Expand eight managed job instances and bind their exact commands and source selections."""
    required, required_sha = workflow("ci-required")
    server, server_sha = workflow("llmlang-server")
    linux, linux_sha = workflow("llmlang-linux-syscalls")
    assert all(required["jobs"][job]["with"] == {"use-shared-server": "true"}
               for job in ("llmlang-server", "llmlang-linux-syscalls"))
    matrix = server["jobs"]["verification"]
    groups = matrix["strategy"]["matrix"]["group"]
    mcp, _ = parser_tree(f"{TESTS}/mcp_e2e.py")
    assignment, = [node for node in mcp.body if isinstance(node, ast.Assign)
                   and any(isinstance(target, ast.Name) and target.id == "SUITE_GROUPS" for target in node.targets)]
    mapping = {ast.literal_eval(key): value.id for key, value in zip(assignment.value.keys, assignment.value.values)}
    assert set(groups) == mapping.keys()
    suite, = [step for step in matrix["steps"] if step.get("name") == "Exercise MCP end-to-end group"]
    assert suite["env"]["MCP_SUITE"] == "${{ matrix.group }}"
    assert ' --suite "$MCP_SUITE"' in suite["run"]
    rows = {}
    for group in groups:
        declared_steps = []
        for step in recipes(matrix):
            condition = step["if"]
            if condition is None or condition == f"matrix.group == '{group}'":
                declared_steps.append(step)
        rows[group] = {
            "hosted_name": f"llmlang-server / verification ({group})",
            "selected_workflow_commands": declared_steps,
            "python_selection": fixture_calls(f"{TESTS}/mcp_e2e.py", mapping[group]),
        }
    for job in ("rust", "packages", "migrations"):
        rows[f"linux_{job}"] = {
            "hosted_name": f"llmlang-linux-syscalls / {job}",
            "selected_workflow_commands": recipes(linux["jobs"][job]),
        }
    rows["linux_rust"]["cargo_targets"] = [rust_targets("library"), rust_targets("server")]
    packages = rows["linux_packages"]
    assert any("--suite packages" in step["run"] for step in packages["selected_workflow_commands"])
    packages["python_selection"] = fixture_calls(f"{TESTS}/native_build_e2e.py", "exercise", suite="packages")
    scenarios = {row["callee"] for row in packages["python_selection"]["scenarios"]}
    assert {"check_simd", "check_native_concurrency", "check_balance_transfer_deployment"}.isdisjoint(scenarios)
    assert {"check_dependent_records", "check_byte_prefix"}.intersection(scenarios) == {"check_byte_prefix"}
    migrations = rows["linux_migrations"]
    migrations["checkout_refs"] = [row["with"]["ref"] for row in linux["jobs"]["migrations"]["steps"]
                                  if row.get("uses") == "actions/checkout@v4" and "ref" in row.get("with", {})]
    fetch_step, = [step["run"] for step in migrations["selected_workflow_commands"]
                   if step["name"] == "Fetch exact archived square-root fixtures"]
    migrations["fetched_archive_refs"] = re.findall(r"\b[0-9a-f]{40}\b", fetch_step)
    assert len(migrations["checkout_refs"]) == 2 and len(migrations["fetched_archive_refs"]) == 6
    migrations["maintained_entry_sources"] = {
        f"{TESTS}/{name}.py": parser_tree(f"{TESTS}/{name}.py")[1]
        for name in ("mcp_offline_migration_e2e", "mcp_upgrade_e2e", "final_sqrt_archive", "f80_copysign_archive")
    }
    data = json.loads((AUDIT / "public.json").read_text())
    expected = {row["hosted_name"] for row in rows.values()}
    assert all(set(run["jobs_with_managed_install_steps"]) == expected for run in data["hosted_runs"].values())
    assert set(rows) == CROSSWALK.keys()
    for name, row in rows.items():
        row["evidence_crosswalk"] = CROSSWALK[name]
    return {
        "branches": rows, "workflow_main_revision": MAIN,
        "workflow_sha256": {"ci-required": required_sha, "llmlang-server": server_sha, "llmlang-linux-syscalls": linux_sha},
        "hosted_runs": {key: value["id"] for key, value in data["hosted_runs"].items()},
    }


def observe_fixture(executable, root, fixture, expected_error=None, output_probe=False):
    """Run the unmodified fixture with read-only observation of the MCP responses."""
    original = TestSession.call
    observations = []
    def receive(client, name, args, **options):
        reply = original(client, name, args, **options)
        if name in ("verify_workspace", "commit_workspace", "import_package", "build_package"):
            row = {"method": name, "error_code": reply.get("code")}
            container = reply.get("verification", reply)
            if "report" in container:
                report = container["report"]["report"]
                row["report_status"] = report["status"]
                if "boogie_source_sha256" in report:
                    row["boogie_source_sha256"] = report["boogie_source_sha256"]
            if name == "import_package":
                row["import_status"] = reply["verification_status"]
            if "artifact" in reply:
                row["exports"] = sorted(reply["exports"])
            if "package_path" in reply:
                row["published_package"] = Path(reply["package_path"]).parent.name
                row["published_version"] = Path(reply["package_path"]).name
            if name == "build_package" and reply.get("code") == "BuildFailed":
                row["borrow_refusal"] = "use of moved value" in reply["message"]
            observations.append(row)
        return reply
    try:
        with patch.object(TestSession, "call", receive):
            fixture(executable, root)
    except AssertionError as error:
        assert expected_error and len(error.args) == 1 and isinstance(error.args[0], dict), error
        report = error.args[0]
        assert report["status"] == "ERROR" and expected_error in report["diagnostic"], report
        return {"fixture_result": "expected_verifier_error", "observations": observations,
                "diagnostic": report["diagnostic"]}
    finally:
        shutdown_suite_daemons()
    assert not expected_error
    result = {"fixture_result": "passed", "observations": observations}
    if output_probe:
        result["llvm_rust_native_result"] = subprocess.check_output([root / "record-layout-size"], text=True).strip()
        result["independent_c_result"] = subprocess.check_output([root / "record-layout-size-c"], text=True).strip()
        assert result["llvm_rust_native_result"] == result["independent_c_result"] == "8"
    return result


def pilot(tools):
    """Separate one dependency/ownership fixture from one scalar target-layout proof boundary."""
    assert not git("diff", "--name-only", BUILD, MAIN, "--", "draft/src/server", "draft/src/library",
                   "draft/build/server/Cargo.toml", "draft/build/server/Cargo.lock")
    compiler = Path(shutil.which("rustc")).resolve()
    actual = {name: file_hash(getattr(tools, name)) for name in ("server", "boogie", "z3")}
    pinned = json.loads((AUDIT / "local.json").read_text())
    assert actual["server"] == pinned["server_sha256"]
    tool_versions = json.loads((HERE.parent / "../RT-36/TOOLCHAIN-VERDICTS-01/evidence.json").read_text())
    assert all(actual[name] == tool_versions["binary_sha256"][name] for name in actual)
    actual["rustc"] = file_hash(compiler)
    with TemporaryDirectory(prefix="vcg-managed-matrix-") as temporary:
        root = Path(temporary)
        path = root / "path"
        path.mkdir()
        for name in TOOLS:
            path.joinpath(name).symlink_to(shutil.which(name))
        clean = {"PATH": str(path), "LC_ALL": "C", "Z3": str(tools.z3), "RUSTC": str(compiler),
                 "LD_LIBRARY_PATH": os.environ.get("LD_LIBRARY_PATH", "")}
        with patch.dict(os.environ, clean, clear=True):
            assert all(shutil.which(name) is None for name in LEGACY)
            ownership = observe_fixture(tools.server, root / "ownership", check_dependent_records)
            size_absent = observe_fixture(tools.server, root / "layout-no-managed", check_record_layout_size,
                                          expected_error="Boogie was not found")
        managed = clean | {"BOOGIE": str(tools.boogie), "DOTNET_ROOT": str(tools.dotnet_root)}
        with patch.dict(os.environ, managed, clear=True):
            size_available = observe_fixture(tools.server, root / "layout-with-managed", check_record_layout_size,
                                             output_probe=True)
    assert sum(row.get("borrow_refusal", False) for row in ownership["observations"]) == 1
    assert [row["report_status"] for row in size_available["observations"] if row["method"] == "verify_workspace"] == [
        "VERIFIED", "UNSUPPORTED", "UNSUPPORTED", "UNSUPPORTED", "REJECTED", "VERIFIED", "VERIFIED",
    ]
    assert size_absent["observations"][0]["boogie_source_sha256"] == size_available["observations"][0]["boogie_source_sha256"]
    return {
        "server_build_pin": BUILD, "tool_sha256": actual, "clean_discovery_allowlist": TOOLS,
        "check_dependent_records_clean": ownership, "check_record_layout_size_clean": size_absent,
        "check_record_layout_size_managed": size_available,
    }


def main():
    """Emit a stable migration worklist and focused runtime observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "z3", "boogie", "dotnet-root", "output"):
        parser.add_argument(f"--{name}", type=lambda value: Path(value).resolve(), required=True)
    tools = parser.parse_args()
    evidence = {label: {"path": name, "sha256": sha256(exact(
        str((HERE.parent / name).resolve().relative_to(ROOT)), PIN
    )).hexdigest()} for label, name in EVIDENCE.items()}
    result = {
        "research_source_revision": PIN, "python": platform.python_version(),
        "inventory": inventory(), "prior_evidence": evidence, "this_abipilot": pilot(tools),
    }
    tools.output.write_text(json.dumps(result, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    main()
