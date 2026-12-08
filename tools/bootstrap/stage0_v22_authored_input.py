"""Exercise exact v22 row transport in a LLMLang-authored entry."""

import argparse
import json
import os
from pathlib import Path
import shutil
import sys
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from bootstrap import seed_suite
from bootstrap.native_provider_proof import archive
from bootstrap.stage0_v14_artifacts import REVISIONS, SNAPSHOTS, elf_receipt
from bootstrap.stage0_v14_launcher import pinned_file, receipt, save_receipt
from bootstrap.stage0_v17_launcher import link
from bootstrap.stage0_v21_portable_observer import PROFILES, archive_row, check_observer
from bootstrap_conformance import BootstrapError, Run, digest, executable, input_files, require

PACKAGE = "v22_authored_input"
SHA_IMPL = "b137446b62f21a9bb3cc3685db4ca68ac279238d0839abf611e5cf5e8ec929e9"
SHA_SIGNATURE = '(input: ByteSlice, output: "&mut [U8]") -> Bool'
PLAIN = "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
PROFILE = PROFILES["v22"]
OTHER = PROFILES["v21"]

# The maintained reader's exact SHA-256 function is replayed separately.
ENTRY = r"""{
    if slice::len(args) != @ARGUMENTS@ { return 1; }
@CHECK_PINS@
    let mut stdin = match stdlib::io::stdin() {
        Ok(file) => file,
        Err(_) => return 2,
    };
    let mut input = [0_u8; @READ_BOUND@];
    let mut used: Usize = 0;
    loop {
        match stdlib::io::read(&mut stdin, &mut input[used..]) {
            Ok(Constant_6b3eb99b6c42b13151ac028368e4bf6b4f2629f4e2a5572c55ae49c169a2ff47::Bytes(count)) => {
                used += count as Usize;
                if used == @READ_BOUND@ { return 1; }
            }
            Ok(Constant_6b3eb99b6c42b13151ac028368e4bf6b4f2629f4e2a5572c55ae49c169a2ff47::Eof) => break,
            Err(Constant_1388b92c579697fab97647513904002f7b4e2e13f70940381f8bf22e67f228c7::Interrupted) => continue,
            _ => return 2,
        }
    }
    if used != @ROW_LENGTH@ { return 1; }
    let mut digest = [0_u8; 32];
    if !call("@SHA_IMPL@", "@PLAIN@", &input[..used], &mut digest[..]) { return 1; }
    if &digest[..] != b"@ROW_DIGEST@" { return 1; }
    let mut stdout = match stdlib::io::stdout() {
        Ok(file) => file,
        Err(_) => return 2,
    };
    match stdlib::io::write_all(&mut stdout, &input[..used]) {
        Ok(()) => 0,
        Err(_) => 2,
    }
}"""


def entry_body(invocation):
    checks = "\n".join(f"    if &args[{i}][..] != b{json.dumps(pin)} {{ return 1; }}"
                       for i, pin in enumerate(invocation))
    replacements = {
        "ARGUMENTS": str(len(invocation)), "CHECK_PINS": checks,
        "ROW_LENGTH": str(PROFILE.row_bytes), "READ_BOUND": str(PROFILE.row_bytes + 1),
        "SHA_IMPL": SHA_IMPL, "PLAIN": PLAIN,
        "ROW_DIGEST": "".join(f"\\x{byte:02x}" for byte in bytes.fromhex(PROFILE.fields_sha256)),
    }
    body = ENTRY
    for key, value in replacements.items():
        body = body.replace(f"@{key}@", value)
    return body


def hash_body(run, checkout):
    directory = run.root / "source-reader"
    directory.mkdir()
    package = seed_suite.PACKAGES / "bootstrap_spg_framing"
    archive(run, Path("/usr/bin/git"), checkout, "reader-source", REVISIONS["reader"], directory, (package,))
    rows = json.loads((directory / package / "functions.json").read_bytes())
    row, = (item for item in rows if item["implHash"] == SHA_IMPL)
    signatures = json.loads((directory / package / "function_signatures.json").read_bytes())
    signature, = (item["functionSignatureContent"] for item in signatures
                  if item["functionSignatureHash"] == row["functionSignatureHash"])
    require(row["providedContractHash"] == PLAIN and signature == SHA_SIGNATURE
            and row["arch"] == row["os"] == "", "maintained reader hash row differs")
    return row["canonicalBody"]


