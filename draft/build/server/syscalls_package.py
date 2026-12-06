"""Publish the merged syscalls package from the historical Linux syscall packages.

Reads the checked-in ``draft/packages/linux.syscalls`` (v6.12-6, edition
1.5.7.0.0) and ``draft/packages/linux.syscalls.constants`` (1.0.0, edition
2.5.8.1.1) tables, authors a single ``syscalls`` ``v6.12-6`` package at
edition 2.5.8.1.1 over MCP, commits it into a private state directory, and
copies the published package to ``draft/packages/syscalls``. The migration
is complete: the superseded historical package directories were removed
from the repository and remain recoverable from Git history, so the
``publish`` and ``--dump-mapping`` modes record the original authoring run.

The transfer is 1:1 with two renames and one identity change:

- interfaces ``linux.syscalls.<op>`` become ``syscalls.<op>``;
- constants ``linux.syscalls.constants.LINUX_*`` become ``syscalls.LINUX_*``
  (constant owners must equal the package name);
- the empty function contract, wrapper bodies, and signatures transfer
  unchanged, but contract and signature identities change because their
  content hashes include the language edition.

Modes:

- default: author, verify, commit, and install the package;
- ``--dump-mapping FILE``: author only and write the old-to-new identity
  mapping the syscall contract registry re-key consumes (implementation
  hashes are deterministic, so the mapping is stable across runs);
- ``--rekey FILE``: re-key the package contract source to the merged implementation hashes;
- ``--encode-contracts PROTOC``: encode the package contract artifact from that source;
- ``--check``: verify the installed ``draft/packages/syscalls`` on a fresh
  server (import, snapshot verification, and a pinned consumer workspace).
"""

import argparse
import json
from pathlib import Path
import shutil
import subprocess

from mcp_client import connect


DRAFT = Path(__file__).resolve().parents[2]
EDITION = "2.5.8.1.1"
NAME = "syscalls"
VERSION = "v6.12-6"
LEGACY_WRAPPERS = DRAFT / "packages" / "linux.syscalls"
LEGACY_CONSTANTS = DRAFT / "packages" / "linux.syscalls.constants"
REGISTRY = DRAFT / "packages" / NAME / "syscall_contracts.json"
TARGET = {"arch": "x86_64", "os": "linux"}

