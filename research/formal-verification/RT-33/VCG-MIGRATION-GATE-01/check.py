"""Audit exact CI migration gates and replay the selected production sequence boundary."""

import argparse
import ast
from collections import Counter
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
from unittest.mock import patch

import yaml

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "8e56c4b1868c2d12cc3ea59edb40cf824d22fb34"
BUILD_PIN = "a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1"
WORKFLOWS = ".github/workflows"
REQUIRED = f"{WORKFLOWS}/ci-required.yml"
TESTS = "draft/build/server/tests"
LIB = "draft/src/server/lib.rs"
CLEAN = "research/formal-verification/RT-33/NATIVE-VCG-CLEAN-01/evidence.json"
ROUTE = "research/formal-verification/RT-33/NATIVE-VCG-ROUTE-INVENTORY-01/evidence.json"
MANAGED = ("boogie", "dotnet", "java", "why3")


def git(*args):
    """Read immutable source or compare source trees without checking them out."""
    return subprocess.check_output(["git", *args], cwd=ROOT)


def pinned(path, revision=PIN):
    """Read one blob at the indicated source and evidence pin."""
    return git("show", f"{revision}:{path}")


def workflow_closure():
    """Follow repository-local reusable workflow calls from the required CI root."""
    workflows = {}
    remaining = [REQUIRED]
    while remaining:
        path = remaining.pop()
        if path in workflows:
            continue
        body = pinned(path)
        workflow = yaml.load(body, Loader=yaml.BaseLoader)
        workflows[path] = (sha256(body).hexdigest(), workflow)
        for job in workflow["jobs"].values():
            callee = job.get("uses", "")
            if callee.startswith(f"./{WORKFLOWS}/"):
                remaining.append(callee[2:])
    return workflows


def commands(job):
    """Retain verification-relevant step commands and their names."""
    return {
        step["name"]: step["run"].strip()
        for step in job.get("steps", [])
        if "name" in step and "run" in step and any(
            label in step["run"] for label in (
                "cargo ", " tests.", "/tests/", "tools/", "lake ", "lean ",
                "dotnet tool", "install z3",
            )
        )
    }


def inventory(workflows):
    """Identify build handoffs and explicit setup per required leaf, including matrix jobs."""
    required = workflows[REQUIRED][1]["jobs"]
    gate = required["ci-required"]
    suite_names = sorted(set(gate["needs"]) - {"scope"})
    assert set(suite_names) == required.keys() - {"scope", "ci-required"}
    rows = {}
    local_calls = []
    for path, (_, workflow) in sorted(workflows.items()):
        if path == REQUIRED:
            continue
        for job_name, job in workflow["jobs"].items():
            key = f"{Path(path).stem}/{job_name}"
            if "uses" in job:
                local_calls.append({"job": key, "callee": job["uses"], "if": job.get("if")})
                continue
            matrix = job.get("strategy", {}).get("matrix", {})
            assert not matrix or list(matrix) == ["group"], (key, matrix)
            steps = job.get("steps", [])
            setup = [step.get("with", {}).get("dotnet-version") for step in steps
                     if step.get("uses", "").startswith("actions/setup-dotnet@")]
            boogie = [re.search(r"dotnet tool install Boogie --version ([\d.]+)", step.get("run", ""))
                      for step in steps]
            z3 = [re.search(r"z3-solver==([\d.]+)", step.get("run", "")) for step in steps]
            artifact = {
                direction: sorted({step["with"]["name"] for step in steps
                                   if step.get("uses", "").startswith(f"actions/{direction}-artifact@")
                                   and step.get("with", {}).get("name") == "llmlang-server-ci-binary"})
                for direction in ("upload", "download")
            }
            rows[key] = {
                "group": matrix.get("group", []), "count": len(matrix.get("group", [])) or 1,
                "needs": job.get("needs", []), "if": job.get("if"),
                "dotnet_versions": setup,
                "boogie_versions": [match[1] for match in boogie if match],
                "z3_versions": [match[1] for match in z3 if match],
                "shared_server_artifact": artifact, "commands": commands(job),
            }
    managed = [key for key, row in rows.items() if row["dotnet_versions"] or row["boogie_versions"]]
    assert set(managed) == {
        "llmlang-server/verification", "llmlang-linux-syscalls/rust",
        "llmlang-linux-syscalls/packages", "llmlang-linux-syscalls/migrations",
    }
    assert all(rows[key]["dotnet_versions"] == ["8.0.x"] and
               rows[key]["boogie_versions"] == ["3.5.5"] for key in managed)
    assert required["llmlang-server"]["with"] == required["llmlang-linux-syscalls"]["with"] == {
        "use-shared-server": "true"
    }
    assert {key for key, row in rows.items() if row["shared_server_artifact"]["download"]} == {
        "llmlang-server/verification", "llmlang-linux-syscalls/packages", "llmlang-linux-syscalls/migrations",
    }
    assert {key for key, row in rows.items() if row["shared_server_artifact"]["upload"]} == {
        "llmlang-server-build/build"
    }
    optional = {}
    for name in ("llmlang-process-cases", "llmlang-simd"):
        body = pinned(f"{WORKFLOWS}/{name}.yml")
        assert f"{WORKFLOWS}/{name}.yml" not in workflows and b"dotnet tool install Boogie" in body
        optional[name] = sha256(body).hexdigest()
    return {
        "sources": {path: digest for path, (digest, _) in sorted(workflows.items())},
        "scope_and_aggregate_needs": gate["needs"], "reusable_suite_count": len(suite_names),
        "definition_leaf_count": len(rows), "expanded_leaf_instances": sum(row["count"] for row in rows.values()),
        "leaf_jobs": rows, "reusable_nested_calls": local_calls, "managed_provisioning_leaves": managed,
        "managed_provisioning_instances": sum(rows[key]["count"] for key in managed),
        "optional_managed_examples": optional,
    }


