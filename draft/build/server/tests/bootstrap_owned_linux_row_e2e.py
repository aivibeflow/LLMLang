"""Project the selected compiler-owned Linux row through the actual launcher."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
import os
from pathlib import Path
import subprocess

from bootstrap_checked_unified_seed_e2e import PROFILE, select_bindings
from bootstrap_current_unified_boundary_e2e import (
    archived_function_rows, bundle_inputs, check_link_selection, check_source_identities, probe,
    record_compiler_inputs, source_frame, stored_value,
)
from bootstrap_first_block_validator_leaves_e2e import DEPENDENCIES, restore
from bootstrap_large_command_window_e2e import receive_trace, WINDOW
from bootstrap_ordinary_validator_boundary_e2e import refuse_edit
from bootstrap_scalar_call_projection_e2e import field_spans
from bootstrap_scoped_command_projector_e2e import emitted_item
from bootstrap_spg_framing_e2e import field_bytes
from bootstrap_source_tokens import exercise_roster
from bootstrap_stock_launcher_closure_e2e import selected
from bootstrap_stock_launcher_e2e import operations
from bootstrap_stock_launcher_process_e2e import COMPILER, HELPER, execute, main_source, record, session
from stage0_kernel_e2e import link_kernel
from unified_cycle_e2e import publish, verify
from unified_first_block_e2e import open_workspace, package_tables
from unified_size_spelling_e2e import apply
from unified_stdlib_byte_sequence_e2e import clean_git_package

OWNED_WINDOW = 196_609


def source_candidate(tool, source, frames, links, vectors, profile, callable_body=False):
    request = {"source": source, "profile": profile, "callable": callable_body, "projections": [
        {"frame": list(frame), "links": list(links), "vectors": list(vectors)} for frame in frames
    ]}
    result = subprocess.run([tool], input=json.dumps(request).encode(), capture_output=True, timeout=20)
    assert result.returncode == 0, result.stderr.decode()
    return result.stdout.decode()


def vector_inputs(stdlib):
    pins = []
    for name in ("stdlib.to_vec", "stdlib.extend_from_slice"):
        interface, = (key for key, row in stdlib["interfaces"].items() if row["name"] == name)
        candidates = {(row["arch"], row["os"]): row["implHash"] for row in stdlib["bindings"].values()
                      if row["interfaceHash"] == interface}
        pin = candidates.get(("x86_64", "linux")) or candidates[("", "")]
        pins.append(pin)
    return "".join(pins).encode()


def author_launcher(client, tool, links, callable_body):
    graph = package_tables(client, COMPILER)
    stdlib = package_tables(client, "stdlib")
    names = ("row_projector", "command_multi")
    rows = {name: source_frame(graph, selected(graph, name)) for name in names}
    for keys, _ in rows.values():
        row = graph["functions"][keys[0]]
        assert (row["arch"], row["os"]) == ("x86_64", "linux")
    assert 98_305 <= len(rows["command_multi"][1]) < WINDOW
    vectors = vector_inputs(stdlib)
    signature, source = main_source()
    assert source.count("98305") == 2
    profile = dict(zip(("builtin", "stdlib"), links, strict=True))
    candidate = source_candidate(tool, source.replace("98305", str(WINDOW)),
                                 [frame for _, frame in rows.values()], "".join(links).encode(), vectors, profile, callable_body)
    workspace = open_workspace(client, COMPILER)
    assert "byte_index += 1" in candidate
    refuse_edit(client, workspace, "changed-owned-source-copy",
                operations(signature, candidate.replace("byte_index += 1", "byte_index += 2", 1)))
    for name, first, changed in (
        ("changed-token-receive-size", "source_length + header_length", "source_length"),
        ("changed-token-rank", "word_end += 1", "word_end += 2"),
        ("changed-token-selector", 'b"inspect-linux-bootstrap-tokens" => 11', 'b"inspect-linux-bootstrap-tokens" => 10'),
    ):
        assert first in candidate, first
        refuse_edit(client, workspace, name, operations(signature, candidate.replace(first, changed, 1)))
    if callable_body:
        callable_mutations = [
            ("changed-callable-ownership", 'b"into_values"', 'b"copy_values"'),
            ("changed-callable-bound", "2147483647", "2147483648"),
            ("changed-typed-checked-read", "InvalidInput", "ArithmeticOverflow"),
            ("changed-typed-multiply", "checked_mul", "checked_add"),
        ]
        if "owner_callable_implementation" in candidate:
            callable_mutations.extend([
                ("changed-allocation-query", "crate::llmlang_allocation_capacity",
                 "crate::llmlang_allocation_len"),
                ("changed-exclusive-allocation", 'b"&mut Allocation<u8>"', 'b"&Allocation<u8>"'),
                ("changed-inner-allocation-result", 'b"Err(v_"', 'b"Ok(v_"'),
            ])
        for name, before, after in callable_mutations:
            assert before in candidate
            refuse_edit(client, workspace, name, operations(signature, candidate.replace(before, after, 1)))
    assert package_tables(client, COMPILER) == graph
    staged = apply(client, workspace, "owned-linux-row-launcher", operations(signature, candidate))
    implementation = staged["identities"]["main"]
    proof = verify(client, staged)["report"]["report"]["ordinary_compiler_launcher"][implementation]
    assert proof["status"] == "CHECKED_LINKED_RUST"
    expected_window = 262_145 if callable_body else OWNED_WINDOW
    assert proof["subject"]["receive"]["buffer_capacity"] == expected_window
    receipt = proof["subject"]["bootstrap_source_token_profile"]
    assert receipt["links"] == profile and receipt["admission"] is False
    assert receipt["version"] == "scalar-token-body/v1"
    assert receipt["reservation"]["max_capacity"] == expected_window - 1 + receipt["reservation"]["header_bytes"]
    subjects = proof["subject"]["owned_linux_projections"]
    for name, (keys, frame) in rows.items():
        subject = subjects[f"{COMPILER}.{name}"]
        assert subject["implementation_hash"] == keys[0] and subject["frame_bytes"] == len(frame)
        named_size = len(graph["functions"][keys[0]]["canonicalBody"].encode())
        assert subject["copied_source_bytes"] > named_size // 2
    publication = publish(client, staged)
    main = record(client, "main", implementation, (
        "owned_source", "chunk_index", "byte_index", "source_token_profile", "word_end", "token_output",
    ))
    return publication, main, proof, rows


def replay(server, tool, catalog, helper_receipt, observer, output, stage0, previous=None, callable_body=False):
    base = json.loads((catalog / "replay.json").read_bytes())
    retained = json.loads(helper_receipt.read_bytes())
    links = tuple(base["publications"][name]["version_hash"] for name in ("builtin", "stdlib"))
    previous_main = None
    if previous is not None:
        retained_main = json.loads(previous.read_bytes())
        previous_row = retained_main["main"]
        previous_hash = previous_row["implHash"]
        raw = archived_function_rows(Path(retained_main["archive"]))
        assert raw[previous_hash][-1] == previous_row["canonicalBody"]
        with session(server, output / "previous") as client:
            restore(client, catalog, base, owner=(Path(retained_main["archive"]), retained_main["publication"]))
            graph = package_tables(client, COMPILER)
            assert selected(graph, "main") == previous_hash
            previous_main = source_frame(graph, previous_hash)
    with session(server, output / "author") as client:
        assert client.call("inspect_spg", {})["packages"] == []
        restore(client, catalog, base, owner=(Path(retained["archive"]), retained["publication"]))
        publication, main, proof, rows = author_launcher(client, tool, links, callable_body)
        implementation = main["implHash"]
        subjects = proof["subject"]["owned_linux_projections"]
        expected_window = proof["subject"]["receive"]["buffer_capacity"]
        names = tuple(rows)
        archive = clean_git_package(output / "publication", publication)
    receipt = {"publication": publication, "archive": str(archive), "evidence": proof, "main": main}
    (output / "receipt.json").write_text(json.dumps(receipt, sort_keys=True) + "\n")
    print("Published owned Linux row launcher", publication["version_hash"], implementation, flush=True)
    table = archived_function_rows(archive)
    index = {"package": publication, "dependencies": [
        {"package_name": name, **base["publications"][name]} for name in DEPENDENCIES
    ]}

    def cold(store):
        work = output / store
        work.mkdir()
        with session(server, work / "state", store, env=record_compiler_inputs(work)) as client:
            assert client.call("inspect_spg", {})["packages"] == []
            restore(client, catalog, base, owner=(archive, publication))
            assert record(client, "main", implementation, ("owned_source",)) == main
            assert record(client, "project_helper", HELPER, ("suffix",)) == retained["row"]
            graph = package_tables(client, COMPILER)
            providers = {name: package_tables(client, name) for name in DEPENDENCIES}
            assert rows == {name: source_frame(graph, selected(graph, name)) for name in names}
            roster = {}
            for binding in graph["bindings"].values():
                name = graph["interfaces"][binding["interfaceHash"]]["name"]
                row = graph["functions"][binding["implHash"]]
                assert name not in roster
                roster[name] = {
                    "implementation": row["implHash"], "contract": row["providedContractHash"],
                    "signature": row["functionSignatureHash"], "scope": [row["arch"], row["os"]],
                    "canonical_kind": row["semanticBody"]["body"].get("kind", "typed_scalar"),
                    "owns_linux_projection": name in subjects,
                }
            assert {item["implementation"] for item in roster.values()} == graph["functions"].keys()
            output_records = []
            for level in (0, 3):
                built = client.call("build_package", {
                    "package_name": COMPILER, "target": "linux-x86_64", "optimize": level == 3,
                    "expected_version_hash": publication["version_hash"], "expected_imports": publication["imports"],
                })
                manifest = built["build_inputs"]
                check_source_identities(graph, manifest, table)
                check_link_selection(manifest, index, {COMPILER: graph, **providers})
                assert built["ordinary_compiler_launcher"][implementation] == proof
                unit = (work / f"{manifest['generated_source_sha256']}.rs").read_bytes()
                artifact = built["artifact"]
                execute(artifact, observer, work)
                case = work / f"o{level}"
                case.mkdir()
                results = {}
                for name, (keys, frame) in rows.items():
                    location = case / name
                    location.mkdir()
                    subject = subjects[f"{COMPILER}.{name}"]
                    expected = emitted_item(unit, f"llmlang_source_{keys[0]}")
                    results[name] = exercise(artifact, location, keys, frame, links, subject, expected, observer)
                    print(store, f"O{level}: emitted {name}", subject["output_bytes"], "bytes", flush=True)
                main_keys, main_frame = source_frame(graph, selected(graph, "main"))
                assert len(main_frame) < expected_window
                trace = receive_trace(
                    artifact, case / "unlowered-main.strace",
                    ["project-launcher-projector", *main_keys, *links], main_frame, expected_window,
                )
                results["next_owned_main"] = {"bytes": trace["bytes"], "eof": trace["eof"]}
                results["source_tokens"] = exercise_roster(
                    artifact, case / "source-tokens", graph, roster, links, observer, expected_window, previous_main,
                )
                results["package_entry"], refusal = probe(artifact, [archive], case, "own-package")
                assert (refusal.returncode, refusal.stdout, refusal.stderr) == (1, b"", b"")
                output_records.append({"build": manifest, "probes": results})
        selection = select_bindings(graph["interfaces"], manifest["bindings"], len(table))
        return roster, output_records, selection, graph

    with ThreadPoolExecutor(max_workers=2) as pool:
        (roster, file, selection, graph), (other_roster, sqlite, other_selection, _) = pool.map(cold, ("file", "sqlite"))
    assert roster == other_roster and selection == other_selection
    for a, b in zip(file, sqlite, strict=True):
        assert a["build"] == b["build"]
        assert a["probes"] == b["probes"]
    bundle = output / "checked-bundle"
    bundle.mkdir()
    package = bundle_inputs(bundle, catalog, base, archive, publication)
    (bundle / "stage0-bundle.pb").write_bytes(stored_value({**package, "profile": PROFILE}))
    selection_file = output / "binding-selection.json"
    selection_file.write_text(json.dumps(selection, sort_keys=True) + "\n")
    _, emitted = probe(stage0, [bundle, "--binding-selection", selection_file], output, "standalone-stage0")
    assert (emitted.returncode, emitted.stderr) == (0, b""), emitted.stderr
    digest = file[0]["build"]["generated_source_sha256"]
    for store in ("file", "sqlite"):
        assert (output / store / f"{digest}.rs").read_bytes() == emitted.stdout
    for level in (0, 3):
        case = output / f"stage1-o{level}"
        case.mkdir()
        compiler = link_kernel(case, emitted.stdout, level=level, short_diagnostics=True)
        for name, (keys, frame) in rows.items():
            location = case / name
            location.mkdir()
            subject = subjects[f"{COMPILER}.{name}"]
            expected = emitted_item(emitted.stdout, f"llmlang_source_{keys[0]}")
            exercise(compiler, location, keys, frame, links, subject, expected, observer)
        source_tokens = exercise_roster(compiler, case / "source-tokens", graph, roster, links, observer, expected_window, previous_main)
        assert source_tokens == file[0]["probes"]["source_tokens"]
        print(f"Standalone Stage 1 O{level} emitted both controls and normalized all owned source tokens", flush=True)
    feature_groups = {}
    for name, row in file[0]["probes"]["source_tokens"]["rows"].items():
        for feature in row["features"]:
            feature_groups.setdefault(feature, []).append(name)
    (output / "owned-row.json").write_text(json.dumps({
        "roster": roster, "feature_groups": feature_groups,
        "file": file, "sqlite": sqlite, "stage2_linked": False,
    }, sort_keys=True, indent=2) + "\n")


def exercise(artifact, output, keys, frame, links, subject, expected, observer):
    args = ["project-launcher-projector", *keys, *links]
    exact, outcome = probe(artifact, args, output, "owned-row", frame)
    assert (outcome.returncode, outcome.stderr, len(outcome.stdout)) == (0, b"", subject["output_bytes"])
    assert sha256(outcome.stdout).hexdigest() == subject["rust_sha256"]
    assert outcome.stdout == expected
    checks = {"exact": exact}
    fields = [frame[span] for span in field_spans(frame)]
    for name, index, field in (("arch", 4, b"aarch64"), ("os", 5, b"darwin"),
                                ("scope", 4, b""), ("source", 1, fields[1] + b" ")):
        mutation = field_bytes([*fields[:index], field, *fields[index + 1:]])
        checks[name], result = probe(artifact, args, output, name, mutation)
        assert (result.returncode, result.stdout, result.stderr) == (1, b"", b"")
    portable = field_bytes([*fields[:4], b"", b"", *fields[6:]])
    checks["portable"], result = probe(artifact, args, output, "portable", portable)
    assert (result.returncode, result.stdout, result.stderr) == (1, b"", b"")
    for index, name in enumerate(("implementation", "contract", "signature", "builtin", "stdlib"), 1):
        changed = [*args[:index], "0" * 64, *args[index + 1:]]
        checks[name], result = probe(artifact, changed, output, name, frame)
        assert (result.returncode, result.stdout, result.stderr) == (1, b"", b"")
    checks["truncated"], result = probe(artifact, args, output, "truncated", frame[:-1])
    assert (result.returncode, result.stdout, result.stderr) == (1, b"", b"")
    env = {**os.environ, "LD_PRELOAD": str(observer), "LLMLANG_TEST_DENY_BYTES": str(subject["output_bytes"])}
    denied = subprocess.run([artifact, *args], env=env, input=frame, capture_output=True, timeout=15)
    assert (denied.returncode, denied.stdout, denied.stderr) == (2, b"", b"launcher reservation denied\n"), denied
    checks["allocation_denial"] = {"status": denied.returncode, "stdout_size": len(denied.stdout)}
    return checks


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ("server", "tool", "catalog", "helper_receipt", "observer", "output"):
        parser.add_argument(option, type=Path)
    parser.add_argument("--stage0", type=Path)
    parser.add_argument("--previous", type=Path, help="previous exact launcher receipt for a cold comparison")
    parser.add_argument("--callable-body", action="store_true")
    args = parser.parse_args()
    if not __debug__:
        parser.error("the replay requires Python assertions")
    args.output.mkdir()
    replay(args.server.resolve(strict=True), args.tool.resolve(strict=True), args.catalog.resolve(strict=True),
           args.helper_receipt.resolve(strict=True), args.observer.resolve(strict=True), args.output.resolve(strict=True),
           (args.stage0 or args.server.with_name("llmlang-stage0")).resolve(strict=True),
           args.previous.resolve(strict=True) if args.previous else None, args.callable_body)
