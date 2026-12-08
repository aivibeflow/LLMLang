"""Exercise compiler-inserted checkpoints through the hosted MCP build."""

import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
from unittest.mock import patch

from atomic_builtins import EDITION, publish
from local_tasks_target import bind, function
from mcp_e2e import apply_request, local, scope, server


def author(client, builtin, name, countdown):
    workspace = client.call("create_package", {"name": name, "language_version": EDITION})
    change = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, name, [
        {"op": "set_version", "version": "1", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
        function("countdown", "() -> I64 effects(suspends)", countdown), *bind("countdown"),
        function("peer", "async (control: TaskCancelRef) -> I64", """{
            let completion = match builtin::task_completion(control) {
                Some(completion) => completion,
                None => return -1i64,
            };
            if builtin::task_completion_is_ready(&completion) { 22i64 } else { 11i64 }
        }"""), *bind("peer"),
        function("main", "() -> ExitStatus", f"""{{
            let first = builtin::task_cancel_new();
            let second = builtin::task_cancel_new();
            let result = builtin::task_run_cancellable_fiber_pair_i64(
                &first, || {name}::countdown(), &second, {name}::peer(&first));
            match result {{
                Some(pair) => {{
                    if pair.first != Some(19i64) {{ return 3; }}
                    if pair.second == Some(11i64) {{ return 0; }}
                    if pair.second == Some(22i64) {{ return 1; }}
                    2
                }},
                None => 4,
            }}
        }}"""), *bind("main"),
    ]))
    return client.call("commit_workspace", scope(change))


def recording_compiler(root):
    compiler = shutil.which(os.environ.get("RUSTC", "rustc"))
    assert compiler, "native rustc is required"
    wrapper = root / "capture-heavy-rustc"
    capture = root / "pinned-heavy-package.rs"
    wrapper.write_text(
        f"#!{sys.executable}\n"
        "import os, shutil, sys\n"
        "from pathlib import Path\n"
        "args = sys.argv[1:]\n"
        "if '--crate-name' in args and args[args.index('--crate-name') + 1] == 'llmlang_native':\n"
        "    shutil.copyfile(Path('package.rs'), " + repr(str(capture)) + ")\n"
        f"os.execv({compiler!r}, [{compiler!r}, *args])\n",
        encoding="utf-8",
    )
    wrapper.chmod(0o700)
    return wrapper, capture


def generated_quantum(capture):
    source = capture.read_text(encoding="utf-8")
    values = re.findall(
        r"crate\s*::\s*__llmlang_local_tasks\s*::\s*run_checked_pinned_pair_i64\s*\(\s*"
        r"core\s*::\s*num\s*::\s*NonZeroU64\s*::\s*new\s*\(\s*([0-9_]+)(?:u64)?\s*\)",
        source,
    )
    return [int(value.replace("_", "")) for value in values]


def check_pinned_heavy_loop(executable, root):
    countdown = """{
        let mut remaining: U64 = 2_000_000u64;
        while remaining > 0u64 {
            remaining = remaining - 1u64;
        }
        19i64
    }"""
    borrowed = """{
        let mut remaining: U64 = 2_000_000u64;
        let mut value: I64 = 19i64;
        let borrowed = &mut value;
        while remaining > 0u64 {
            remaining = remaining - 1u64;
        }
        *borrowed
    }"""
    wrapper, capture = recording_compiler(root)
    with patch.dict(os.environ, {"RUSTC": str(wrapper)}), server(executable, root / "pinned-heavy-loop") as client:
        builtin = publish(client.call, pinned_fiber=True)
        admitted = author(client, builtin, "checked_loop", countdown)
        rejected = author(client, builtin, "borrowed_loop", borrowed)
        for snapshot in (builtin, admitted, rejected):
            imported = client.call("import_package", {"path": snapshot["package_path"]})
            assert imported["snapshot_id"] == snapshot["snapshot_id"]

        base = {"snapshot_id": admitted["snapshot_id"], "target": "linux-x86_64"}
        heavy_base = {**base, "pinned_heavy_loop": "checked_loop.countdown"}
        for quantum in (0, 100_001, 300_000):
            error = client.call("build_package", {**heavy_base, "pinned_heavy_quantum_ns": quantum}, succeeds=False)
            assert "supports only 100000 or 200000 CPU nanoseconds" in error["message"], error
        for invalid_type in ("100000", 100_000.0, None):
            error = client.call("build_package", {**heavy_base, "pinned_heavy_quantum_ns": invalid_type},
                                succeeds=False)
            assert "expected u64" in error["message"], error
        error = client.call("build_package", {**base, "pinned_heavy_quantum_ns": 100_000}, succeeds=False)
        assert "requires pinned_heavy_loop" in error["message"], error

        for optimize in (False, True):
            args = {**base, "optimize": optimize}
            heavy_args = {**heavy_base, "optimize": optimize}
            ordinary = client.call("build_package", args)
            assert generated_quantum(capture) == []
            heavy = client.call("build_package", heavy_args)
            assert generated_quantum(capture) == [200_000]
            assert heavy["artifact"] != ordinary["artifact"]
            explicit_default = client.call("build_package", {**heavy_args, "pinned_heavy_quantum_ns": 200_000})
            assert generated_quantum(capture) == [200_000]
            assert explicit_default["artifact"] == heavy["artifact"]
            default_artifact = Path(heavy["artifact"])
            default_image = default_artifact.read_bytes()
            alternate = client.call("build_package", {**heavy_args, "pinned_heavy_quantum_ns": 100_000})
            assert generated_quantum(capture) == [100_000]
            assert alternate["artifact"] not in (heavy["artifact"], ordinary["artifact"])
            assert default_artifact.read_bytes() == default_image

            # The same peer sees completion under the ordinary scheduler and
            # sees an unsettled fiber for either checked budget.
            assert subprocess.run([ordinary["artifact"]], timeout=10).returncode == 1
            subprocess.run([heavy["artifact"]], check=True, timeout=10)
            subprocess.run([alternate["artifact"]], check=True, timeout=10)

            args["snapshot_id"] = rejected["snapshot_id"]
            ordinary = client.call("build_package", args)
            assert subprocess.run([ordinary["artifact"]], timeout=10).returncode == 1
            refusal = client.call("build_package", {**args, "pinned_heavy_loop": "borrowed_loop.countdown"},
                                  succeeds=False)
            assert "unsupported pinned heavy loop shape" in refusal["message"], refusal
