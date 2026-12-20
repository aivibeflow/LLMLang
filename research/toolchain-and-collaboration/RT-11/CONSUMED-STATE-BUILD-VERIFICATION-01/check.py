"""Observe normal native build verification after a consumed state-contract edit."""

import argparse
from copy import deepcopy
from hashlib import file_digest, sha256
import importlib.util
import json
import os
from pathlib import Path
import platform
import shlex
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
PRIOR = Path(PROTOCOL["source_fixture"])
TRACE = Path("research/toolchain-and-collaboration/RT-11/CONSUMED-CONTRACT-SHARED-LIBRARY-01/trace_rustc.py")
TARGET = "linux-x86_64"
STATES = [[0, 0, 7], [1, 2, 7]]


def identity(path):
    """Identify exact file bytes and length."""
    with path.open("rb") as stream:
        return {"bytes": path.stat().st_size, "sha256": file_digest(stream, "sha256").hexdigest()}


def load_inputs(checkout, server):
    """Match ordinary server provenance and exact previous authoring fixtures to Git."""
    assert identity(server)["sha256"] == PROTOCOL["server_sha256"]
    assert not subprocess.check_output(["git", "-C", checkout, "diff", "--name-only",
                                        PROTOCOL["server_source"], PROTOCOL["baseline"], "--",
                                        "draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock"])
    harness = "draft/build/server/tests"
    paths = [PRIOR / "check.py", PRIOR / "bodies.json", PRIOR / "protocol.json", TRACE,
             Path("draft/src/server/cache_stats.rs"), Path("draft/src/server/lib.rs"),
             Path("draft/build/server/mcp_client.py")]
    paths.extend(Path(f"{harness}/{name}.py") for name in ("state_exclusive_call_target",
                 "state_mutation_target", "associated_operations_target", "mcp_e2e", "mcp_test_daemon"))
    hashes = {}
    for path in paths:
        raw = subprocess.check_output(["git", "-C", checkout, "show", f"{PROTOCOL['baseline']}:{path}"])
        assert raw == (checkout / path).read_bytes()
        hashes[str(path)] = sha256(raw).hexdigest()
    spec = importlib.util.spec_from_file_location("projected_state_fixture", checkout / PRIOR / "check.py")
    prior = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(prior)
    sys.path.insert(0, str(checkout / harness))
    return prior, hashes


def author(mcp, server, prior, root):
    """Publish two genuine ordinary providers with equal written values and distinct state rules."""
    import state_exclusive_call_target as state

    versions = {}
    rule = state.projected_state_rule
    field = state.field
    binary = state.binary

    def provider_exit_rule(kind, boundary, predicate):
        original = binary("and", binary("ge", field("lower"), {"op": "int", "value": 0}),
                          binary("le", field("lower"), field("upper")))
        if (kind, boundary, predicate) == ("invariant", "operation_exit", original):
            predicate = binary("and", binary("ge", field("lower"), {"op": "int", "value": -1}),
                               binary("le", field("lower"), field("upper")))
        return rule(kind, boundary, predicate)

    with patch.dict(prior.BODIES, {"provider_2": prior.BODIES["provider_1"]}), mcp.server(server, root) as client:
        for version, lower in (("1", 0), ("2", -1)):
            candidate = {"version": version, "maximum_upper": 2, "writes": [2, 1]}
            with patch.object(state, "projected_state_rule", provider_exit_rule if lower == -1 else rule):
                selected = prior.provider(mcp, state, client, candidate)
            scope = {"provider": version, "consumer": version, "owner_lower_limit": 1, "expected": "VERIFIED"}
            observed, accepted = prior.compare_case(mcp, state, client, scope, selected)
            assert observed["status"] == "VERIFIED" and accepted
            publication = selected["publication"]
            contract = mcp.read_object(client, (
                f"llmlang://snapshot/{publication['snapshot_id']}/object/contracts/"
                + selected["author_ids"]["rules"]
            ))["row"]
            contract_hash = selected["author_ids"]["rules"]
            assert contract["contract_hash"] == contract_hash
            rules = json.loads((Path(publication["package_path"]) / "contract_rules.json").read_text())
            rules = [row for row in rules if row["contractHash"] == contract_hash]
            assert len(rules) == 3
            versions[version] = {
                "provider": selected["publication"], "consumer": accepted, "provider_ids": selected["author_ids"],
                "provider_type": selected["type_hash"], "provider_body": prior.BODIES["provider_1"],
                "caller_body": observed["caller_body"], "caller_ids": observed["ids"],
                "published_state_obligations": observed["published_obligations"], "selected_provider_contract": contract, "provider_lower_bound": lower,
                "selected_provider_rules": rules,
                "mutation_rules": observed["state_checks"],
            }
        first, second = versions["1"], versions["2"]
        assert first["provider_type"] == second["provider_type"]
        assert first["provider_body"] == second["provider_body"]
        assert first["provider_ids"]["rules"] != second["provider_ids"]["rules"]
        assert first["caller_ids"]["rules"] == second["caller_ids"]["rules"]
        assert first["provider_ids"]["plain"] == second["provider_ids"]["plain"]
        left, right = (row["selected_provider_rules"] for row in (first, second))
        old, = [row for row in left if row["checkBoundary"] == "operation_exit" and row["kind"] == "invariant"]
        new, = [row for row in right if row["checkBoundary"] == "operation_exit" and row["kind"] == "invariant"]
        old_predicate = deepcopy(old["predicate"])
        literal = old_predicate["state"]["binary"]["left"]["binary"]["right"]
        assert literal["integer"] == "0"
        literal["integer"] = "-1"
        assert old_predicate == new["predicate"]
        assert {row["ruleHash"] for row in left if row != old} == {row["ruleHash"] for row in right if row != new}
    mcp.stop_suite_daemon(root)
    return versions


