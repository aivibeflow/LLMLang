"""Build the ordinary stdlib and exercise the maintained hosted quota fixture."""

import argparse
from hashlib import file_digest
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
SERVER = ROOT / "draft/src/server"
PACKAGES = ROOT / "draft/packages"
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from mcp_e2e import server, shutdown_suite_daemons


PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
NAMES = (
    "task_cancel", "task_cancel_new", "task_completion", "task_completion_wait",
    "task_completion_is_ready", "task_movable_child_completion", "task_offload_i64",
    "task_run_cancellable_pair_i64", "task_run_movable_pair_i64", "task_run_movable_scope_i64",
    "task_submit_movable_child_i64", "task_switch_worker", "task_take_movable_result_i64",
    "task_yield", "TaskCompletion",
)


def digest(path):
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def package_aliases(package):
    structures = json.loads((package / "structures.json").read_bytes())
    bound, = (row["structImplHash"] for row in json.loads((package / "structure_bindings.json").read_bytes())
              if row["name"] == "stdlib.File" and (row["arch"], row["os"]) == ("x86_64", "linux"))
    aliases = {
        row["canonicalDeclaration"]["name"].removeprefix("stdlib."): f"Record_{row['structImplHash']}"
        for row in structures
        if row["canonicalDeclaration"]["name"] != "stdlib.File" or row["structImplHash"] == bound
    }
    constants = json.loads((package / "constants.json").read_bytes())
    aliases.update({row["name"].removeprefix("stdlib."): f"Constant_{row['constantHash']}" for row in constants})
    return aliases


def import_tree(client, package, done):
    if package in done:
        return done[package]
    source = PACKAGES / package
    manifest = json.loads((source / "manifest.json").read_bytes())
    for name, version in manifest["dependencies"].items():
        imported = import_tree(client, name, done)
        assert imported["version"] == version, (name, version, imported)
    imported = client.call("import_package", {"path": str(source)})
    metadata = json.loads((source / "package.json").read_bytes())
    assert imported["snapshot_id"] == metadata["snapshot_id"]
    done[package] = {"snapshot_id": imported["snapshot_id"], "version": imported["version"],
                     "manifest_sha256": digest(source / "manifest.json")}
    return done[package]


def wrapper(exports):
    aliases = package_aliases(PACKAGES / "stdlib")
    imports = [f'use llmlang_native::{exports["stdlib.io." + symbol]} as {symbol};'
               for symbol in ("open", "read_exact", "close")]
    imports.extend(f"use llmlang_native::{aliases[name]} as {name};"
                   for name in ("FileAccess", "FileCreation", "IoError", "OpenOptions"))
    modules = [f'#[allow(dead_code)]\n#[path = {json.dumps(str(SERVER / (name + ".rs")))}]\nmod {name};'
               for name in ("read_quota", "mediated_read")]
    modules.append(
        "#[allow(dead_code, unexpected_cfgs)]\nmod managed_executor {\n"
        f"include!({json.dumps(str(SERVER / 'native_local_tasks.rs'))});\n"
        f"pub(super) use self::__llmlang_local_tasks::{{{', '.join(NAMES)}}};\n}}")
    return "\n".join([*imports, *modules, (HERE / "fixture.rs").read_text()])


def compile_run(compiler, artifact, exports, directory, opt_level):
    harness = directory / "harness.rs"
    harness.write_text(wrapper(exports))
    binary = directory / "harness"
    subprocess.run([str(compiler), "--edition=2021", "--test", "--cfg", "llmlang_managed_read_fixture",
                    "-C", f"opt-level={opt_level}", "--extern", f"llmlang_native={artifact}", str(harness),
                    "-o", str(binary)], check=True, timeout=90)
    (directory / "owner_input").write_bytes(b"AZ")
    (directory / "peer_input").write_bytes(b"BCD")
    result = subprocess.run(
        [binary, "--skip", "managed_executor::", "--test-threads=1", "--nocapture"],
        cwd=directory, check=True, text=True, capture_output=True, timeout=35)
    assert result.stderr == "", result.stderr
    assert "3 passed; 0 failed" in result.stdout, result.stdout
    rows = [line[found.start():].strip() for line in result.stdout.splitlines()
            if (found := re.search(r"(?:RT26|WORKER),", line))]
    return {"trace": rows, "fixture_binary_sha256": digest(binary),
            "stdlib_artifact_sha256": digest(artifact), "fixture_exit": result.returncode}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    options = parser.parse_args()
    executable = options.server.resolve(strict=True)
    assert digest(executable) == PROTOCOL["server_sha256"]
    compiler = Path(shutil.which(os.environ.get("LLMLANG_REAL_RUSTC", "rustc"))).resolve(strict=True)
    packages, traces = {}, {}
    with TemporaryDirectory(prefix="rt26-managed-quota-") as temp:
        top = Path(temp)
        try:
            with server(executable, top / "catalog") as client:
                stdlib = import_tree(client, "stdlib", packages)
                for optimization in (0, 3):
                    build = client.call("build_package", {
                        "snapshot_id": stdlib["snapshot_id"], "target": "linux-x86_64",
                        "optimize": optimization == 3,
                    })
                    assert build["snapshot_id"] == stdlib["snapshot_id"]
                    artefact = Path(build["artifact"])
                    work = top / f"opt-{optimization}"
                    work.mkdir()
                    try:
                        traces[str(optimization)] = compile_run(compiler, artefact, build["exports"], work, optimization)
                    finally:
                        artefact.unlink(missing_ok=True)
                        shutil.rmtree(work)
        finally:
            shutdown_suite_daemons()
    print(json.dumps({
        "source_baseline": PROTOCOL["baseline"], "server_sha256": digest(executable),
        "compiler": subprocess.check_output([compiler, "--version"], text=True).strip(),
        "compiler_sha256": digest(compiler), "python": platform.python_version(), "kernel": platform.release(),
        "source_sha256": {name: digest(SERVER / name)
                          for name in ("read_quota.rs", "mediated_read.rs", "native_local_tasks.rs")},
        "fixture_sha256": digest(HERE / "fixture.rs"), "package_identities": packages, "optimization": traces,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
