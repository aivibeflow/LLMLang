"""A same-revision hosted compiler rebuild from an already checked Stage 1."""

import json
import os
from collections import Counter
from hashlib import sha256
from pathlib import Path
import shutil
import subprocess

from bootstrap_callable_body_e2e import requested_scope
from bootstrap_package_entry_e2e import create_controls
from bootstrap_stock_launcher_process_e2e import COMPILER, execute

FIXTURE = Path(__file__).with_name("fixtures") / "compiler_selfbuild.json"


def digest(data):
    return sha256(data).hexdigest()


def run(command, directory, code=0, diagnostic=None):
    result = subprocess.run(command, cwd=directory, env={}, input=b"", capture_output=True, timeout=120)
    assert result.returncode == code, (command, result.returncode, result.stderr[:400])
    if diagnostic:
        assert diagnostic in result.stderr, result.stderr[:400]
    else:
        assert not result.stderr, result.stderr[:400]
    if code:
        assert not result.stdout
    return result.stdout


def call_graph(members, bindings):
    # A few vector providers have direct source edges without an interface
    # binding on the call. Account for them by exact selected implementation.
    owners = {row["impl_hash"]: row["package_name"] for row in bindings}
    assert Counter(owners.values()) == {COMPILER: 35, "stdlib": 8, "syscalls": 4, "builtin": 2}
    assert {pin for pin, owner in owners.items() if owner == COMPILER} == {
        member["implementation"] for member in members.values()
    }
    graph = {}
    for name, member in members.items():
        graph[name] = [dict(owner=owners[call["callee_impl_hash"]], **call) for call in member["calls"]]
    assert Counter(edge["owner"] for calls in graph.values() for edge in calls) == {
        COMPILER: 53,
        "stdlib": 39,
    }
    return graph


def prepare(linker, work, entry, expected):
    # Perform all seed inspection on this side of the handoff.
    assert entry["rust_sha256"] == expected["seed"] == digest((work / "stage1.rs").read_bytes())
    receipt = work / "entry.json"
    receipt.write_text(json.dumps(entry, sort_keys=True))
    command = [linker, "--prepare", receipt, COMPILER + ".main"]
    wrong = work / "wrong-seed.rs"
    wrong.write_bytes((work / "stage1.rs").read_bytes() + b" ")
    run([*command, wrong], work, 1, b"does not match the build receipt")
    data = run([*command, work / "stage1.rs"], work)
    assert digest(data) == json.loads(FIXTURE.read_bytes())["handoff"]
    handoff = json.loads(data)
    assert set(handoff["selected"]) == {
        "llmlang_source_" + r["implementation"] for r in expected["rows"].values()
    }
    assert len(handoff["selected"]) == 35
    assert set(handoff["hosted"]) == {
        "llmlang_source_" + expected["rows"][n]["implementation"] for n in ("run_frame", "main")
    }
    assert not any(f"fn {symbol} " in handoff["runtime"] for symbol in handoff["selected"])
    return data