def rejected_control(mcp, server, prior, root):
    """Check the initial upper relaxation fails its unchanged transition before any native build."""
    import state_exclusive_call_target as state

    with mcp.server(server, root) as client:
        candidate = {"version": "1", "maximum_upper": 3, "writes": [2, 1]}
        try:
            prior.provider(mcp, state, client, candidate)
        except AssertionError as error:
            report, = error.args
            assert report["code"] == "VerificationFailed" and report["report"]["status"] == "REJECTED"
            check, = [row for row in report["report"]["state_mutation_checks"] if row["status"] == "REJECTED"]
            assert check["rule_kind"] == "transition" and check["check_boundary"] == "operation_exit"
            assert check["before"]["upper"] == 3 and check["after"]["upper"] == 2
        else:
            raise AssertionError("initial same-body upper relaxation unexpectedly accepted")
    mcp.stop_suite_daemon(root)
    return report


def log(path, operation=None):
    """Read compiler and request-local verification journals separately."""
    if not path.exists():
        return []
    rows = [json.loads(line) for line in path.read_text().splitlines()]
    return [row for row in rows if row.get("operation") == operation] if operation else [
        row for row in rows if row.get("source") == "package.rs"]


def copy_into(client, dependency):
    """Import the exact published provider and consumer into a builder catalog."""
    for name in ("provider", "consumer"):
        package = dependency[name]
        loaded = client.call("import_package", {"path": package["package_path"]})
        assert loaded["snapshot_id"] == package["snapshot_id"] and loaded["verification_status"] == "unchecked"


def archive_members(archive, ar):
    """Hash actual Rust archive members while identifying their physical roles."""
    names = subprocess.check_output([ar, "t", archive], text=True).splitlines()
    result = []
    for name in names:
        payload = subprocess.check_output([ar, "p", archive, name])
        role = "native_code" if name.endswith(".o") else "metadata" if name == "lib.rmeta" else name
        result.append({"role": role, "archive_name": name, "bytes": len(payload), "sha256": sha256(payload).hexdigest()})
    assert len([row for row in result if row["role"] == "metadata"]) == 1
    assert any(row["role"] == "native_code" for row in result)
    return result


def probe(rustc, scratch, exports, archive):
    """Link and execute the exact ordinary caller tuple in a fresh native probe."""
    with TemporaryDirectory(prefix="observe-", dir=scratch) as temporary:
        root = Path(temporary)
        source = root / "probe.rs"
        executable = root / "probe"
        make, update = (exports[f"state_migrate_consumer.{name}"] for name in ("make", "update"))
        source.write_text(f"""fn main() {{
    let mut owner = llmlang_native::{make}();
    println!("{{}},{{}},{{}}", owner.left.base.lower, owner.left.base.upper, owner.reserve);
    llmlang_native::{update}(&mut owner);
    println!("{{}},{{}},{{}}", owner.left.base.lower, owner.left.base.upper, owner.reserve);
}}
""")
        subprocess.run([rustc, "--edition=2021", "-C", "opt-level=3", source,
                        "--extern", f"llmlang_native={archive}", "-o", executable], cwd=root, check=True)
        rows = [[int(value) for value in row.split(",")] for row in subprocess.check_output([executable], text=True).splitlines()]
        assert rows == STATES
        return {"artifact": identity(executable), "states": rows}


def observe(client, rustc, ar, scratch, selected, compile_log, build_log, *, incumbent=None):
    """Observe one actual build, independently link its result and retain exact byte identities."""
    before_compilation, before_checks = len(log(compile_log)), len(log(build_log, "build_verification"))
    preservation = None if incumbent is None else (incumbent.stat().st_ino, identity(incumbent))
    snapshot = selected["consumer"]["snapshot_id"]
    answer = client.call("build_package", {"snapshot_id": snapshot, "target": TARGET, "optimize": True})
    compile_rows = log(compile_log)[before_compilation:]
    compiler, = compile_rows
    checks, = log(build_log, "build_verification")[before_checks:]
    assert answer["verification_status"] == "unchecked" and answer["snapshot_id"] == snapshot
    archive = Path(answer["artifact"])
    observed = identity(archive)
    replaced = {}
    if incumbent is not None:
        assert archive == incumbent and incumbent.stat().st_ino != preservation[0]
        replaced = {"inode_replaced": True, "identical_archive_bytes": observed == preservation[1]}
    return {
        "relative_compiler_paths": json.loads(compile_log.with_name("path-context.json").read_text()),
        "snapshot": snapshot, "ordinary_build_status": answer["verification_status"],
        "compiler": compiler, "compiler_journal": compile_rows, "normal_build_verification": checks["cache_stats"],
        "archive": observed, "members": archive_members(archive, ar),
        "incumbent": replaced, "probe": probe(rustc, scratch, answer["exports"], archive),
    }, archive


