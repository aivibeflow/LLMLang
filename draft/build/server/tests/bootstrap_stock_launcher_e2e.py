"""Check the exact stock launcher command continuation through cold MCP authoring."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import re
from tempfile import TemporaryDirectory

from bootstrap_current_frame_preflight_e2e import COMPILER, EMPTY, RUN_FRAME, TARGET, stock_launcher
from bootstrap_first_block_validator_leaves_e2e import restore
from bootstrap_ordinary_run_frame_e2e import FRAME, inspect
from bootstrap_ordinary_validator_boundary_e2e import refuse_edit
from unified_duplicates_e2e import session
from unified_first_block_e2e import open_workspace, package_tables
from unified_size_spelling_e2e import local, public_function


def operations(signature, source):
    definition, interface, binding = public_function(COMPILER, "main", signature, source)
    return [{**definition, "provided_contract": EMPTY, **TARGET},
            {**interface, "public_contract": EMPTY}, {**binding, **TARGET},
            {"op": "set_entry_point", "implementation": local("main"), "expected_implementation": None}]


def replay(client, catalog, base, archive, captured):
    assert client.call("inspect_spg", {})["packages"] == []
    published = captured["publication"]
    implementation = captured["row"]["implHash"]
    restore(client, catalog, base, owner=(archive, published))
    assert inspect(client, implementation) == captured["row"]
    owner = package_tables(client, COMPILER)
    _, signature, source = stock_launcher()
    workspace = open_workspace(client, COMPILER)
    old_binding = refuse_edit(client, workspace, "stale-frame-binding-edit", [{
        "op": "unbind", "name": FRAME, "expected_implementation": RUN_FRAME, **TARGET,
    }], "export binding: expected")
    assert old_binding["code"] == "Conflict" and implementation in old_binding["message"]
    for name, old, new, reason in (
        ("stale-frame", f"{COMPILER}::run_frame()", f'call("{RUN_FRAME}", "{EMPTY}")',
         "archived run_frame is not the selected ordinary Linux binding"),
        ("changed-argument-arity", '6 if &args[0][..] == b"project-projector"',
         '5 if &args[0][..] == b"project-projector"', "ordered LaunchArgs dispatch"),
        ("changed-loop-offset", "argument: USize = 4", "argument: USize = 3",
         "changed ordered command dispatch, ownership or exits"),
        ("changed-loop-rank", "argument += 1", "argument += 2",
         "changed ordered command dispatch, ownership or exits"),
        ("changed-projector-selector", "mode == 10 || mode == 11 || portable_leaf",
         "mode == 10 || portable_leaf || mode == 9", "changed ordered command dispatch, ownership or exits"),
        ("released-input-before-projector", "let no_callee = 255_u8",
         "drop(input); let no_callee = 255_u8", "changed ordered command dispatch, ownership or exits"),
        ("changed-write-loan", "& mut stdout", "& stdout",
         "changed ordered command dispatch, ownership or exits"),
        ("changed-write-status", "Ok (()) => 0 , Err (_) => 2", "Ok (()) => 0 , Err (_) => 0",
         "changed ordered command dispatch, ownership or exits"),
    ):
        assert old in source, name
        refuse_edit(client, workspace, name, operations(signature, source.replace(old, new, 1)), reason)

    refusal = refuse_edit(client, workspace, "exact-stock-launcher", operations(signature, source),
                          "compiler launcher requires verified command continuation and run_frame")
    receive = refusal["verification"]["compiler_launcher_receive"]
    assert receive["frame_reference"]["qualified_interface"] == FRAME
    command = receive["command_continuation"]
    assert command["status"] == "CHECKED_SOURCE_AND_LINK_BOUNDS"
    frame = command["frame_publication"]
    assert frame["status"] == "CHECKED_LINKED_RUST", frame
    assert frame["implementation_hash"] == implementation
    subject = captured["evidence"]["subject"]
    for field in ("body_hash", "named_record_digest", "rust_sha256"):
        assert frame[field] == subject[field], (field, frame[field], subject[field])
    assert frame["publication_inputs"] == {key: published[key] for key in ("version_hash", "imports")}
    io = command["io_providers"]
    assert io == captured["evidence"]["subject"]["providers"]
    assert receive["provider_evidence"]["cleanup"] == io["cleanup"]
    assert [row["link_bytes_on_success"] for row in command["modes"]] == [
        0, 0, 0, 0, 256, 256, 512, 128, 64, 128, 128, 128,
    ]
    assert command["file_scope"] == {
        "unknown_command_mode_zero_or_stdin_failure": [],
        "full_buffer_or_read_error": ["input"],
        "link_pin_refusal_or_empty_projection": ["input"],
        "stdout_acquisition_failure": ["input"],
        "write_exit": ["stdout", "input"],
    }
    providers = command["vector_providers"]
    assert [provider["status"] for provider in providers] == ["CHECKED_CONDITIONAL"] * 2, providers
    assert [provider["call"]["callee_impl_hash"] for provider in providers] == [
        "2586a4057dfe353139650e34f95ac01cb28ed18d4efc279fd853a9e82444f628",
        "9293088e7264fc9ac352b2c2a434e5e315c3ec8c8baec69b9550939b5456e6fc",
    ]
    pins = list(dict.fromkeys(re.findall(r'\bcall\s*\(\s*"([a-f0-9]{64})"', source)))
    assert len(pins) == 6 and all(pin not in owner["functions"] for pin in pins)
    assert [row["reference"]["impl_hash"] for row in command["projectors"]] == pins
    assert all(row["status"] == "MISSING_UNIFIED_PROVIDER" for row in command["projectors"])
    assert command["first_unresolved_projector"]["reference"]["impl_hash"].startswith("6f7374de")
    assert command["first_unresolved_command_path"] == {
        "path": "/body/statements/9/initializer/then/3/body/2",
        "obligation": "checked reservation or sufficient writable capacity for each link append and observable allocation error",
    }
    assert package_tables(client, COMPILER) == owner
    return command


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("first_block", type=Path)
    parser.add_argument("frame_capture", type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("the replay requires Python assertions")
    server, catalog, capture = (path.resolve(strict=True) for path in
                                (args.server, args.first_block, args.frame_capture))
    captured = json.loads((capture / "frame.json").read_text())
    archive = capture / "archive" / "checkout" / COMPILER
    base = json.loads((catalog / "replay.json").read_text())
    with TemporaryDirectory(prefix="stock-launcher-") as directory:
        def check(backend):
            with session(server, Path(directory) / backend, backend, shutdown_timeout=60) as client:
                command = replay(client, catalog, base, archive, captured)
            print(f"{backend}: stock launcher continuation refused after checking exact providers", flush=True)
            return command

        with ThreadPoolExecutor(max_workers=2) as pool:
            file, sqlite = pool.map(check, ("file", "sqlite"))
        assert file == sqlite
    print(json.dumps(file, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
