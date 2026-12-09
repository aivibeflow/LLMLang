"""Exercise the authored v24 exporter on the exact renamed package directory."""

import argparse
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
import re
import subprocess
import tarfile

from bootstrap.hello_world_fields import authoritative, literal
from bootstrap_conformance import digest, executable, require
from v24_own_package import DEPENDENCIES, PLAIN, split_fields
from v24_spg_export import (EXPECTED_AUTHORITY, FILE_BOUND, HISTORICAL_REWRITER, POLICY_IMPLEMENTATION,
                            authority)


SOURCE = "d41a2a0e7d795b2bf4f58f38e0e5180cc56f96e6"
TREE = "d33032e15c332eab2015444062264a845bce3c1f"
PACKAGE = "bootstrap_rust_compiller"
SNAPSHOT = "44ad59677d62690155e6b20e7fcd61eaabb58a4d75bc6b5222f30662cb7e5d81"
BINDINGS = {
    PACKAGE + ".main": "217293a4911d3d5bcfe8c4a41fb16c094b2bee96d389962f8b321f7a29d733ac",
    PACKAGE + ".run_frame": "55968948544817feadaeddee8153768c8cfa004bdd3e35ba8aefce0b8b4d9c45",
}
NAME = "bootstrap_v24_renamed_export"
INTERFACE = NAME + ".project"
SIGNATURE = "(input: ByteSlice) -> ByteVec"
SUPPORT = "tools/bootstrap"
AUTHORITY = "470c61c63ae543cf529ed3ddefb84ea0574477f988df888d63879b2e05f9db0d"
FRAME_SET = "f914bb399af750e887d9bb1539837ef066622d3d334523210c8daebb2e1d45d4"


def command(*argv, status=0, env=None):
    result = subprocess.run(argv, stdin=subprocess.DEVNULL, capture_output=True, env=env, timeout=120)
    require(result.returncode == status,
            f"{Path(argv[0]).name}: expected status {status}, got {result.returncode}: {result.stderr!r}")
    return result


def prepare(checkout, output):
    require(command("git", "-C", checkout, "rev-parse", SOURCE + "^{tree}").stdout.strip().decode() == TREE,
            "wrong immutable source tree")
    paths = [f"draft/packages/{name}" for name in (PACKAGE, *DEPENDENCIES)]
    paths += [f"{SUPPORT}/v24-spg-export-spg/functions.json", f"{SUPPORT}/v24_spg_export_io.rs"]
    archive = command("git", "-C", checkout, "archive", SOURCE, *paths).stdout
    with tarfile.open(fileobj=BytesIO(archive)) as tar:
        tar.extractall(output, filter="data")
    bundle = output / "draft/packages"
    for name, snapshot in {PACKAGE: SNAPSHOT, **DEPENDENCIES}.items():
        metadata = json.loads((bundle / name / "package.json").read_bytes())
        require((metadata["name"], metadata["snapshot_id"]) == (name, snapshot), f"wrong {name} package")
    package = bundle / PACKAGE
    require(json.loads((package / "package.json").read_bytes())["selection"] ==
            {"version": "24", "entry_point": None}, "wrong compiler release")
    interfaces = {row["interfaceHash"]: row["name"]
                  for row in json.loads((package / "interfaces.json").read_bytes())}
    rows = json.loads((package / "bindings.json").read_bytes())
    require(len(rows) == len(BINDINGS) and all((row["arch"], row["os"]) == ("x86_64", "linux") for row in rows)
            and {interfaces[row["interfaceHash"]]: row["implHash"] for row in rows} == BINDINGS,
            "wrong compiler Linux bindings")
    catalog = bundle / "stage0-bundle.json"
    catalog.write_text(json.dumps({
        "profile": "llmlang.stage0.linux-x86_64.v1",
        "package": {"path": PACKAGE, "snapshot_id": SNAPSHOT},
        "dependencies": [{"path": name, "snapshot_id": pin} for name, pin in DEPENDENCIES.items()],
    }, separators=(",", ":")) + "\n")
    files = [catalog, *(path for name in (PACKAGE, *DEPENDENCIES) for path in authoritative(bundle / name))]
    require(len(files) == 129, "wrong authority inventory")
    return bundle, files


def replace_once(body, old, new):
    require(body.count(old) == 1, "historic exporter profile has changed")
    return body.replace(old, new, 1)


def profile(output, pin):
    rows = json.loads((output / SUPPORT / "v24-spg-export-spg/functions.json").read_bytes())
    require(len(rows) == 1 and rows[0]["implHash"] == POLICY_IMPLEMENTATION, "wrong authored exporter source")
    body = rows[0]["canonicalBody"]
    body = replace_once(body, 'b"47fd0c59cb6e8a05cbea26e5ec116c4e76543cc82e5d6390ac69317f8ba93f37"',
                        f'b"{SNAPSHOT}"')
    body = replace_once(body, 'b"bootstrap_scalar"', f'b"{PACKAGE}"')
    return replace_once(body, literal(bytes.fromhex(EXPECTED_AUTHORITY)), literal(bytes.fromhex(pin)))