def run_status(command, environment, expected, label):
    """Execute only the pinned aggregate status bodies against synthetic job results."""
    process = subprocess.run(["bash", "-e", "-c", command], env=environment, text=True,
                             capture_output=True, timeout=5)
    assert process.returncode == int(not expected), (label, process.returncode, process.stderr, process.stdout)
    return {"expected_pass": expected, "exit": process.returncode}


def aggregate_replays(workflows, inventory_rows, shell_path):
    """Check positive and failed status dispositions at both actual CI aggregate steps."""
    required = workflows[REQUIRED][1]["jobs"]["ci-required"]["steps"][0]
    linux = workflows[f"{WORKFLOWS}/llmlang-linux-syscalls.yml"][1]["jobs"]["require-linux-checks"]
    assert required["name"] == "Require the CI suites for the selected mode"
    assert linux["needs"] == ["rust", "packages", "migrations"] and linux["if"] == "${{ always() }}"
    shell_env = {"PATH": shell_path, "LC_ALL": "C"}
    top, leaves = {}, {}
    values = ("success", "failure", "cancelled", "skipped")
    for mode, wanted in (("docs", "skipped"), ("full", "success")):
        clean = {key: {"result": wanted} for key in inventory_rows["scope_and_aggregate_needs"]}
        clean["scope"] = {"result": "success"}
        variants = [("all_expected", clean, True)]
        for key in clean:
            for value in (*values, "missing"):
                if value != clean[key]["result"]:
                    result = {} if value == "missing" else {"result": value}
                    variants.append((f"{key}={value}", clean | {key: result}, False))
        for name, results, expected in variants:
            top[f"{mode}/{name}"] = run_status(required["run"], shell_env | {
                "CI_MODE": mode, "CI_SUITE_RESULTS": json.dumps(results)
            }, expected, name)
    # Every combination of actual GitHub job dispositions at the Linux gate.
    for rust in values:
        for packages in values:
            for migrations in values:
                label = "/".join((rust, packages, migrations))
                leaves[label] = run_status(linux["steps"][0]["run"], shell_env | {
                    "RUST_RESULT": rust, "PACKAGE_RESULT": packages, "MIGRATION_RESULT": migrations
                }, label == "success/success/success", label)
    return {"required": top, "linux": leaves}