README = """\
# Linux syscalls SPG package

The merged Linux x86-64 syscall package combines the historical
`linux.syscalls` wrappers and the `linux.syscalls.constants` literals
into one package: `syscalls` `v6.12-6`, authored at language edition
`2.5.8.1.1` and stored in repository profile `llmlang.spg.tables.v15`. The
superseded historical package directories were removed; their snapshots
remain recoverable from Git history.

Interfaces are named `syscalls.<op>` and constants `syscalls.LINUX_*`; the
package name is the namespace owner of every declaration. The wrapper
bodies, signatures, and the empty provided function contract transfer
unchanged from the historical packages; their content hashes differ because
the edition participates in the contract, signature, and implementation
identities. Each implementation carries `arch: "x86_64", os: "linux"` and
every binding references version `v6.12-6` with the same target.

The function table contains the same 358 native declarations as the
historical package, from the pinned
[archived provider source](https://github.com/aivibeflow/LLMLang/blob/744aaf3f98e357a5375b55a67a538d7295d3608c/packages/linux.syscalls/provider/src/native.llmlang),
each `canonicalBody` a call to `builtin::syscall`. The
manifest pins [builtin](../builtin/README.md) `0.3.5`. The `stackless`,
`restorer`, and `kernel` entries remain unbound because they use dedicated
continuation profiles. The 355 unsafe interfaces bind directly to those
implementations; during lowering, the server converts typed operands to ABI
words and fills unused slots with zeros.

## Constants

| Name | Type | Value |
| --- | --- | --- |
| `syscalls.LINUX_AT_FDCWD` | `I32` | `-100` |
| `syscalls.LINUX_O_CLOEXEC` | `I32` | `0o2000000` |
| `syscalls.LINUX_O_NONBLOCK` | `I32` | `0o4000` |
| `syscalls.LINUX_O_NOCTTY` | `I32` | `0o400` |
| `syscalls.LINUX_CREATION_MODE` | `U16` | `0o666` |

`LINUX_CREATION_MODE` applies when a consumer creates a file, subject to
the process umask.

Import `builtin` before importing or building this package through MCP.
Imports and builds report `unchecked`. Open a workspace and use
`verify_workspace` for the reachable call and assumption evidence. The
recorded syscall boundaries are part of the package in
`syscall_contracts.pb`. The digest in `package.json` binds that artifact
to the snapshot. [syscall_contracts.json](syscall_contracts.json) is the
editable source for the artifact. The server verifies the digest before
using the artifact from the selected package version.

## Recorded syscall boundaries

The registry contains 358 records for the exact Linux v6.12 x86-64 wrapper
and primitive pins. Each declaration describes the raw ABI, applicable
conditions, ordinary and exceptional results, and observable effects. Its
clauses link to immutable source sections or lines. The registry uses
native dispatch with no tracing, emulation, or filtering that substitutes
arguments or results. Where a syscall has separate libc or POSIX
semantics, the recorded contract describes the Linux syscall.

| Result and control class | Wrappers | Examples |
| --- | ---: | --- |
| Value ranges | 328 | Status, identities, descriptors, addresses, signed time and I/O counts |
| Dependent byte counts | 5 | `read`, `write`, `pread64`, `pwrite64`, `getrandom` |
| Command profiles | 11 | `fcntl`, `ioctl`, `futex`, `seccomp`, `io_uring_register` |
| Context-dependent transfer | 4 | `clone`, `clone3`, `reboot`, `restart_syscall` |
| Dedicated continuation modes | 3 | `rt_sigreturn`, `vfork`, `uretprobe` |
| Error-only normal returns | 2 | `pause`, `rt_sigsuspend` |
| Successful image replacement | 2 | `execve`, `execveat` |
| Thread or process termination | 2 | `exit`, `exit_group` |
| Parent and child continuations | 1 | `fork` |
| **Total** | **358** | |

The primary sources are [Linux man-pages 5.13](https://github.com/mkerrisk/man-pages/tree/091fbf1fef4808f0ccfe0ff8c333aedf833b8782),
[6.12](https://git.kernel.org/pub/scm/docs/man-pages/man-pages.git/tree/?id=0b390e80034f9e134560309840fc4053196523f9)
and [6.18](https://git.kernel.org/pub/scm/docs/man-pages/man-pages.git/tree/?id=66d786852379759d22c891d70ff9311d9f193fdc),
and the [v6.12 kernel documentation and UAPI](https://github.com/torvalds/linux/tree/adc218676eef25575469234709c2d87185ca223a).
The newer manual is used with v6.12 availability and ABI constraints.
The async I/O entries also use
[libaio 0.3.113-8](https://sources.debian.org/src/libaio/0.3.113-8/man/io_getevents.3/#L64)
and [liburing 2.8](https://github.com/axboe/liburing/tree/80272cbeb42bcd0b39a75685a50b0009b77cd380/man).
The accepted upstream declaration for `process_mrelease` is in its
[introduction commit](https://github.com/torvalds/linux/commit/884a7e5964e06ed93c7771c0d7cf19c09a8946f1#:~:text=DESCRIPTION).
The registry records source discrepancies, including the
`io_cancel` completion path, `brk` interruption, native `clone`
argument order and `move_mount` automount flags.

Check the current package and registry with:

```sh
python -B draft/build/server/tests/syscall_coverage.py
```

The inventory check rejects missing records, duplicates, invalid
continuation profiles and stale wrapper or primitive pins. The
[native MCP test](../../build/server/tests/native_build_e2e.py) also
resolves the actual SPG dumps, checks that all 358 report `ASSUMED`
and compares the returned entries to the registry. Revocation and
wrong-mode controls check that a bad record cannot authorize proof.

The report links each syscall declaration to the exact resolved raw
primitive. Normal-return interval checks can establish compatibility
under that assumption, including the ordinary errno interval where
applicable. They do not establish caller argument premises, prove
observable effects, or establish liveness. Command profiles apply to the
listed object and command combinations. Other combinations are
unsupported for verification. The dedicated continuation declarations
record the native kernel behavior and the generic adapter's lack of
dispatch support. Kernel, compiler and adapter conformance remain
assumptions. See [ADR-059](../../adr/059-linux-syscall-result-domains.md).

The package is authored through MCP.
[Source publisher](../../build/server/syscalls_package.py)
"""