def references(package):
    rows = json.loads((package / "functions.json").read_bytes())
    signatures = {row["functionSignatureHash"]: row["functionSignatureContent"]
                  for row in json.loads((package / "function_signatures.json").read_bytes())}
    result = {}
    for row in rows:
        identity = row["implHash"]
        if identity == HISTORICAL_REWRITER:
            continue
        signature = row["functionSignatureHash"]
        result[identity] = tuple(s.encode() for s in (
            identity, row["canonicalBody"], row["providedContractHash"], signature,
            row["arch"], row["os"], signature, signatures[signature],
        ))
    require(len(rows) == 33 and len(result) == 32 and set(BINDINGS.values()) <= result.keys(),
            "wrong function inventory")
    return result


def publish(args, bundle, body):
    from mcp_e2e import apply_request, local, scope, server, shutdown_suite_daemons

    try:
        with server(args.server, args.output / "daemon") as c:
            for name, pin in DEPENDENCIES.items():
                receipt = c.call("import_package", {"path": str(bundle / name)})
                require(receipt["snapshot_id"] == pin, f"MCP imported different {name}")
            own = c.call("import_package", {"path": str(bundle / PACKAGE)})
            require(own["snapshot_id"] == SNAPSHOT, "MCP imported a different compiler")
            workspace = c.call("create_package", {"name": NAME, "language_version": "2.5.8.1.1"})
            revision = c.call("apply_change_set", apply_request(workspace["workspace_id"], workspace["revision"],
                "publish-pinned-exporter", [
                    {"op": "set_version", "version": "1", "expected_version": None},
                    {"op": "pin_dependency", "name": "builtin", "version": "0.4.32", "expected_version": None},
                    {"op": "pin_dependency", "name": "stdlib", "version": "0.9.41", "expected_version": None},
                    {"op": "put_contract", "id": "plain", "rules": []},
                    {"op": "put_function", "id": "module", "signature": SIGNATURE,
                     "canonical_body": body, "provided_contract": local("plain")},
                    {"op": "put_interface", "id": "api", "name": INTERFACE, "public_contract": local("plain")},
                    {"op": "bind", "interface": local("api"), "implementation": local("module"),
                     "expected_implementation": None},
                ]))
            published = c.call("commit_workspace", scope(revision))
            pkg = Path(published["package_path"])
            row, = json.loads((pkg / "functions.json").read_bytes())
            require(row["canonicalBody"] == body and row["providedContractHash"] == PLAIN,
                    "MCP publication changed the profiled authored body")
            for level in (0, 3):
                built = c.call("build_package", {"snapshot_id": published["snapshot_id"],
                               "target": "linux-x86_64", "optimize": level == 3})
                yield level, published["snapshot_id"], row["implHash"], built
    finally:
        shutdown_suite_daemons()


def link(args, bundle, files, level, built):
    symbol = built["exports"][INTERFACE]
    require(re.fullmatch(r"llmlang_source_[0-9a-f]{64}", symbol), "unexpected native symbol")
    names = json.dumps([p.relative_to(bundle).as_posix() for p in files])[1:-1]
    source = args.output / f"prepared-exporter-O{level}.rs"
    host = (args.output / SUPPORT / "v24_spg_export_io.rs").read_bytes()
    # MCP supplies the authored implementation. Keep the existing host adapter bytes.
    source.write_bytes(f'#![allow(dead_code)]\nconst FILES: &[&str] = &[{names}];\n'
                       f'const FILE_BOUND: u64 = {FILE_BOUND};\n'.encode() + host
                       + f'\nfn lower_command_entry(input: &[u8]) -> Vec<u8> {{ authored::{symbol}(input) }}\n'.encode())
    output = source.with_suffix("")
    env = os.environ | {"LD_LIBRARY_PATH": str(args.crypto.parent)}
    command(args.rustc, "--edition=2021", "-C", f"opt-level={level}",
            "--extern", f"authored={built['artifact']}", "-C", f"link-arg={args.crypto}",
            source, "-o", output, env=env)
    mapped = command("/usr/bin/ldd", output, env=env).stdout.decode()
    matches = re.findall(r"^\s*libcrypto\.so\.3\s*=>\s*(\S+)", mapped, flags=re.M)
    require(len(matches) == 1 and Path(matches[0]).resolve() == args.crypto,
            "exporter did not load the pinned C SHA provider")
    return output, env