def harness_groups(inventory_rows):
    """Bind the workflow matrix labels to the actual Python suite dispatch table."""
    tree = ast.parse(pinned(f"{TESTS}/mcp_e2e.py"))
    assignment, = [node for node in tree.body if isinstance(node, ast.Assign)
                   and any(isinstance(name, ast.Name) and name.id == "SUITE_GROUPS" for name in node.targets)]
    groups = dict(zip([ast.literal_eval(key) for key in assignment.value.keys],
                      [target.id for target in assignment.value.values], strict=True))
    assert set(groups) == set(inventory_rows["leaf_jobs"]["llmlang-server/verification"]["group"])
    functions = {node.name: node for node in tree.body if isinstance(node, ast.FunctionDef)}
    entries = {group: {"function": function, "line": functions[function].lineno}
               for group, function in groups.items()}
    native_path = f"{TESTS}/native_build_e2e.py"
    native_source = pinned(native_path)
    native_dispatch, = [node for node in ast.parse(native_source).body
                        if isinstance(node, ast.FunctionDef) and node.name == "exercise"]
    assert any("--suite packages" in command for command in
               inventory_rows["leaf_jobs"]["llmlang-linux-syscalls/packages"]["commands"].values())
    route = json.loads(pinned(ROUTE))
    fixtures = {}
    for name, case in route["cases"].items():
        source = pinned(case["source"])
        assert sha256(source).hexdigest() == case["test_source_sha256"]
        oracle = case["maintained_oracle"]
        actual = [group for group, function in groups.items() if any(
            isinstance(item, ast.Name) and item.id == oracle
            for item in ast.walk(functions[function])
        )]
        native_calls = [item.lineno for item in ast.walk(native_dispatch)
                        if isinstance(item, ast.Call) and ast.unparse(item.func) == "run_timing.scenario"
                        and item.args and isinstance(item.args[0], ast.Name) and item.args[0].id == oracle]
        fixtures[name] = {
            "source": case["source"], "function": oracle, "direct_mcp_matrix_groups": actual,
            "native_package_dispatch_lines": native_calls,
        }
    assert sum(bool(row["direct_mcp_matrix_groups"] or row["native_package_dispatch_lines"])
               for row in fixtures.values()) == len(fixtures)
    entries["matched_vcg01_fixtures"] = fixtures
    entries["native_dispatch"] = {"path": native_path, "sha256": sha256(native_source).hexdigest()}
    return entries


def source_boundaries():
    """Retain exact source anchors and check cursor order across the production gate."""
    scope = {
        LIB: (
            "fn verify_revision(", "self.verify_portable_call(program, &package)?",
            'None => self.backend("verify", program, &package, None)?',
            "fn check_plan(", "sequence_proof::solve(", "if plan.no_solver_jobs",
            "scalar_backend::handle(", "fn commit(", "self.verify_revision(&args)",
            'let report = &verification["report"]', '"VerificationFailed"',
            '"commit_workspace/resolve publication"', '"commit_workspace/write package tables"',
        ),
        "draft/src/server/scalar_backend.rs": ("if has_functions && action == \"verify\"", "boogie_verify::verify("),
        "draft/src/server/boogie_process.rs": ('env::var_os(key)', 'Command::new(executable("Boogie")?)'),
        "draft/src/server/provider_admission.rs": ("fn verify_portable_call(", "boogie_lower::prepare_portable_call("),
    }
    results = {}
    for path, markers in scope.items():
        source = pinned(path)
        indexed = {marker: [i for i, line in enumerate(source.decode().splitlines(), start=1) if marker in line]
                   for marker in markers}
        assert all(indexed.values()), (path, indexed)
        results[path] = {"sha256": sha256(source).hexdigest(), "lines": indexed}
    lib = results[LIB]["lines"]
    assert lib['"commit_workspace/resolve publication"'][0] < lib['"commit_workspace/write package tables"'][0]
    assert any(lib["fn commit("][0] < i < lib['"commit_workspace/resolve publication"'][0]
               for i in lib['"VerificationFailed"'])
    return results


def observed_rpc(result, name, succeeded):
    """Project exact sequence evidence roles while excluding timestamped run identifiers."""
    value = result.get("verification", result)
    envelope = value.get("report", {})
    report = envelope.get("report", envelope)
    sequences = [
        {
            "kind": row["kind"], "implementation_hash": row["implementation_hash"],
            "history_query_digest": row.get("history_query_digest"),
            "solver_check": row["solver_check"], "status": row["status"],
            "checked_certificate": "checked_certificate" in row,
            "history_reuse": {key: use[key] for key in ("source", "certificate_rechecked", "solver_check_avoided")}
            if (use := row.get("verification_run_reuse")) else None,
        }
        for row in report.get("sequence_checks", [])
    ]
    return {
        "method": name, "rpc_success": succeeded, "error_code": result.get("code"),
        "published": "snapshot_id" in result and name == "commit_workspace",
        "formal_status": report.get("status"), "sequence_checks": sequences,
        "history_counts": {key: value["cache_stats"]["verification_runs"][key] for key in (
            "package_rows", "local_rows", "certificates_rechecked", "solver_checks_avoided"
        )} if "cache_stats" in value else None,
    }


