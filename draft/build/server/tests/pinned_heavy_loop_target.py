"""Exercise compiler-inserted checkpoints through the hosted MCP build."""

import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
from unittest.mock import patch

from associated_operations_target import borrow, publish_as
from atomic_builtins import EDITION, publish
from local_tasks_target import bind, function
from mcp_e2e import apply_request, local, scope, server


def author(client, builtin, name, loop_body, version="1", *, cancel_while_parked=False):
    on_unsettled = "11i64"
    if cancel_while_parked:
        on_unsettled = """if builtin::task_cancel(control) && !builtin::task_cancel(control)
                && builtin::task_cancel_requested(control) { 11i64 } else { -2i64 }"""
    workspace = client.call("create_package", {"name": name, "language_version": EDITION})
    change = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, name, [
        {"op": "set_version", "version": version, "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
        {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
        function("countdown", "() -> I64 effects(suspends)", loop_body), *bind("countdown"),
        function("peer", "async (control: TaskCancelRef) -> I64", f"""{{
            let completion = match builtin::task_completion(control) {{
                Some(completion) => completion,
                None => return -1i64,
            }};
            if builtin::task_completion_is_ready(&completion) {{ 22i64 }} else {{ {on_unsettled} }}
        }}"""), *bind("peer"),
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
    revision = scope(change)
    verified = client.call("verify_workspace", revision)
    assert verified["report"]["ok"], verified
    return client.call("commit_workspace", revision)


def author_bounded_wrapper(client, builtin, countdown):
    name = "pinned_lifecycle"
    owner = f"{name}.Owner"
    key = f"constant::{name}::SLOT"
    workspace = client.call("create_package", {"name": name, "language_version": EDITION})
    signature = f"safe (self: {borrow(f'Structure<{owner}>', 'exclusive')}) -> Unit"

    def operations(cleanup):
        return [
            {"op": "set_version", "version": "1", "expected_version": None},
            {"op": "put_contract", "id": "plain", "rules": []},
            {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
            {"op": "put_constant", "id": "slot", "name": f"{name}.SLOT", "type": "I64", "value": "0"},
            {"op": "put_structure", "id": "owner", "name": owner, "parents": [],
             "copy_policy": "forbidden", "fields": [{"name": "restore", "type": "I64"}], "cleanup": "dispose"},
            {"op": "bind_structure", "name": owner, "structure": local("owner"), "expected_structure": None},
            function("dispose", signature, f"""{{
                let restore = self.restore;
                builtin::task_local_with_key_i64({key}, {cleanup});
            }}"""), *publish_as("dispose", f"{owner}.dispose"),
            function("countdown", "() -> I64 effects(suspends)", countdown), *bind("countdown"),
            function("wrapped", "() -> I64 effects(suspends)", f"""{{
                if builtin::task_local_with_key_i64({key}, |slot| {{ *slot = 41i64; *slot }}) != Ok(41i64) {{
                    return -1i64;
                }}
                let owner = record::{name}::Owner {{ restore: 7i64 }};
                {name}::countdown()
            }}"""), *bind("wrapped"),
            function("peer", "async () -> I64", "{ 11i64 }"), *bind("peer"),
            function("main", "() -> ExitStatus", f"""{{
                let first = builtin::task_cancel_new();
                let second = builtin::task_cancel_new();
                match builtin::task_run_cancellable_fiber_pair_i64(
                    &first, || {name}::wrapped(), &second, {name}::peer()) {{
                    Some(pair) if pair.first == Some(19i64) && pair.second == Some(11i64) => 0,
                    _ => 1,
                }}
            }}"""), *bind("main"),
        ]

    refused = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, name, operations(
        "|slot| slot",
    )), succeeds=False)
    assert "only as a dereferenced I64" in refused["message"], refused

    change = client.call("apply_change_set", apply_request(workspace["workspace_id"], 0, name, operations(
        "|slot| { *slot = restore; *slot }",
    )))
    revision = scope(change)
    verified = client.call("verify_workspace", revision)
    assert verified["report"]["ok"], verified
    return client.call("commit_workspace", revision), change["identities"]


def check_bounded_wrapper_boundary(client, args, capture, identities):
    ordinary = client.call("build_package", args)
    assert not generated_checkpoints(capture)
    subprocess.run([ordinary["artifact"]], check=True, timeout=10)
    generated = capture.read_text(encoding="utf-8")
    owner, disposer = f'Record_{identities["owner"]}', f'llmlang_source_{identities["dispose"]}'
    assert re.search(
        rf"impl\s+core\s*::\s*ops\s*::\s*Drop\s+for\s+{owner}\s*"
        rf"{{\s*fn\s+drop\s*\(\s*&\s*mut\s+self\s*\)\s*"
        rf"{{\s*{disposer}\s*\(\s*self\s*\)\s*;\s*}}\s*}}",
        generated,
    )
    assert len(re.findall(
        rf'task_local_with_constant\s*\(\s*"{identities["slot"]}"\s*,',
        generated,
    )) == 2

    # The direct selector runs before record emission supplies the exact Drop
    # mapping. The current public opt-in lets only the scalar entry rotate.
    capture.unlink()
    for export, diagnostic in (
        ("countdown", "requires exactly one direct cancellable pinned launch"),
        ("wrapped", "unsupported pinned heavy loop shape"),
    ):
        refused = client.call("build_package", {
            **args, "pinned_heavy_loop": f"pinned_lifecycle.{export}",
        }, succeeds=False)
        assert diagnostic in refused["message"], refused
        assert not capture.exists()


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


def generated_policy(capture):
    source = capture.read_text(encoding="utf-8")
    launches = re.findall(
        r"crate\s*::\s*__llmlang_local_tasks\s*::\s*run_checked_pinned_pair_with_policy_i64\s*\(\s*"
        r"crate\s*::\s*heavy_policy\s*::\s*Policy\s*::\s*(Fifo|Uniform|FairShare)"
        r"(?:\s*\(\s*core\s*::\s*num\s*::\s*NonZeroU64\s*::\s*new\s*\(\s*([0-9_]+)(?:u64)?\s*\)"
        r"\s*\.\s*unwrap\s*\(\s*\)\s*\))?\s*,",
        source,
    )
    return [(policy, int(quantum.replace("_", "")) if quantum else None) for policy, quantum in launches]


def generated_checkpoints(capture):
    return re.findall(
        r"crate\s*::\s*__llmlang_local_tasks\s*::\s*checked_cpu_checkpoint\s*\(",
        capture.read_text(encoding="utf-8"),
    )


def check_pinned_heavy_loop(executable, root):
    countdown = """{
        let mut remaining: U64 = 2_000_000u64;
        while remaining > 0u64 {
            remaining = remaining - 1u64;
        }
        19i64
    }"""
    count_up = """{
        let mut counter: U64 = 18_446_744_073_705_551_615u64;
        while counter < 18_446_744_073_707_551_615u64 {
            counter = counter + 1u64;
        }
        19i64
    }"""
    two_loops = """{
        let mut first: U64 = 0u64;
        while first < 1u64 {
            first = first + 1u64;
        }
        let mut second: U64 = 2_000_000u64;
        while second > 0u64 {
            second = second - 1u64;
        }
        19i64
    }"""
    # Same qualified export, with an independently committed body mutation.
    changed_second = two_loops.replace("second - 1u64", "second - 2u64")
    nested_loops = """{
        let mut outer: U64 = 0u64;
        while outer < 1u64 {
            let mut inner: U64 = 2_000_000u64;
            while inner > 0u64 {
                inner = inner - 1u64;
            }
            outer = outer + 1u64;
        }
        19i64
    }"""
    nested_stride = nested_loops.replace("inner - 1u64", "inner - 2u64")
    wider_step = """{
        let mut counter: U64 = 0u64;
        while counter < 32u64 {
            counter = counter + 2u64;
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
    with patch.dict(os.environ, {"RUSTC": str(wrapper)}), server(executable, root / "pinned-heavy-author") as client:
        builtin = publish(client.call, pinned_fiber=True, keyed_fiber_local=True)
        admitted = author(client, builtin, "checked_loop", countdown)
        cancellation = author(client, builtin, "cancel_parked_loop", countdown, cancel_while_parked=True)
        lifecycle, lifecycle_pins = author_bounded_wrapper(client, builtin, countdown)
        ascending = author(client, builtin, "ascending_loop", count_up)
        phases = author(client, builtin, "phases", two_loops)
        changed = author(client, builtin, "phases", changed_second, version="2")
        assert phases["snapshot_id"] != changed["snapshot_id"]
        nested = author(client, builtin, "nested_loop", nested_loops)
        bad_nested = author(client, builtin, "nested_stride", nested_stride)
        stride = author(client, builtin, "stride_loop", wider_step)
        rejected = author(client, builtin, "borrowed_loop", borrowed)
    # A distinct service state has no authoring workspace or catalog entries.
    with patch.dict(os.environ, {"RUSTC": str(wrapper)}), server(executable, root / "pinned-heavy-import") as client:
        for snapshot in (builtin, admitted, cancellation, lifecycle, ascending, phases,
                         changed, nested, bad_nested, stride, rejected):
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

        for policy in ("round-robin", "fair_share", "FIFO", None, 1):
            client.call("build_package", {**heavy_base, "pinned_heavy_policy": policy}, succeeds=False)
        error = client.call("build_package", {**base, "pinned_heavy_policy": "uniform"}, succeeds=False)
        assert "pinned_heavy_policy requires pinned_heavy_loop" in error["message"], error
        error = client.call("build_package", {
            **heavy_base, "pinned_heavy_policy": "fifo", "pinned_heavy_quantum_ns": 100_000,
        }, succeeds=False)
        assert "fifo does not accept pinned_heavy_quantum_ns" in error["message"], error

        error = client.call("build_package", {
            **heavy_base, "pinned_heavy_policy": "uniform", "pinned_heavy_workers": 2,
        }, succeeds=False)
        assert "unknown field `pinned_heavy_workers`" in error["message"], error

        for optimize in (False, True):
            args = {**base, "optimize": optimize}
            heavy_args = {**heavy_base, "optimize": optimize}
            ordinary = client.call("build_package", args)
            assert generated_quantum(capture) == []
            assert generated_policy(capture) == []
            assert not generated_checkpoints(capture)
            heavy = client.call("build_package", heavy_args)
            assert len(generated_checkpoints(capture)) == 1
            assert generated_quantum(capture) == [200_000]
            assert generated_policy(capture) == []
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

            artifacts = {ordinary["artifact"], heavy["artifact"], alternate["artifact"]}
            for name, quantum_args, expected, status in (
                ("fifo", {}, ("Fifo", None), 1),
                ("uniform", {"pinned_heavy_quantum_ns": 100_000}, ("Uniform", 100_000), 0),
                ("fair-share", {}, ("FairShare", 200_000), 0),
            ):
                selected = client.call("build_package", {
                    **heavy_args, **quantum_args, "pinned_heavy_policy": name,
                })
                assert generated_policy(capture) == [expected]
                assert generated_quantum(capture) == []
                assert len(generated_checkpoints(capture)) == (0 if name == "fifo" else 1)
                assert selected["artifact"] not in artifacts
                artifacts.add(selected["artifact"])
                assert subprocess.run([selected["artifact"]], timeout=10).returncode == status
            assert default_artifact.read_bytes() == default_image

            # The peer confirms the first request and rejects a duplicate
            # while the fiber is unsettled. A request permits normal return
            # of 19. This case leaves unwind, cleanup count, and FLS unobserved.
            cancel_args = {**args, "snapshot_id": cancellation["snapshot_id"]}
            ordinary_cancel = client.call("build_package", cancel_args)
            assert not generated_checkpoints(capture)
            assert subprocess.run([ordinary_cancel["artifact"]], timeout=10).returncode == 1
            rotating_cancel = client.call("build_package", {
                **cancel_args, "pinned_heavy_loop": "cancel_parked_loop.countdown",
            })
            assert len(generated_checkpoints(capture)) == 1
            subprocess.run([rotating_cancel["artifact"]], check=True, timeout=10)

            check_bounded_wrapper_boundary(
                client, {**args, "snapshot_id": lifecycle["snapshot_id"]}, capture, lifecycle_pins,
            )

            ascending_args = {**args, "snapshot_id": ascending["snapshot_id"]}
            ordinary_count_up = client.call("build_package", ascending_args)
            assert generated_quantum(capture) == []
            assert subprocess.run([ordinary_count_up["artifact"]], timeout=10).returncode == 1
            rotating_count_up = client.call("build_package", {
                **ascending_args, "pinned_heavy_loop": "ascending_loop.countdown",
            })
            assert generated_quantum(capture) == [200_000]
            subprocess.run([rotating_count_up["artifact"]], check=True, timeout=10)
            refusal = client.call("build_package", {
                **args, "snapshot_id": stride["snapshot_id"], "pinned_heavy_loop": "stride_loop.countdown",
            }, succeeds=False)
            assert "unsupported pinned heavy loop shape" in refusal["message"], refusal

            phases_args = {**args, "pinned_heavy_loop": "phases.countdown"}
            rotating_phases = client.call("build_package", {**phases_args, "snapshot_id": phases["snapshot_id"]})
            assert rotating_phases["snapshot_id"] == phases["snapshot_id"]
            assert len(generated_checkpoints(capture)) == 2
            phases_artifact = Path(rotating_phases["artifact"])
            phases_image = phases_artifact.read_bytes()
            # The first loop stops at 1 and cannot call the clock checkpoint.
            # The ordinary peer must run during the second loop.
            subprocess.run([rotating_phases["artifact"]], check=True, timeout=10)

            ordinary_changed = client.call("build_package", {**args, "snapshot_id": changed["snapshot_id"]})
            assert not generated_checkpoints(capture)
            assert subprocess.run([ordinary_changed["artifact"]], timeout=10).returncode == 1
            refusal = client.call("build_package", {
                **phases_args, "snapshot_id": changed["snapshot_id"],
            }, succeeds=False)
            assert "unsupported pinned heavy loop shape" in refusal["message"], refusal
            assert phases_artifact.read_bytes() == phases_image

            nested_build = client.call("build_package", {
                **args, "snapshot_id": nested["snapshot_id"], "pinned_heavy_loop": "nested_loop.countdown",
            })
            assert len(generated_checkpoints(capture)) == 2
            # The one-step outer loop cannot trigger its periodic checkpoint.
            # The ordinary peer must therefore run inside the nested inner loop.
            subprocess.run([nested_build["artifact"]], check=True, timeout=10)
            refusal = client.call("build_package", {
                **args, "snapshot_id": bad_nested["snapshot_id"], "pinned_heavy_loop": "nested_stride.countdown",
            }, succeeds=False)
            assert "unsupported pinned heavy loop shape: nested inner loop requires a literal-bounded unit step" in refusal["message"], refusal

            args["snapshot_id"] = rejected["snapshot_id"]
            ordinary = client.call("build_package", args)
            assert subprocess.run([ordinary["artifact"]], timeout=10).returncode == 1
            refusal = client.call("build_package", {**args, "pinned_heavy_loop": "borrowed_loop.countdown"},
                                  succeeds=False)
            assert "unsupported pinned heavy loop shape" in refusal["message"], refusal