def exercise(binary, bundle, environment, expected):
    def invoke(impl, contract, signature, *, snapshot=SNAPSHOT, name=PACKAGE, status=0):
        result = command(binary, "bundle-fields", bundle, snapshot, name, impl, contract, signature,
                         status=status, env=environment)
        require(not result.stderr and (status == 0 or not result.stdout), "unexpected exporter output")
        return result.stdout

    frames = {}
    for impl, row in sorted(expected.items()):
        frame = invoke(impl, row[2].decode(), row[3].decode())
        require(tuple(split_fields(frame)) == row, f"{impl}: decoded fields differ from canonical rows")
        frames[impl] = frame
    entry = BINDINGS[PACKAGE + ".main"]
    _, _, contract, signature, *_ = expected[entry]
    selectors = (entry, contract.decode(), signature.decode())
    refusals = [
        (("0" * 64, *selectors[1:]), {}),
        ((selectors[0], "0" * 64, selectors[2]), {}),
        ((*selectors[:2], "0" * 64), {}),
        (selectors, {"snapshot": "0" * 64}),
        (selectors, {"name": "bootstrap_scalar"}),
    ]
    for terms, kwargs in refusals:
        invoke(*terms, **kwargs, status=1)
    mutations = (f"{PACKAGE}/functions.dump", f"{PACKAGE}/functions.index.json",
                 f"{PACKAGE}/function_signatures.index.json", f"{PACKAGE}/bindings.dump",
                 f"{PACKAGE}/package.json", "stdlib/functions.dump", "syscalls/manifest.json",
                 "stage0-bundle.json")
    def refuse_changed_file(relative, change):
        path = bundle / relative
        before = path.read_bytes()
        changed = change(before)
        require(changed != before, f"{relative}: mutation did not change bytes")
        try:
            path.write_bytes(changed)
            invoke(*selectors, status=1)
        finally:
            path.write_bytes(before)

    for relative in mutations:
        refuse_changed_file(relative, lambda data: data[:-1] + bytes((data[-1] ^ 1,)))
    # This source token appears as a literal run in the compressed function dump.
    source_literal = b"project-call"
    require(expected[entry][1].count(source_literal) == 1, "wrong source mutation anchor")

    def change_source(data):
        require(data.count(source_literal) == 1, "wrong compressed source mutation anchor")
        return data.replace(source_literal, b"project-fail", 1)

    refuse_changed_file(f"{PACKAGE}/functions.dump", change_source)
    largest = max(frames, key=lambda impl: len(frames[impl]))
    return {
        "frame_set_sha256": sha256(b"".join(frames.values())).hexdigest(),
        "largest_frame": {"implementation": largest, "bytes": len(frames[largest]),
                          "sha256": sha256(frames[largest]).hexdigest()},
        "frames": {key: sha256(frame).hexdigest() for key, frame in frames.items()},
        "refusals": len(refusals) + len(mutations) + 1,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "output", "server", "rustc", "crypto"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    parser.add_argument("--crypto-sha256", required=True)
    args = parser.parse_args()
    args.server, args.rustc = map(executable, (args.server, args.rustc))
    args.crypto = args.crypto.resolve(strict=True)
    require(digest(args.crypto) == args.crypto_sha256, "wrong C SHA provider")
    args.output = args.output.resolve()
    args.output.mkdir()
    bundle, files = prepare(args.checkout.resolve(strict=True), args.output)
    pin = authority(files)
    require(pin == AUTHORITY, "wrong renamed package file authority")
    body = profile(args.output, pin)
    expected = references(bundle / PACKAGE)
    results = {}
    for level, snapshot, implementation, built in publish(args, bundle, body):
        binary, environment = link(args, bundle, files, level, built)
        results[f"O{level}"] = exercise(binary, bundle, environment, expected) | {
            "elf_sha256": digest(binary), "package_snapshot": snapshot, "implementation": implementation,
            "authored_archive_sha256": digest(Path(built["artifact"])),
        }
        require(results[f"O{level}"]["frame_set_sha256"] == FRAME_SET, "wrong ordered exported frame set")
        print(f"O{level}: {len(expected)} byte-exact rows, {results[f'O{level}']['refusals']} refusals", flush=True)
    require(results["O0"]["frames"] == results["O3"]["frames"], "optimization changed exported fields")
    report = {"source": SOURCE, "tree": TREE, "package": PACKAGE, "snapshot": SNAPSHOT, "bindings": BINDINGS,
              "dependencies": DEPENDENCIES, "authority_sha256": pin,
              "inventory": {str(path.relative_to(bundle)): digest(path) for path in files},
              "authored_body_sha256": sha256(body.encode()).hexdigest(),
              "server_sha256": digest(args.server), "rustc_sha256": digest(args.rustc),
              "host_sha256": args.crypto_sha256, "levels": results}
    (args.output / "renamed-export.json").write_text(json.dumps(report, indent=2) + "\n")
    print(args.output / "renamed-export.json")


if __name__ == "__main__":
    main()