def sequence_replay(args):
    """Run one real CI-authored local certificate scenario without managed tool discovery."""
    fixtures = {}
    for path in ("package_certificates_target.py", "mcp_e2e.py", "byte_prefix_target.py"):
        data = pinned(f"{TESTS}/{path}")
        assert (ROOT / TESTS / path).read_bytes() == data
        fixtures[path] = sha256(data).hexdigest()
    assert not git("diff", "--name-only", BUILD_PIN, PIN, "--", "draft/src/server", "draft/src/library",
                   "draft/build/server/Cargo.toml", "draft/build/server/Cargo.lock")
    sys.path.insert(0, str(ROOT / TESTS))
    from mcp_e2e import TestSession, shutdown_suite_daemons
    from package_certificates_target import check_local_run

    observations = []
    original = TestSession.call

    def capture(client, name, arguments, *, succeeds=True):
        """Observe the original server call and preserve maintained fixture assertions."""
        result = original(client, name, arguments, succeeds=succeeds)
        if name in {"verify_workspace", "commit_workspace"}:
            observations.append(observed_rpc(result, name, succeeds))
        return result

    with TemporaryDirectory(prefix="llmlang-vcg-migration-") as scratch:
        home = Path(scratch)
        tools = home / "tools"
        tools.mkdir()
        (tools / "git").symlink_to(args.git)
        isolated = {"PATH": str(tools), "HOME": str(home), "LC_ALL": "C", "TZ": "UTC", "Z3": str(args.z3),
                    "LD_LIBRARY_PATH": str(args.z3_libs), "PYTHONDONTWRITEBYTECODE": "1"}
        with patch.dict(os.environ, isolated, clear=True), patch.object(TestSession, "call", capture):
            assert all(shutil.which(program) is None for program in MANAGED)
            try:
                check_local_run(args.server, home)
            finally:
                shutdown_suite_daemons()
    assert Counter(row["method"] for row in observations) == {
        "verify_workspace": 4, "commit_workspace": 2
    }
    refused, accepted = [row for row in observations if row["method"] == "commit_workspace"]
    assert (refused["error_code"], refused["formal_status"], refused["published"]) == (
        "VerificationFailed", "UNKNOWN", False
    )
    assert accepted["published"] and accepted["history_counts"]["certificates_rechecked"] == 0
    assert accepted["history_counts"]["local_rows"] == accepted["history_counts"]["solver_checks_avoided"] == 1
    assert observations[-1]["history_counts"]["local_rows"] == 0
    assert any(row["solver_check"] for row in observations[-1]["sequence_checks"])
    return {"fixtures": fixtures, "unavailable_on_path": MANAGED, "path_programs": ["git"],
            "observed_rpc": observations}


def prior_scalar_evidence():
    """Compare exact scalar subjects across the earlier discovery and managed profiles."""
    receipt = json.loads(pinned(CLEAN))
    restricted = receipt["production"]["discovery_limited"]
    managed = receipt["production"]["explicit_legacy"]
    assert restricted.keys() == managed.keys()
    keys = ("identities", "source_content", "boogie_sha256")
    for name, missing in restricted.items():
        assert all(missing[key] == managed[name][key] for key in keys)
    return {
        "receipt_sha256": sha256(pinned(CLEAN)).hexdigest(),
        "same_subjects": len(restricted),
        "restricted": Counter(row["status"] for row in restricted.values()),
        "managed": Counter(row["status"] for row in managed.values()),
        "publications": {"restricted": sum(row["published"] for row in restricted.values()),
                         "managed": sum(row["published"] for row in managed.values())},
        "detached_lean": receipt["independent"],
    }


def main():
    """Reproduce workflow acceptance controls, source ties and a live bounded proof route."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "z3", "z3_libs", "git"):
        parser.add_argument(name, type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    expected_tools = json.loads(pinned(CLEAN))["tools_sha256"]
    tools = {}
    for name in ("server", "z3", "git"):
        with getattr(args, name).open("rb") as artifact:
            tools[name] = file_digest(artifact, "sha256").hexdigest()
        assert tools[name] == expected_tools[name], (name, tools[name], expected_tools[name])
    tool_versions = {
        name: subprocess.check_output(
            [binary, "--version"], text=True, timeout=5
        ).splitlines()[0]
        for name, binary in (("bash", "bash"), ("git", args.git), ("z3", args.z3))
    }
    workflows = workflow_closure()
    rows = inventory(workflows)
    with TemporaryDirectory(prefix="llmlang-ci-gate-") as scratch:
        (Path(scratch) / "python").symlink_to(sys.executable)
        aggregates = aggregate_replays(workflows, rows, os.pathsep.join((scratch, os.defpath)))
    result = {
        "source_revision": PIN, "server_build_revision": BUILD_PIN, "python": platform.python_version(),
        "pyyaml": yaml.__version__, "tools_sha256": tools, "tool_versions": tool_versions,
        "workflow_inventory": rows,
        "aggregate_replays": aggregates, "harness_groups": harness_groups(rows),
        "source_boundaries": source_boundaries(), "scalar_publication_receipt": prior_scalar_evidence(),
        "sequence_limited_discovery": sequence_replay(args),
    }
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
