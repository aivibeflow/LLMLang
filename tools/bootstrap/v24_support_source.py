"""Authenticate the v24 bootstrap support sources and publish a canonical SPG carrier."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import shutil
import sys
from unittest.mock import patch

from bootstrap import v24_own_package as own
from bootstrap_conformance import BootstrapError, Run, digest, executable, require


PACKAGE = "bootstrap_v24_support_source"
SOURCE_PATH = Path("tools/bootstrap/v24-support-source")
PINS = {
    "scanner": "efe877639c06f957827684d5d0ab3110f14ae568050562bf69a940fa8fc99767",
    "full-lexer": "db21fdfbf9f1016ace549faba1be63648d2ca160d1d55de3484ffc2090c1aef0",
    "package-launcher": "5c64a6514ad5a697d5d980aaaaeae6c584897975438adf3d47408001840fa009",
}
SIGNATURE = "() -> ByteSlice"
SPG_SNAPSHOT = "fe8740b28396d822736650267aff0ef1cfecbc59326605f598016cf5d3188594"
SPG_RECEIPT = "c596b84af60f2d5bfe2f568a572d4fa5e78baeae3cf1a8d078a4938e89f096c6"
SERVER_PIN = "813d867011f66b741a29411ab0f15c0052405b38914914e7942468f494d9c4a9"


def load(checkout):
    sources = {role: (checkout / SOURCE_PATH / f"{role}.ll").read_bytes() for role in PINS}
    for role, raw in sources.items():
        require(sha256(raw).hexdigest() == PINS[role], f"{role}: support source does not match its pin")
    return sources


def carrier_body(source):
    # Escape every byte, including quotes and newlines, to pin the exact payload.
    literal = "".join(f"\\x{value:02x}" for value in source)
    return f'{{ &b"{literal}"[..] }}'


def publish(args):
    sources = load(args.checkout)
    command, z3 = map(executable, (args.server, args.z3))
    require(digest(command) == SERVER_PIN, "wrong SPG publication tool")
    require(digest(z3) == own.PINS["z3"], "wrong SPG publication solver")
    root = args.output.resolve()
    require(not root.is_relative_to(args.checkout.resolve()), "publication output must be outside the checkout")
    run = Run(root, root)
    run.environment["Z3"] = str(z3)
    sys.path.insert(0, str(args.checkout / "draft/build/server/tests"))
    from mcp_e2e import apply_request, local, scope, server, shutdown_suite_daemons

    carriers = {role: carrier_body(source) for role, source in sources.items()}
    with patch.dict("os.environ", run.environment, clear=True):
        try:
            with server(command, root / "catalog") as client:
                dependencies = {name: client.call("import_package", {"path": str((args.bundle / name).resolve())})
                                for name in own.DEPENDENCIES}
                require({name: item["snapshot_id"] for name, item in dependencies.items()} == own.DEPENDENCIES,
                        "wrong source carrier dependency snapshots")
                workspace = client.call("create_package", {"name": PACKAGE, "language_version": "2.5.8.1.1"})
                operations = [
                    {"op": "set_version", "version": "1", "expected_version": None},
                    {"op": "put_contract", "id": "plain", "rules": []},
                    *({"op": "pin_dependency", "name": name, "version": dependencies[name]["version"],
                       "expected_version": None} for name in ("builtin", "stdlib")),
                    *({"op": "put_function", "id": role.replace("-", "_"), "signature": SIGNATURE,
                       "canonical_body": body, "provided_contract": local("plain")}
                      for role, body in carriers.items()),
                    {"op": "put_function", "id": "main", "signature": "(args: LaunchArgs) -> ExitStatus",
                     "canonical_body": "{ 0 }", "provided_contract": local("plain"), "arch": "x86_64", "os": "linux"},
                    {"op": "put_interface", "id": "entry", "name": f"{PACKAGE}.main",
                     "public_contract": local("plain")},
                    {"op": "bind", "interface": local("entry"), "implementation": local("main"),
                     "expected_implementation": None, "arch": "x86_64", "os": "linux"},
                ]
                workspace = client.call("apply_change_set", apply_request(workspace["workspace_id"],
                                        workspace["revision"], "publish-support-sources", operations))
                result = client.call("commit_workspace", scope(workspace))
                package_path = Path(result["package_path"])
                shutil.copytree(package_path, root / "package")
        finally:
            shutdown_suite_daemons()

    package_path = root / "package"
    rows = {row["implHash"]: row for row in json.loads((package_path / "functions.json").read_bytes())}
    require(len(rows) == 4, "unexpected source carrier function inventory")
    identities = {}
    for role, body in carriers.items():
        impl = workspace["identities"][role.replace("-", "_")]
        row = rows[impl]
        require(row["canonicalBody"] == body, f"{role}: published carrier differs from verified support source")
        identities[role] = {"implementation": impl, "signature": row["functionSignatureHash"],
                            "source_sha256": PINS[role]}
    manifest = {"package": PACKAGE, "snapshot": result["snapshot_id"], "sources": identities,
                "spg_files": {path.name: digest(path) for path in sorted(package_path.iterdir())}}
    encoded = (json.dumps(manifest, indent=2, sort_keys=True) + "\n").encode()
    require(manifest["snapshot"] == SPG_SNAPSHOT and sha256(encoded).hexdigest() == SPG_RECEIPT,
            "published SPG source carrier differs from its pins")
    receipt = root / "support-sources.json"
    receipt.write_bytes(encoded)
    return receipt


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "bundle", "server", "z3", "output"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    try:
        print(publish(parser.parse_args()))
    except (BootstrapError, OSError, ValueError, KeyError, TypeError, AssertionError) as error:
        print(error, file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