def publish(run, checkout, host, body, sha_body):
    sys.path.insert(0, str(checkout / seed_suite.SEED_MANIFEST.parent / "tests"))
    from mcp_e2e import apply_request, local, scope, server, shutdown_suite_daemons

    source_root = run.root / "source"
    deps = {}
    with patch.dict(os.environ, run.environment, clear=True):
        try:
            with server(host, run.root / "publish-state") as client:
                for name in seed_suite.DEPENDENCIES:
                    path = source_root / seed_suite.PACKAGES / name
                    imported = client.call("import_package", {"path": str(path)})
                    require(imported["snapshot_id"] == SNAPSHOTS[name], f"{name}: wrong imported snapshot")
                    deps[name] = imported["version"]
                workspace = client.call("create_package", {"name": PACKAGE, "language_version": "2.5.8.1.1"})
                initial = client.call("apply_change_set", apply_request(
                    workspace["workspace_id"], workspace["revision"], "v22-input-hash", [
                        {"op": "set_version", "version": "1", "expected_version": None},
                        {"op": "put_contract", "id": "plain", "rules": []},
                        *({"op": "pin_dependency", "name": name, "version": deps[name],
                           "expected_version": None} for name in ("builtin", "stdlib")),
                        {"op": "put_function", "id": "sha256", "signature": SHA_SIGNATURE,
                         "canonical_body": sha_body, "provided_contract": local("plain")},
                    ],
                ))
                require(initial["identities"]["sha256"] == SHA_IMPL
                        and initial["identities"]["plain"] == PLAIN, "hash replay changed identity")
                updated = client.call("apply_change_set", apply_request(
                    workspace["workspace_id"], initial["revision"], "v22-input-entry", [
                        {"op": "put_function", "id": "main", "signature": "(args: LaunchArgs) -> ExitStatus",
                         "canonical_body": body, "provided_contract": PLAIN, "arch": "x86_64", "os": "linux"},
                        {"op": "put_interface", "id": "entry", "name": f"{PACKAGE}.main",
                         "public_contract": PLAIN},
                        {"op": "bind", "interface": local("entry"), "implementation": local("main"),
                         "expected_implementation": None, "arch": "x86_64", "os": "linux"},
                    ],
                ))
                published = client.call("commit_workspace", scope(updated))
                material = run.root / "authored-package-source"
                for name in seed_suite.DEPENDENCIES:
                    path = seed_suite.PACKAGES / name
                    shutil.copytree(source_root / path, material / path)
                shutil.copytree(Path(published["package_path"]), material / seed_suite.PACKAGES / PACKAGE)
                return published["snapshot_id"], material, updated["identities"]["main"]
        finally:
            shutdown_suite_daemons()


