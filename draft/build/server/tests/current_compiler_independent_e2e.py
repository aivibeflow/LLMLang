"""Compile an independently verified I32 source with both hosted generations (Linux File O0)."""

import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess

from bootstrap_checked_unified_seed_e2e import PROFILE
from bootstrap_current_unified_boundary_e2e import (
    archived_function_rows,
    check_source_identities,
    source_frame,
    stored_value,
)
from bootstrap_renderer_reference import render
from bootstrap_spg_framing_e2e import field_bytes
from current_compiler_selfbuild import FIXTURE, digest, run
from mcp_e2e import scope
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create
from unified_first_block_e2e import package_tables
from unified_framing_dispatch_e2e import graph_session
from unified_size_spelling_e2e import apply, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package

NAME = "held_guard"
SIGNATURE = "(length: I32, capacity: I32) -> I32"
SOURCE = "{ if length < capacity { return 1_i32; } return 0_i32; }"
EXPECTED = FIXTURE.with_name("compiler_independent.json")
# p0 < p1, branch to node 6 if false, return constant 1 or 0.
GUARD = bytes.fromhex("4c535802 7000000000 7001000000 3c00010000 6202060000 6300000001 7204000000 6300000000")


def propose(client, source):
    contract = dict(
        op="put_contract",
        id="plain",
        rules=[
            dict(kind="ensures", predicate="length >= capacity or result == 1"),
            dict(kind="ensures", predicate="length < capacity or result == 0"),
        ],
    )
    return apply(
        client, create(client, NAME), "held", [contract, *public_function(NAME, "spare", SIGNATURE, source)]
    )


def proof(client, workspace):
    report = verify(client, workspace)["report"]["report"]
    assert report["status"] == "VERIFIED" and not report["primitive_boundaries"]
    (check,) = report["checks"]
    assert check["body"] == "verified"
    return report["boogie_source_sha256"]


def prepare(server, work, language):
    with graph_session(server, work / "counterexample", "file") as client:
        wrong = scope(propose(client, SOURCE.replace("length < capacity", "capacity < length")))
        refused = client.call("verify_workspace", wrong)["report"]
        assert not refused["ok"] and refused["report"]["status"] == "REJECTED"
        assert client.call("commit_workspace", wrong, succeeds=False)["code"] == "VerificationFailed"
    with graph_session(server, work / "author", "file") as client:
        ws = propose(client, SOURCE)
        query = proof(client, ws)
        package = publish(client, ws)
        assert package["imports"] == {}
        tables = package_tables(client, NAME)
        path = clean_git_package(work, package)
    with graph_session(server, work / "restore", "file") as client:
        restored = client.call("import_package", {"path": str(path)})
        assert restored["version_hash"] == package["version_hash"] and restored["imports"] == {}
        cold = package_tables(client, NAME)
        for key in (
            "bindings",
            "functions",
            "interfaces",
            "function_signatures",
            "contracts",
            "contract_rules",
            "verification_obligations",
            "verification_runs",
        ):
            assert cold[key] == tables[key], key
        check_source_identities(cold, language, archived_function_rows(path))
        assert proof(client, client.call("open_workspace", {"package_name": NAME})) == query
    bundle = work / "independent"
    shutil.copytree(path, bundle / NAME)
    index = dict(
        profile=PROFILE,
        package=dict(path=NAME, package_name=NAME, version_hash=package["version_hash"], imports={}),
        dependencies=[],
    )
    (bundle / "stage0-bundle.pb").write_bytes(stored_value(index))
    (binding,) = cold["bindings"].values()
    assert binding["versionHash"] == restored["version_hash"]
    return cold, query, bundle


def inputs(tables, query):
    (binding,) = tables["bindings"].values()
    (pin,) = tables["functions"]
    (api,) = tables["interfaces"].values()
    keys, canonical = source_frame(tables, pin)
    _, contract, signature = keys
    assert binding["arch"] == binding["os"] == ""
    assert binding["interfaceHash"] == api["interfaceHash"] and binding["implHash"] == pin
    assert api["name"] == NAME + ".spare" and api["publicContractHash"] == contract
    assert tables["function_signatures"][signature]["functionSignatureContent"] == SIGNATURE
    obligations = tables["verification_obligations"]
    assert sorted(o["kind"] for o in obligations.values()) == ["body_conformance", "public_refinement"]
    assert all(o["callerImplHash"] == pin for o in obligations.values())
    runs = tables["verification_runs"].values()
    assert all(r["status"] == "VERIFIED" for r in runs)
    assert {r["obligationHash"] for r in runs} == set(obligations)
    # Preserve both the author input and the exact restored named record.
    frame = field_bytes(
        [v.encode() for v in (pin, SOURCE, contract, signature, "", "", signature, SIGNATURE)]
    )
    receipt = dict(
        version=binding["versionHash"],
        interface=api["interfaceHash"],
        implementation=pin,
        signature=signature,
        contract=contract,
        body=tables["functions"][pin]["bodyHash"],
        query=query,
        obligations=sorted(obligations),
        source=digest(SOURCE.encode()),
        frame=digest(frame),
        canonical_frame=digest(canonical),
    )
    return receipt, keys, frame, canonical