def read_rows(package: Path, table: str):
    return json.loads((package / f"{table}.json").read_text())


def literal(constant):
    declaration = constant["canonicalDeclaration"]
    assert set(declaration) == {"literal"}, declaration
    literal = declaration["literal"]
    value = literal.get("signedValue", literal.get("unsignedValue"))
    return literal["type"], value


def legacy_contract_rules():
    """Return the rule payload of the single historical function contract."""
    contracts = read_rows(LEGACY_WRAPPERS, "contracts")
    assert len(contracts) == 1 and contracts[0]["contractKind"] == "function", contracts
    contract_hash = contracts[0]["contractHash"]
    rules = [
        {key: value for key, value in rule.items() if key != "contractHash"}
        for rule in read_rows(LEGACY_WRAPPERS, "contract_rules")
        if rule.get("contractHash") == contract_hash
    ]
    return contract_hash, rules


def table_names(rows, field):
    return {row[field] for row in rows}


def legacy_tables():
    functions = read_rows(LEGACY_WRAPPERS, "functions")
    signatures = {
        row["functionSignatureHash"]: row["functionSignatureContent"]
        for row in read_rows(LEGACY_WRAPPERS, "function_signatures")
    }
    interfaces = read_rows(LEGACY_WRAPPERS, "interfaces")
    bindings = read_rows(LEGACY_WRAPPERS, "bindings")
    contract_hash, rules = legacy_contract_rules()
    for row in functions:
        assert row["providedContractHash"] == contract_hash, row["implHash"]
        assert row["functionSignatureHash"] in signatures, row["implHash"]
        assert (row["arch"], row["os"]) == (TARGET["arch"], TARGET["os"]), row["implHash"]
    for row in interfaces:
        assert row["publicContractHash"] == contract_hash, row["name"]
        assert row["name"].startswith("linux.syscalls."), row["name"]
    bound = {row["implHash"] for row in bindings}
    for row in bindings:
        assert row["implHash"] in table_names(functions, "implHash"), row
        assert row["interfaceHash"] in table_names(interfaces, "interfaceHash"), row
        assert (row["arch"], row["os"]) == (TARGET["arch"], TARGET["os"]), row
    unbound = table_names(functions, "implHash") - bound
    assert len(unbound) == 3, sorted(unbound)
    constants = read_rows(LEGACY_CONSTANTS, "constants")
    for row in constants:
        assert row["name"].startswith("linux.syscalls.constants."), row["name"]
    return functions, signatures, interfaces, bindings, rules, constants


def rename_interface(name: str) -> str:
    owner, _, operation = name.partition(".")
    assert owner == "linux" and operation.startswith("syscalls."), name
    return f"{NAME}.{operation.partition('.')[2]}"


def rename_constant(name: str) -> str:
    prefix = "linux.syscalls.constants."
    assert name.startswith(prefix), name
    return f"{NAME}.{name[len(prefix):]}"


def declarations():
    functions, signatures, interfaces, bindings, rules, constants = legacy_tables()
    function_ids = {row["implHash"]: f"fn_{row['implHash']}" for row in functions}
    interface_ids = {row["interfaceHash"]: f"if_{row['interfaceHash']}" for row in interfaces}
    operations = [
        {"op": "set_version", "version": VERSION, "expected_version": None},
        {"op": "pin_dependency", "name": "builtin", "version": "0.3.5", "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": rules},
    ]
    operations.extend(
        {"op": "put_constant", "id": f"const_{row['name']}", "name": rename_constant(row["name"]),
         "type": kind, "value": value}
        for row, (kind, value) in ((row, literal(row)) for row in constants)
    )
    operations.extend(
        {"op": "put_function", "id": function_ids[row["implHash"]],
         "signature": signatures[row["functionSignatureHash"]],
         "canonical_body": row["canonicalBody"],
         "provided_contract": {"local": "plain"}, **TARGET}
        for row in functions
    )
    operations.extend(
        {"op": "put_interface", "id": interface_ids[row["interfaceHash"]],
         "name": rename_interface(row["name"]), "public_contract": {"local": "plain"}}
        for row in interfaces
    )
    operations.extend(
        {"op": "bind", "interface": {"local": interface_ids[row["interfaceHash"]]},
         "implementation": {"local": function_ids[row["implHash"]]},
         "expected_implementation": None, "arch": row["arch"], "os": row["os"]}
        for row in bindings
    )
    return operations, functions