def verify(args):
    checkout, output = args.checkout.resolve(strict=True), args.output.resolve()
    require(output != checkout and checkout not in output.parents, "output must be outside checkout")
    tool_path = args.tool_receipt.absolute()
    tools = receipt(tool_path, args.tool_receipt_sha256, "adr016-v17-public-source-command-handoff")
    require(tools["revisions"]["reader"]["revision"] == REVISIONS["reader"]
            and tools["revisions"]["seed"]["revision"] == REVISIONS["seed"], "unexpected tool source pins")
    reader = pinned_file(tool_path.with_name("reader"), tools["reader"]["sha256"])
    seed = pinned_file(tool_path.with_name("llmlang-stage0"), tools["stage0"]["sha256"])
    server, rustc, linker, z3 = map(executable, (args.server, args.rustc, args.linker, args.z3))
    host_tools = {str(path): tools["tools"]["sha256"][str(path)] for path in (rustc, linker, z3)}
    host_tools[str(server)] = args.server_sha256
    for path, checksum in host_tools.items():
        pinned_file(Path(path), checksum)
    oracle_path = args.observer_receipt.absolute()
    oracle = receipt(oracle_path, args.observer_receipt_sha256, "adr016-v22-authenticated-field-row-roundtrip")
    require(oracle["source"] == PROFILE.source_pin, "Rust oracle used different source pins")

    run = Run(output, output)
    run.environment.update(Z3=str(z3), RUSTC=str(rustc))
    row, field, ordered, fingerprints = archive_row(run, checkout, reader, PROFILE, OTHER.snapshot)
    invocation = ("observe-fields", PROFILE.snapshot, "bootstrap_scalar", PROFILE.implementation,
                  field["contract"], field["signature"], *ordered)
    require(oracle["invocation"] == list(invocation)
            and oracle["row"] == field | {"bytes": PROFILE.row_bytes}, "Rust oracle row identity differs")
    body = entry_body(invocation)
    (output / "entry-body.txt").write_text(body, encoding="utf-8")
    snapshot, package_source, main = publish(run, checkout, server, body, hash_body(run, checkout))
    authored = output / "authored-bundle"
    seed_suite.write_bundle(authored, package_source, PACKAGE, seed_suite.HOSTED,
                            snapshots=SNAPSHOTS | {PACKAGE: snapshot})
    authored_files = input_files(authored)
    generated = output / "authored.rs"
    run.emit("stage0-authored-input", seed, authored, generated)

    readelf = executable(Path("/usr/bin/readelf"))
    levels = {}
    for level in ("O0", "O3"):
        label = f"authored-v22-input-{level}"
        binary = link(run, rustc, linker, generated, label, int(level[1:]))
        oracle_pin = oracle["levels"][level]["artifact"]
        oracle_binary = pinned_file(Path(oracle_pin["path"]), oracle_pin["sha256"])
        observed = run.command(f"oracle-{level}", oracle_binary, *invocation, stdin_path=row)
        require(observed.stdout == row.read_bytes() and not observed.stderr, f"{level}: Rust oracle differs")
        rejected = check_observer(run, binary, level, row, invocation, OTHER)
        levels[level] = {"authored": elf_receipt(run, readelf, label, binary), "rust_oracle": oracle_pin,
                         "stdout_sha256": digest(output / f"roundtrip-{level}.stdout"), "refused": rejected}
    require(all(input_files(Path(path)) == hashes for path, hashes in fingerprints.items())
            and input_files(authored) == authored_files, "archived source or authored bundle changed")
    pinned_file(tool_path, args.tool_receipt_sha256)
    pinned_file(oracle_path, args.observer_receipt_sha256)
    pinned_file(reader, tools["reader"]["sha256"])
    pinned_file(seed, tools["stage0"]["sha256"])
    for path, checksum in host_tools.items():
        pinned_file(Path(path), checksum)
    return save_receipt(run, "v22-authored-input.json", {
        "scope": "adr016-v22-llmlang-authored-field-framing", "source": PROFILE.source_pin,
        "row": field | {"bytes": PROFILE.row_bytes}, "ordered_dependency_snapshots": list(ordered),
        "maximum_bytes": PROFILE.row_bytes, "overflow_probe_bytes": PROFILE.row_bytes + 1,
        "invocation": list(invocation), "authored_snapshot": snapshot, "authored_entry": main,
        "authored_entry_body_sha256": digest(output / "entry-body.txt"),
        "authored_bundle": authored_files, "emitted_rust_sha256": digest(generated),
        "sha256_source": {"reader_revision": REVISIONS["reader"], "implementation": SHA_IMPL},
        "tool_receipt_sha256": args.tool_receipt_sha256, "stage0_sha256": tools["stage0"]["sha256"],
        "reader_sha256": tools["reader"]["sha256"], "tools": host_tools,
        "rust_oracle_receipt_sha256": args.observer_receipt_sha256, "levels": levels,
    })


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "output", "tool-receipt", "observer-receipt", "server", "rustc", "linker", "z3"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    for name in ("tool-receipt", "observer-receipt", "server"):
        parser.add_argument(f"--{name}-sha256", required=True)
    try:
        print(verify(parser.parse_args()))
    except (AssertionError, BootstrapError, KeyError, OSError, ValueError) as exc:
        parser.exit(1, f"{exc}\n")


if __name__ == "__main__":
    main()