def routes(mcp, server, rustc, ar, checkout, scratch, versions):
    """Measure the exact warm, changed and clean ordinary builds with independent journals."""
    wrapper = scratch / "rustc"
    wrapper.write_text("#!/bin/sh\nexec " + shlex.join([sys.executable, "-B", str(HERE / "trace_compiler.py")]) + ' "$@"\n')
    wrapper.chmod(0o700)
    compiler, verification = scratch / "compiler.jsonl", scratch / "verification.jsonl"
    environment = {"RUSTC": str(wrapper), "LLMLANG_SHARED_REAL_RUSTC": str(rustc),
                   "LLMLANG_TRACE_COMPILER": str(checkout / TRACE),
                   "LLMLANG_SHARED_COMPILER_JOURNAL": str(compiler), "LLMLANG_CI_CACHE_JOURNAL": str(verification)}
    rows = {}
    with patch.dict(os.environ, environment):
        with mcp.server(server, scratch / "warm-builder") as warm:
            for version, suffix in (("1", "baseline"), ("2", "edited")):
                selected = versions[version]
                copy_into(warm, selected)
                rows["warm_" + suffix], path = observe(warm, rustc, ar, scratch, selected, compiler, verification)
                rows["warm_" + suffix + "_repeat"], repeated = observe(
                    warm, rustc, ar, scratch, selected, compiler, verification, incumbent=path)
                repeated.unlink()
        with mcp.server(server, scratch / "fresh-builder") as fresh:
            selected = versions["2"]
            copy_into(fresh, selected)
            rows["fresh_edited"], path = observe(fresh, rustc, ar, scratch, selected, compiler, verification)
            path.unlink()
    return rows, compiler.with_name("captured.rs")


def path_controls(rustc, ar, scratch, source, compiler):
    """Compare exact same source under two physical roots and two remapped roots."""
    assert identity(source)["sha256"] == compiler["source_sha256"]
    args = compiler["arguments"]
    outputs = {}
    archive = scratch / "libpaths.rlib"
    for label in ("left", "right"):
        root = scratch / label
        root.mkdir()
        input_file = root / "package.rs"
        shutil.copyfile(source, input_file)
        invocation = [str(archive) if part == "$OUTPUT/program"
                      else str(input_file) if part == "$SOURCE/package.rs"
                      else part for part in args]
        for mode in ("physical", "remapped"):
            command = [rustc, *invocation]
            if mode == "remapped":
                command += ["--remap-path-prefix", f"{root}=/selected-build"]
            subprocess.run(command, cwd=root, check=True)
            outputs[f"{mode}_{label}"] = {"archive": identity(archive), "members": archive_members(archive, ar)}
            archive.unlink()
    return outputs


def main():
    """Run the ordinary matched state proof/build comparison and archive actual observations."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    parser.add_argument("--server", required=True, type=Path)
    parser.add_argument("--rustc", required=True, type=Path)
    args = parser.parse_args()
    checkout, server, rustc = (getattr(args, name).resolve() for name in ("checkout", "server", "rustc"))
    prior, source = load_inputs(checkout, server)
    import mcp_e2e as mcp
    ar = Path(shutil.which("ar"))
    try:
        with TemporaryDirectory(prefix="llmlang-consumed-state-build-") as directory:
            scratch = Path(directory)
            rejected = rejected_control(mcp, server, prior, scratch / "rejected-author")
            versions = author(mcp, server, prior, scratch / "author")
            result, translation = routes(mcp, server, rustc, ar, checkout, scratch, versions)
            controls = path_controls(rustc, ar, scratch, translation, result["fresh_edited"]["compiler"])
    finally:
        mcp.shutdown_suite_daemons()
    summaries = {version: {key: value for key, value in row.items() if key not in {"provider", "consumer"}}
                 | {key + "_snapshot": row[key]["snapshot_id"] for key in ("provider", "consumer")}
                 for version, row in versions.items()}
    print(json.dumps({
        "baseline": PROTOCOL["baseline"], "server_sha256": PROTOCOL["server_sha256"],
        "python": platform.python_version(), "platform": [platform.system(), platform.machine()],
        "python_hash_seed": os.environ.get("PYTHONHASHSEED"), "input_sha256": source, "runner": identity(Path(__file__)),
        "path_controls": controls, "trace_compiler": identity(HERE / "trace_compiler.py"),
        "initial_fixture_refusal": rejected,
        "rustc": identity(rustc), "ar": identity(ar), "versions": summaries, "ordinary_builds": result},
        indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