class ToolError(RuntimeError):
    """An MCP tool reply with isError, carrying the structured server error."""

    def __init__(self, name, error):
        super().__init__(f"{name}: {error}")
        self.name = name
        self.error = error


def call(client, name, arguments):
    reply = client.call_tool(name, arguments)
    result = json.loads(reply["content"][0]["text"])
    if reply.get("isError"):
        raise ToolError(name, result)
    return result


def install(published: Path, destination: Path):
    """Copy the published package, including the verification evidence blobs.

    ``verification_runs`` reference ``verification/<sha256>.json`` blobs next
    to the tables; ``import_package`` validates and copies them, so the
    checked-in package must carry the directory for consumers to import.
    """
    destination.mkdir(parents=True, exist_ok=True)
    copied = []
    for path in sorted(published.rglob("*")):
        if path.is_file():
            target = destination / path.relative_to(published)
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(path, target)
            copied.append(str(path.relative_to(published)))
    (destination / ".gitattributes").write_text("*.dump binary\n")
    (destination / "README.md").write_text(README)
    return copied


def publish(client):
    builtin = call(client, "import_package", {"path": str(DRAFT / "packages" / "builtin")})
    assert builtin["version"] == "0.3.5", builtin
    workspace = call(client, "create_package", {"name": NAME, "language_version": EDITION})
    operations, functions = declarations()
    applied = call(client, "apply_change_set", {
        "workspace_id": workspace["workspace_id"], "expected_revision": workspace["revision"],
        "idempotency_key": f"{NAME}-{VERSION}", "operations": operations,
    })
    revision = applied["revision"]
    verification = call(client, "verify_workspace", {
        "workspace_id": workspace["workspace_id"], "expected_revision": revision,
    })
    report = verification["report"]["report"]
    print(json.dumps({"verify_status": report.get("status"),
                      "ok": verification["report"].get("ok")}, indent=2))
    try:
        committed = call(client, "commit_workspace", {
            "workspace_id": workspace["workspace_id"], "expected_revision": revision,
        })
    except ToolError as failure:
        diagnose(failure, functions, applied)
        raise SystemExit(2)
    published = Path(committed["package_path"])
    copied = install(published, DRAFT / "packages" / NAME)
    summarize(committed, copied, functions, applied)
    return committed


def diagnose(failure, legacy_functions, applied):
    """Print the exact commit refusal for the operator to act on."""
    error = failure.error
    failures = error.get("verification", {}).get("failures", [])
    reasons = {}
    for row in failures:
        key = (row.get("kind"), row.get("evidence", {}).get("reason"))
        reasons[key] = reasons.get(key, 0) + 1
    identities = applied.get("identities", {})
    examples = [{"old_implHash": row["implHash"],
                 "new_implHash": identities.get(f"fn_{row['implHash']}")}
                for row in legacy_functions[:5]]
    print(json.dumps({
        "commit_refused": {"code": error.get("code"), "message": error.get("message")},
        "failure_kinds_and_reasons": {f"{kind}: {reason}": count
                                      for (kind, reason), count in sorted(reasons.items())},
        "impl_hash_examples": examples,
        "note": ("the original publication used a historical server; the current "
                 "server requires a trusted contract artifact attached to the package snapshot"),
    }, indent=2))


def summarize(committed, copied, legacy_functions, applied):
    package = DRAFT / "packages" / NAME
    summary = {
        "snapshot_id": committed["snapshot_id"],
        "package_path": committed.get("package_path"),
        "copied_files": copied,
        "versions.json": json.loads((package / "versions.json").read_text()),
        "counts": {table: len(read_rows(package, table))
                   for table in ("bindings", "contracts", "contract_rules", "constants",
                                 "function_signatures", "functions", "interfaces",
                                 "verification_obligations", "verification_runs")},
    }
    identities = applied.get("identities", {})
    examples = []
    for row in legacy_functions[:5]:
        new = identities.get(f"fn_{row['implHash']}")
        if new:
            examples.append({"old_implHash": row["implHash"], "new_implHash": new})
    summary["impl_hash_examples"] = examples
    print(json.dumps(summary, indent=2))


