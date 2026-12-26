"""Localize the active v24 row-projector refusal before changing source spelling."""

import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tempfile

from bootstrap_scalar_call_projection_e2e import field_spans
from bootstrap_scalar_e2e import COMPILER, COMPILER_BINDINGS, PACKAGES
from bootstrap_scalar_own_validator_e2e import observe_functions
from bootstrap_scalar_recursive_emitter_e2e import pins
from bootstrap_scalar_recursive_validator_e2e import VALIDATOR_PROJECTORS
from bootstrap_spg_framing_e2e import historical_package, make_byte_observer
from unified_duplicates_e2e import session


ENTRY = "6f7374deaa5abc549f743537e8cb9065d57a7415e146b1b8e21cf3709d45adf3"
LOWERER = "820eee7cca8e10be85028b7f106b090f6c900b14d29be2d12de7c8e7875b72e1"
STDLIB_ARCHIVE = "8055227a67e51e68cc31ea0679da42cea4d8a70a96dee7938c583da9506f4c1c"
TARGET = "linux-x86_64"


def invoke(artifact, pins, data, status):
    result = subprocess.run([artifact, "project-validator-projector", *pins],
                            input=data, capture_output=True, timeout=10)
    assert (result.returncode, result.stderr) == (status, b""), result
    if status == 1:
        assert result.stdout == b"", result
    return result.stdout


def function_hash(signature_text, body, contract):
    args, result = signature_text.removeprefix("(").split(") -> ")
    parameters = [dict(zip(("name", "type"), parameter.split(": ")))
                  for parameter in args.split(", ")]
    content = {"signature": {"parameters": parameters, "result": result},
               "body": body.decode(), "provided_contract_hash": contract}
    encoded = json.dumps({"key": "llmlang-server-implementation-v1", "content": content},
                         ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()
    return hashlib.sha256(b"llmlang-spg-content/v1\0" + encoded).hexdigest()


def obsolete_pin_closure(functions):
    carriers = {key for key, row in functions.items() if STDLIB_ARCHIVE in row["canonicalBody"]}
    references = {key: set(re.findall(r"\b[0-9a-f]{64}\b", row["canonicalBody"]))
                  for key, row in functions.items()}
    closure = carriers.copy()
    while callers := {key for key, refs in references.items() if refs & closure} - closure:
        closure.update(callers)
    assert len(carriers) == 5 and len(closure) == 9, (carriers, closure)
    return sorted(carriers), sorted(closure)


def check_gate(client):
    imports = {}
    for name in ("builtin", "syscalls", "darwin_io", "stdlib", COMPILER, "bootstrap_spg_framing"):
        imports[name] = client.call("import_package", {"path": str(historical_package(name))})
    snapshot = imports[COMPILER]["snapshot_id"]
    graph = client.call("inspect_spg", {"snapshot_id": snapshot, "mode": "raw"})
    versions = graph["manifest"]["dependencies"]
    assert versions == {name: imports[name]["version"] for name in ("builtin", "stdlib")}
    functions = graph["tables"]["functions"]
    source = functions[COMPILER_BINDINGS[f"{COMPILER}.main"]]["canonicalBody"]
    assert '6 if &args[0][..] == b"project-validator-projector" => 10' in source
    assert f'call("{ENTRY}"' in source
    assert f'call("{LOWERER}"' in functions[ENTRY]["canonicalBody"]

    lowerer = functions[LOWERER]["canonicalBody"]
    gate = re.search(r'if links != b"([a-f0-9]{128})"', lowerer)
    assert gate is not None and lowerer.index("match implementation") > gate.start()
    builtin = imports["builtin"]["snapshot_id"]
    stdlib = imports["stdlib"]["snapshot_id"]
    assert gate[1] == builtin + STDLIB_ARCHIVE
    assert stdlib != STDLIB_ARCHIVE

    row = functions[VALIDATOR_PROJECTORS["row_projector"]]
    row_pins = pins(row)
    observer = make_byte_observer(client, imports["bootstrap_spg_framing"])
    fields = observe_functions(observer, historical_package(COMPILER), {"row": row_pins})["row"]
    id_span, span, *_, signature_span = field_spans(fields)
    body = fields[span]
    assert body == row["canonicalBody"].encode()
    changed = body.replace(b"as Usize", b"as USize", 1)
    assert len(changed) == len(body) and changed != body
    changed_fields = fields[:span.start] + changed + fields[span.stop:]
    signature = fields[signature_span].decode()
    assert (row["arch"], row["os"]) == ("", "")
    assert function_hash(signature, body, row_pins[1]) == row_pins[0]
    new_id = function_hash(signature, changed, row_pins[1])
    assert new_id != row_pins[0]
    rekeyed = changed_fields[:id_span.start] + new_id.encode() + changed_fields[id_span.stop:]

    built = client.call("build_package", {"snapshot_id": snapshot, "target": TARGET, "optimize": False})
    artifact = built["artifact"]
    assert invoke(artifact, row_pins + (builtin, stdlib), fields, 1) == b""
    assert invoke(artifact, row_pins + (builtin, stdlib), changed_fields, 1) == b""

    # Deliberately supply the wrong snapshot for this live native build.
    # A response exposes the stale comparison. It is not a verified build
    # receipt and is never linked or used to authorize a new publication.
    stale = row_pins + (builtin, STDLIB_ARCHIVE)
    diagnosed = invoke(artifact, stale, fields, 0)
    assert re.search(rb"\bfn project_row\(", diagnosed), diagnosed[:160]
    assert invoke(artifact, stale, changed_fields, 1) == b""
    assert invoke(artifact, (new_id, *row_pins[1:], builtin, stdlib), rekeyed, 1) == b""
    assert invoke(artifact, (new_id, *stale[1:]), rekeyed, 1) == b""
    carriers, closure = obsolete_pin_closure(functions)
    return {
        "compiler_snapshot": snapshot, "row": row_pins[0], "lowerer": LOWERER,
        "actual_stdlib": stdlib, "obsolete_stdlib_required_by_gate": STDLIB_ARCHIVE,
        "unpublished_spelling_candidate": new_id,
        "obsolete_pin_carriers": carriers, "metadata_rekey_closure": closure,
        "archival_pin_control_rust_sha256": hashlib.sha256(diagnosed).hexdigest(),
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="llmlang-u149-projector-gate-") as root:
        with session(args.server.resolve(strict=True), Path(root)) as client:
            print(json.dumps(check_gate(client), sort_keys=True))


if __name__ == "__main__":
    main()