def rebuild_owned(root, linker, members, expected, seal):
    """Only the admitted compiler, source bundle, runtime and checks cross the boundary."""
    compiler = root / "stage1"
    bundle = root / "bundle"
    handoff = root / "runtime.json"
    assert set(root.iterdir()) == {compiler, bundle, handoff}
    assert digest(handoff.read_bytes()) == seal
    runtime = json.loads(handoff.read_bytes())["runtime"].encode()
    pin = expected["version"]
    owned = root / "owned.rs"
    emitted = run([compiler, bundle], root)
    assert digest(emitted) == expected["emitted"]
    owned.write_bytes(emitted)
    verify = [linker, "--check", handoff, seal]
    assert run([*verify, owned], root) == b""
    # The individual typed routes independently supply the entire ordered roster.
    parts = {}
    for name, row in sorted(members.items()):
        args = [
            "--emit-package-callable",
            bundle,
            pin,
            name,
            row["implementation"],
            requested_scope(row["scope"]),
        ]
        part = run([compiler, *args], root)
        assert part.startswith(f"pub fn llmlang_source_{row['implementation']}(".encode())
        parts[name] = part
    assert b"".join(parts.values()) == emitted
    frame = parts[COMPILER + ".run_frame"]
    bad = frame.replace(b"return Ok(2 )", b"return Ok(1 )", 1)
    assert bad != frame and emitted.count(frame) == 1
    altered = root / "altered.rs"
    for mutation, error in [
        (emitted.replace(frame, b""), b"missing compiler-owned"),
        (emitted + frame, b"duplicate bootstrap emitted"),
        (emitted.replace(frame, bad), b"generated hosted source differs"),
    ]:
        altered.write_bytes(mutation)
        run([*verify, altered], root, 1, error)
    altered.write_bytes(handoff.read_bytes() + b" ")
    run([linker, "--check", altered, seal, owned], root, 1, b"changed bootstrap handoff")
    altered.unlink()

    # Rustc reads the unmodified compiler output as a separate input. No
    # Stage 0 unit, previous compiler definitions or fixture Rust is linked.
    source = root / "runtime.rs"
    source.write_bytes(runtime)
    stage2 = root / "stage2"
    subprocess.run(
        [
            os.environ.get("RUSTC", "rustc"),
            "--edition=2021",
            "--target",
            "x86_64-unknown-linux-gnu",
            "-C",
            "overflow-checks=yes",
            "-C",
            "opt-level=0",
            "--error-format=short",
            "--emit=dep-info=inputs.d,link=stage2",
            source.name,
        ],
        check=True,
        cwd=root,
        timeout=120,
    )
    dependencies = (root / "inputs.d").read_text().splitlines()
    assert "stage2: runtime.rs owned.rs" in dependencies, dependencies
    assert digest(source.read_bytes()) == digest(runtime) and owned.read_bytes() == emitted
    return parts


def rebuild(root, linker, members, expected, seal, observer):
    parts = rebuild_owned(root, linker, members, expected, seal)
    compiler, stage2, bundle = root / "stage1", root / "stage2", root / "bundle"
    emitted = b"".join(parts.values())
    pin = expected["version"]
    source = root / "runtime.rs"
    for trial in range(2):
        again = run([stage2, bundle], root)
        assert again == emitted
        (root / f"reproduced-{trial}.rs").write_bytes(again)
    cases = create_controls(root, bundle, expected["index"], bundle / "stdlib")
    for binary in (compiler, stage2):
        for name, (path, status) in cases.items():
            assert run([binary, "--check-package", path, pin], root, status) == b""
            if status:
                run([binary, path], root, status)
        run([binary, "--check-package", bundle, "0" * 64], root, 1)
        capacity = members[COMPILER + ".capacity"]
        run(
            [
                binary,
                "--emit-package-callable",
                bundle,
                pin,
                COMPILER + ".capacity",
                capacity["implementation"],
                "linux-x86_64",
            ],
            root,
            1,
        )
        execute(binary, observer, root)
    report = dict(
        version=pin,
        seed=expected["seed"],
        handoff=seal,
        runtime=digest(source.read_bytes()),
        owned=digest(emitted),
        owned_bytes=len(emitted),
        functions=len(parts),
        rust_inputs=["runtime.rs", "owned.rs"],
        repeat_runs=2,
        refusals=sorted(k for k, (_, code) in cases.items() if code),
        members={k: digest(v) for k, v in parts.items()},
    )
    (root / "selfbuild.json").write_text(json.dumps(report, sort_keys=True, indent=2) + "\n")
    assert report == json.loads(FIXTURE.read_bytes())
    print("Stage 2 reproduced", len(parts), len(emitted), digest(emitted), flush=True)


def selfbuild(linker, work, entry, expected, bindings):
    graph = call_graph(entry["members"], bindings)
    (work / "compiler-calls.json").write_text(json.dumps(graph, sort_keys=True, indent=2) + "\n")
    data = prepare(linker, work, entry, expected)
    root = work / "selfbuild"
    root.mkdir()
    shutil.copy2(work / "stage1", root / "stage1")
    shutil.copytree(work / "bundle", root / "bundle")
    (root / "runtime.json").write_bytes(data)
    rebuild(
        root, linker, entry["members"], dict(expected, index=entry["bundle"]), digest(data), work / "deny.so"
    )