def smoke(client, packages_root):
    """Import builtin and the published syscalls package into a fresh server."""
    builtin = call(client, "import_package", {"path": str(packages_root / "builtin")})
    imported = call(client, "import_package", {"path": str(packages_root / NAME)})
    print(json.dumps({"imported": {"name": imported.get("name"), "version": imported["version"],
                                   "snapshot_id": imported["snapshot_id"]}}, indent=2))
    workspace = call(client, "open_workspace", {"snapshot_id": imported["snapshot_id"]})
    verification = call(client, "verify_workspace", {
        "workspace_id": workspace["workspace_id"], "expected_revision": workspace["revision"],
    })
    report = verification["report"]
    print(json.dumps({"snapshot_verify": {"status": report["report"].get("status"),
                                          "ok": report.get("ok"),
                                          "primitive_boundaries": len(
                                              report["report"].get("primitive_boundaries", []))}},
                     indent=2))
    workspace = call(client, "create_package", {"name": f"{NAME}-consumer", "language_version": EDITION})
    applied = call(client, "apply_change_set", {
        "workspace_id": workspace["workspace_id"], "expected_revision": workspace["revision"],
        "idempotency_key": f"{NAME}-consumer-smoke",
        "operations": [
            {"op": "set_version", "version": "0.1.0", "expected_version": None},
            {"op": "pin_dependency", "name": "builtin", "version": builtin["version"], "expected_version": None},
            {"op": "pin_dependency", "name": NAME, "version": imported["version"],
             "expected_version": None},
        ],
    })
    verification = call(client, "verify_workspace", {
        "workspace_id": workspace["workspace_id"], "expected_revision": applied["revision"],
    })
    report = verification["report"]
    print(json.dumps({"consumer_verify": {"status": report["report"].get("status"),
                                          "ok": report.get("ok")}}, indent=2))


def dump_mapping(client, destination: Path):
    """Author the workspace and write the registry re-key mapping.

    Implementation identities are content hashes of signature, body, provided
    contract, and target, so they are deterministic across state directories.
    The verify failures of the pre-rekey server carry the same new hashes and
    serve as the independent cross-check.
    """
    builtin = call(client, "import_package", {"path": str(DRAFT / "packages" / "builtin")})
    assert builtin["version"] == "0.3.5", builtin
    workspace = call(client, "create_package", {"name": NAME, "language_version": EDITION})
    operations, _ = declarations()
    applied = call(client, "apply_change_set", {
        "workspace_id": workspace["workspace_id"], "expected_revision": workspace["revision"],
        "idempotency_key": f"{NAME}-{VERSION}", "operations": operations,
    })
    identities = applied.get("identities", {})
    mapping = {row["implHash"]: identities[f"fn_{row['implHash']}"]
               for row in read_rows(LEGACY_WRAPPERS, "functions")}
    old_contract, _ = legacy_contract_rules()
    new_contract = identities["plain"]
    operations_by_interface = {}
    interfaces = {row["interfaceHash"]: rename_interface(row["name"])
                  for row in read_rows(LEGACY_WRAPPERS, "interfaces")}
    for row in read_rows(LEGACY_WRAPPERS, "bindings"):
        operations_by_interface[mapping[row["implHash"]]] = interfaces[row["interfaceHash"]]
    verification = call(client, "verify_workspace", {
        "workspace_id": workspace["workspace_id"], "expected_revision": applied["revision"],
    })
    failures = verification["failures"]
    checked = [row["evidence"]["implementation_hash"] for row in failures]
    assert sorted(checked) == sorted(mapping.values()), (
        f"verify failures cover {len(checked)} of {len(mapping)} new wrappers")
    dump = {
        "edition": EDITION,
        "old_contract_hash": old_contract,
        "new_contract_hash": new_contract,
        "impl_hashes": mapping,
        "new_interface_names": operations_by_interface,
    }
    destination.write_text(json.dumps(dump, indent=2, sort_keys=True) + "\n")
    print(json.dumps({"dumped": str(destination), "wrappers": len(mapping),
                      "old_contract_hash": old_contract, "new_contract_hash": new_contract,
                      "verify_failures_cross_checked": len(checked)}, indent=2))


