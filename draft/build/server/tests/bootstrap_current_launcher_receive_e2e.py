"""Replay the exact current launcher and frame gates with the ordinary validator."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import re
from pathlib import Path
from tempfile import TemporaryDirectory

from bootstrap_current_frame_preflight_e2e import (
    COMPILER, EMPTY, IO, RENDERER, RUN_FRAME, TARGET, VALIDATOR, archived_source,
    expect_refusal, retain_append, retain_interfaces, retain_types, stock_launcher,
)
from bootstrap_first_block_validator_leaves_e2e import STDLIB, restore
from bootstrap_ordinary_validator_boundary_e2e import (
    IMPLEMENTATION, author, checked_subject, named_row, refuse_edit, witness,
)
from unified_duplicates_e2e import session
from unified_first_block_e2e import open_workspace, package_tables
from unified_size_spelling_e2e import apply

COMPILER_VERSION = "fe489d9e624bb5c095dab9a6be26e2a88f0d6483ed27d86a71d387ab7950d06f"
LIMITS = [98_305, 16_385, 12_289, 8_193, 1_285]


def request(signature, source):
    return [{"op": "put_function", "id": "main", "signature": signature,
             "canonical_body": source, "provided_contract": EMPTY, **TARGET}]


def launcher_probe(client, workspace, publication, interfaces, records, tables):
    identity, signature, source = stock_launcher()
    frame = f"{COMPILER}::run_frame()"
    archived = f'call("{RUN_FRAME}", "{EMPTY}")'
    first = refuse_edit(client, workspace, "selected-command-launcher", request(signature, source),
                        "missing exact unified Linux binding")
    second = refuse_edit(client, workspace, "archived-run-frame", request(signature, source.replace(frame, archived, 1)),
                         "archived run_frame is not the selected ordinary Linux binding")
    evidence = []
    for refusal in (first, second):
        checked = refusal["verification"]["compiler_launcher_receive"]
        assert checked["buffer_capacity"] == LIMITS[0]
        assert [case["limit"] for case in checked["limit_certificates"]] == LIMITS
        for case in checked["limit_certificates"]:
            assert case["induction"]["termination"] == "unproved"
            assert len(case["induction"]["certificates"]) == 9
        providers = checked["provider_evidence"]
        assert providers["status"] == "CHECKED_CONDITIONAL", providers
        assert providers["prefix_query_hash"] == checked["query_hash"]
        assert providers["file"] == records["File"]
        assert providers["stdlib"] == {field: publication[field] for field in ("version_hash", "imports")}
        for call, name in zip(providers["calls"], IO[:2], strict=True):
            assert call["binding"]["interface"]["interface_hash"] == interfaces[name]["interfaceHash"]
            binding = call["binding"]
            assert any(row["implHash"] == call["callee_impl_hash"]
                       and row["interfaceHash"] == interfaces[name]["interfaceHash"]
                       and row["arch"] == binding["binding_arch"] and row["os"] == binding["binding_os"]
                       for row in tables["bindings"].values())
            assert call["binding"]["interface"]["version_hash"] == STDLIB
        evidence.append(providers["query_hash"])
    for label, before, after, message in (
        ("wrong-mode", '== b"project-call" => 1', '== b"project-call" => 2', "ordered LaunchArgs dispatch"),
        ("wrong-frame-pin", frame, f'call("{IMPLEMENTATION}", "{EMPTY}")', "exact mode-zero return"),
        ("wrong-limit", "11 => 98305", "11 => 98306", "owned file, bounded buffer and shared prefix"),
        ("wrong-suffix", "used..limit", "used..", "preserve exclusive bounds"),
        ("wrong-full-exit", "used == limit", "used > limit", "preserve exclusive bounds"),
    ):
        changed = source.replace(before, after, 1)
        assert changed != source
        refuse_edit(client, workspace, label, request(signature, changed), message)
    return identity, evidence


def cold(client, work, root, receipt, published, row, evidence):
    assert not client.call("inspect_spg", {})["packages"]
    archive = Path(published["package_path"])
    restore(client, root, receipt, owner=(archive, published))
    stdlib = receipt["publications"]["stdlib"]
    tables = package_tables(client, "stdlib")
    names = {row["interfaceHash"]: row["name"] for row in tables["interfaces"].values()}
    append_exports = {names[row["interfaceHash"]]: row["implHash"] for row in tables["bindings"].values()
                      if names[row["interfaceHash"]] == "stdlib.extend_from_slice"}
    assert append_exports
    owner = package_tables(client, COMPILER)
    assert named_row(owner) == row
    workspace = open_workspace(client, COMPILER)

    workspace, records = retain_types(client, workspace, tables)
    workspace, interfaces, write = retain_interfaces(client, workspace, tables)
    workspace = apply(client, workspace, "retained-write", [write])
    workspace, append = retain_append(client, workspace, tables, {"exports": append_exports})
    assert append is not None
    launcher, queries = launcher_probe(client, workspace, stdlib, interfaces, records, tables)

    frame = archived_source()
    assert frame.count(VALIDATOR) == 3
    direct = frame.replace(VALIDATOR, IMPLEMENTATION)
    assert expect_refusal(client, workspace, "direct-platform-validator", direct,
                          "platform-dependent calls require a binding", functions=owner["functions"]) is None
    bound, sites = re.subn(rf'\bcall\s*\(\s*"{VALIDATOR}"\s*,\s*"{EMPTY}"\s*,',
                           f"{COMPILER}::validator(", frame)
    assert sites == 3
    report = expect_refusal(
        client, workspace, "frame-with-ordinary-validator", bound,
        "requires verified resource transfer, cleanup and validator/renderer providers",
        functions=owner["functions"],
    )
    assert report["provider_evidence"]["status"] == "CHECKED_CONDITIONAL", report["provider_evidence"]
    assert report["ownership"]["status"] == "CHECKED_CONDITIONAL", report["ownership"]
    dispatch = report["dispatch"]
    assert dispatch["window_bounds"]["status"] == "CHECKED_CONDITIONAL", dispatch["window_bounds"]
    assert dispatch["append_provider"]["status"] == "CHECKED_CONDITIONAL", dispatch["append_provider"]
    assert dispatch["validator"]["reference"]["impl_hash"] == IMPLEMENTATION
    linked = dispatch["validator_publication"]
    assert linked["status"] == "CHECKED_LINKED_RUST", linked
    assert linked["owner"] == COMPILER
    assert linked["binding"]["name"] == f"{COMPILER}.validator"
    assert linked["binding"]["version_hash"] == published["version_hash"]
    assert linked["publication_inputs"] == {key: published[key] for key in ("version_hash", "imports")}
    assert linked["output"] == evidence
    blocker = dispatch["first_unresolved_dispatch_provider"]
    assert blocker["provider"] == "renderer"
    assert blocker["reference"] == {"impl_hash": RENDERER, "required_contract_hash": EMPTY}
    assert "reservation failure" in blocker["obligation"]
    assert package_tables(client, COMPILER) == owner

    builds = {}
    for level in (0, 3):
        artifact = client.call("build_package", {
            "package_name": COMPILER, "target": "linux-x86_64", "optimize": level == 3,
            "expected_version_hash": published["version_hash"], "expected_imports": published["imports"],
        })
        assert checked_subject(artifact["ordinary_frame_validator"]) == evidence
        assert f"{COMPILER}.run_frame" not in artifact["exports"] and f"{COMPILER}.main" not in artifact["exports"]
        builds[f"O{level}"] = witness(work, artifact, level)
    return {"launcher": launcher, "receive_queries": queries, "renderer": blocker, "validator_builds": builds}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("catalog", type=Path, help="first-block receipt with combined stdlib and 26-row owner")
    args = parser.parse_args()
    if not __debug__:
        parser.error("the replay requires Python assertions")
    root, server = args.catalog.resolve(strict=True), args.server.resolve(strict=True)
    receipt = json.loads((root / "replay.json").read_text())
    assert receipt["schema"] == "llmlang-first-block-regeneration/v1" and receipt["target"] == TARGET
    with TemporaryDirectory(prefix="ordinary-launcher-receive-") as temp:
        work = Path(temp)
        with session(server, work / "author", shutdown_timeout=60) as client:
            published, row, evidence = author(client, root, receipt, None)
        assert published["version_hash"] == COMPILER_VERSION
        assert published["imports"] == {"stdlib:native_package": STDLIB}
        print(f"Committed exact validator with Linux I/O pin at {published['version_hash']}", flush=True)

        def replay(backend):
            state = work / backend
            with session(server, state, backend, shutdown_timeout=60) as client:
                observed = cold(client, state, root, receipt, published, row, evidence)
            print(f"Checked launcher and frame refusal through {backend}", flush=True)
            return backend, observed

        with ThreadPoolExecutor(max_workers=2) as pool:
            results = dict(pool.map(replay, ("file", "sqlite")))
        assert results["file"] == results["sqlite"]
        print(json.dumps({"compiler": published["version_hash"], "cases": results}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