def project(binary, work, bundle, keys, frame, canonical):
    def request(mode, request_keys, data, status):
        result = subprocess.run(
            [binary, mode, *request_keys], cwd=work, env={}, input=data, capture_output=True, timeout=10
        )
        assert result.returncode == status and not result.stderr, (
            binary,
            mode,
            result.returncode,
            result.stderr[:200],
        )
        if status:
            assert not result.stdout
        return result.stdout

    run([binary, bundle], work, 1)
    run([binary, "--check-package", bundle, json.loads(FIXTURE.read_bytes())["version"]], work, 1)
    for i in range(3):
        request("project-helper", keys[:i] + ("0" * 64,) + keys[i + 1 :], frame, 1)
        request("project-helper", keys[:i] + ("0" * 64,) + keys[i + 1 :], canonical, 1)
    for before, after in (
        (b"length < capacity", b"length > capacity"),
        (b"if (length", b"if  length"),
        (b"capacity)", b"capacity "),
        (b"capacity)", b"capacitY)"),
        (b"1i32", b"2i32"),
        (b"0i32", b"0u32"),
        (b"1i32; ", b"1_i32;"),
        (b"1i32;", b"1i32x"),
    ):
        assert canonical.count(before) == 1
        request("project-helper", keys, canonical.replace(before, after), 1)
    for data in (frame, canonical):
        request("project-helper", keys, data[:-1], 1)
        assert request("project-guard", keys, data, 0) == GUARD
    emitted = request("project-helper", keys, canonical, 0)
    assert emitted == request("project-helper", keys, frame, 0)
    (work / (binary.name + ".rs")).write_bytes(emitted)
    return emitted


def exercise(work, symbol):
    # The only Rust written by the harness is the consumer. Include the
    # byte-for-byte output of Stage 2 directly.
    driver = b'include!("stage2.rs");\n' + f"""
fn main() {{
    let values = [i32::MIN, -5, -1, 0, 1, 5, i32::MAX];
    for length in values {{
        for capacity in values {{
            assert_eq!({symbol}(length, capacity), Some(i32::from(length < capacity)));
        }}
    }}
}}
""".encode()
    (work / "check.rs").write_bytes(driver)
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
            "--emit=dep-info=inputs.d,link=check",
            "check.rs",
        ],
        cwd=work,
        check=True,
        timeout=120,
    )
    assert "check: check.rs stage2.rs" in (work / "inputs.d").read_text().splitlines()
    assert run([work / "check"], work) == b""


def check(server, root, work):
    if not __debug__:
        raise RuntimeError("run with Python assertions enabled")
    work.mkdir()
    expected = json.loads(FIXTURE.read_bytes())
    assert json.loads((root / "selfbuild.json").read_bytes()) == expected
    for file, key in (("runtime.json", "handoff"), ("runtime.rs", "runtime"), ("owned.rs", "owned")):
        assert digest((root / file).read_bytes()) == expected[key]
    assert "stage2: runtime.rs owned.rs" in (root / "inputs.d").read_text().splitlines()
    stages = [root / "stage1", root / "stage2"]
    for binary in stages:
        assert digest(run([binary, root / "bundle"], work)) == expected["owned"]
    language = json.loads((root.parent / "build.json").read_bytes())["build_inputs"]
    assert language["version_hash"] == expected["version"] and not language["optimize"]
    tables, query, bundle = prepare(server, work, language)
    receipt, keys, frame, canonical = inputs(tables, query)
    oracle = json.loads(EXPECTED.read_bytes())

    def admitted(record, submitted, stored):
        # Projector checks equality of keys, not the semantic hash of arbitrary input.
        return (
            record == oracle["input"]
            and digest(submitted) == record["frame"]
            and digest(stored) == record["canonical_frame"]
        )

    assert admitted(receipt, frame, canonical)
    assert not admitted(receipt, frame, canonical.replace(b"length < capacity", b"capacity < length"))
    assert not admitted(receipt, frame, canonical.replace(b"1i32", b"0i32"))
    assert not admitted(receipt, frame.replace(b"length < capacity", b"capacity < length"), canonical)
    assert not admitted(dict(receipt, version=expected["version"]), frame, canonical)
    assert not admitted(dict(receipt, query="0" * 64), frame, canonical)
    (work / "canonical.frame").write_bytes(canonical)
    (work / "submitted.frame").write_bytes(frame)
    first, second = [project(binary, work, bundle, keys, frame, canonical) for binary in stages]
    symbol = f"pinned_{keys[0]}_{keys[1]}"
    reference = render(GUARD, False, 255)
    assert reference.startswith(b"pub fn scalar")
    assert first == second == f"fn {symbol}".encode() + reference[len(b"pub fn scalar") :]
    result = dict(input=receipt, rust=digest(second), bytes=len(second))
    assert result == oracle
    exercise(work, symbol)
    (work / "independent.json").write_text(json.dumps(result, sort_keys=True, indent=2) + "\n")
    print("Stage 1 and Stage 2 matched", len(second), digest(second), "49 comparisons passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "selfbuild", "work"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    check(args.server.resolve(), args.selfbuild.resolve(), args.work.resolve())