def rekey(mapping_path: Path):
    """Re-key the syscall contract registry to the merged package's identities.

    Only the wrapper map keys and each record's ``provided_contract_hash``
    change; the recorded contract prose, sources, outcomes, effects, and the
    primitive pins (builtin stays at its own edition) transfer 1:1.
    """
    dump = json.loads(mapping_path.read_text())
    mapping = dump["impl_hashes"]
    old_contract = dump["old_contract_hash"]
    new_contract = dump["new_contract_hash"]
    registry = json.loads(REGISTRY.read_text(), object_pairs_hook=dict)
    wrappers = registry["wrappers"]
    assert set(wrappers) == set(mapping), (
        f"registry keys {len(wrappers)} vs mapping keys {len(mapping)}")
    rekeyed = {}
    for old_impl, entry in wrappers.items():
        assert entry["provided_contract_hash"] == old_contract, old_impl
        new_impl = mapping[old_impl]
        transferred = dict(entry)
        transferred["provided_contract_hash"] = new_contract
        rekeyed[new_impl] = transferred
    assert len(rekeyed) == len(wrappers) == 358, (len(rekeyed), len(wrappers))
    transferred = {
        "schema": registry["schema"], "kernel_commit": registry["kernel_commit"],
        "assumptions": registry["assumptions"],
        "abi_call_sources": registry["abi_call_sources"],
        "abi_error_sources": registry["abi_error_sources"],
        "wrappers": dict(sorted(rekeyed.items())),
    }
    REGISTRY.write_text(json.dumps(transferred, indent=2) + "\n")
    print(json.dumps({"rekeyed": str(REGISTRY), "wrappers": len(rekeyed),
                      "old_contract_hash": old_contract, "new_contract_hash": new_contract},
                     indent=2))


def encode_contracts(protoc):
    """Encode the package's typed Protobuf contract artifact."""
    # The contract source uses tagged JSON declarations. Translate its maps
    # and the two variant fields to their Protobuf text-format representation.
    def fields(row):
        for name, value in sorted(row.items()):
            if isinstance(value, dict) and name in ("wrappers", "commands", "legacy_builtin_implementations"):
                items = [{"key": key, "value": item} for key, item in sorted(value.items())]
            else:
                items = value if isinstance(value, list) else [value]
            for item in items:
                if isinstance(item, dict):
                    yield f"{name} {{ " + " ".join(fields(item)) + " }"
                else:
                    yield f"{name}: {json.dumps(item, ensure_ascii=False)}"

    registry = json.loads(REGISTRY.read_text(encoding="utf-8"))
    for implementation, entry in registry["wrappers"].items():
        state = entry.pop("state")
        if state == "recorded" and isinstance(entry["outcome"].get("mode"), dict):
            entry["outcome"]["continuation"] = entry["outcome"].pop("mode")
        registry["wrappers"][implementation] = {state: entry}
    schema = DRAFT / "build/library/proto/syscall_contracts.proto"
    artifact = subprocess.run(
        [protoc, f"--proto_path={schema.parent}", "--deterministic_output",
         "--encode=llmlang.spg.syscalls.v1.Registry", str(schema)],
        input="\n".join(fields(registry)).encode(), stdout=subprocess.PIPE, check=True,
    ).stdout
    REGISTRY.with_suffix(".pb").write_bytes(artifact)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server", type=Path)
    parser.add_argument("--state-dir", type=Path)
    parser.add_argument("--check", action="store_true",
                        help="verify the published draft/packages/syscalls on a fresh server")
    parser.add_argument("--dump-mapping", type=Path,
                        help="author only, then write the registry re-key mapping to FILE")
    parser.add_argument("--rekey", type=Path,
                        help="re-key the package contract source from FILE")
    parser.add_argument("--encode-contracts", help="protoc executable used to encode the package contract artifact")
    parser.add_argument("--timeout", type=float, default=900)
    args = parser.parse_args()
    if args.rekey:
        rekey(args.rekey)
        return
    if args.encode_contracts:
        encode_contracts(args.encode_contracts)
        return
    if not args.server or not args.state_dir:
        parser.error("--server and --state-dir are required for MCP operations")
    with connect([args.server, "--state-dir", args.state_dir],
                 timeout=args.timeout) as client:
        if args.check:
            smoke(client, DRAFT / "packages")
        elif args.dump_mapping:
            dump_mapping(client, args.dump_mapping)
        else:
            publish(client)


if __name__ == "__main__":
    main()
