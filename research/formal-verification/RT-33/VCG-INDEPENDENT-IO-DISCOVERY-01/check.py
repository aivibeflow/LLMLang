"""Compare one maintained libc profile under restricted and managed discovery."""

import argparse
import json
import os
from pathlib import Path
import runpy
import shutil
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
BASELINE = "392073a00dc38b816ed86e3ba59c2dc0d38447de"
ARCHIVE = HERE.parent / "VCG-MANDATORY-INDEPENDENT-IO-01"
NATIVE_TOOLS = ("sh", "bash", "git", "cc", "gcc", "as", "ld", "ar", "ranlib",
                "nm", "objcopy", "strip", "readelf")
EXCLUDED = ("dotnet", "boogie", "java", "javac", "why3")


def observe(profile, root, server_bin, discovery, prior):
    """Run the original fixture, observing rather than changing tool replies."""
    from mcp_e2e import TestSession, server, shutdown_suite_daemons
    from libc_fixtures import load_libc
    import libc_io_target

    source = prior["maintainer_body"](Path(libc_io_target.__file__))
    result = {"profiles": {}, "verification": [], "phases": []}
    original = TestSession.call

    def receive(client, method, args, **options):
        reply = original(client, method, args, **options)
        if method == "apply_change_set":
            if any(op.get("canonical_body") == source for op in args["operations"]):
                result["authored_impl"] = reply["identities"]["main"]
        if method == "verify_workspace":
            report = reply["report"]["report"]
            record = {"stage": "leaf" if "authored_impl" in result else "dependencies",
                      "status": report["status"]}
            if report.get("diagnostic"):
                record["diagnostic"] = report["diagnostic"].replace(str(root), "<work>")
            if "primitive_boundaries" in report:
                record["primitives"] = {row["primitive"]: row["status"]
                                        for row in report["primitive_boundaries"]}
            if "syscall_boundaries" in report:
                record["syscalls"] = {
                    row["syscall_contract"]["entry"]["syscall"]: row["status"]
                    for row in report["syscall_boundaries"]
                }
            result["verification"].append(record)
        return reply

    with patch.dict(os.environ, discovery, clear=True), patch.object(TestSession, "call", receive):
        assert all(shutil.which(name) is None for name in EXCLUDED)
        try:
            with server(server_bin, root / "state") as client:
                packages = load_libc(client.call, key="libc-io")
                result["phases"].append("dependencies_loaded")
                published = libc_io_target.author_independent(client, packages)
                snapshot = published["snapshot_id"]
                result["phases"].append("leaf_published")
                result["snapshot"] = snapshot
                reopened = client.call("import_package", {"path": published["package_path"]})
                assert reopened["snapshot_id"] == snapshot
                result["reimport_status"] = reopened["verification_status"]
                for name, optimize in (("O0", False), ("O3", True)):
                    output = client.call("build_package", {"snapshot_id": snapshot, "target": "linux-x86_64",
                                                          "optimize": optimize, "runtime_profile": "independent"})
                    artifact = Path(output["artifact"]).resolve()
                    assert artifact.is_relative_to(root)
                    result["profiles"][name] = {"elf": prior["elf_observation"](artifact),
                                                "cases": prior["standalone_oracle"](output, libc_io_target.run_independent)}
                    artifact.unlink()
        except AssertionError:
            observed_error = any(row["status"] == "ERROR" and
                                 "Boogie was not found" in row.get("diagnostic", "")
                                 for row in result["verification"])
            if profile != "restricted" or not observed_error or "snapshot" in result:
                raise
            result["phases"].append("managed_verifier_refusal")
        finally:
            shutdown_suite_daemons()
    return result


def main():
    """Pin inputs and produce raw comparative observations for both fresh catalogues."""
    parser = argparse.ArgumentParser(description=__doc__)
    for option in ("checkout", "server", "rustc", "z3", "boogie", "dotnet_root"):
        parser.add_argument(option, type=lambda raw: Path(raw).resolve(strict=True))
    args = parser.parse_args()
    pinned = (ARCHIVE / "raw-37.json").read_bytes()
    historical = json.loads(pinned)
    prior = runpy.run_path(ARCHIVE / "check.py")
    tracked = [*prior["WORKFLOWS"], *prior["SUPPORT"],
               *(f"{prior['TESTS']}/{name}" for name in prior["MODULES"]),
               *(f"draft/packages/{name}" for name in prior["PACKAGES"])]
    assert not prior["git"](args.checkout, "diff", "--name-only", BASELINE, "--", *tracked)
    assert not prior["git"](args.checkout, "diff", "--name-only", historical["baseline"], BASELINE, "--", *tracked)
    tools = {name: prior["file_hash"](path) for name, path in {
        "server": args.server, "boogie": args.boogie, "dotnet": args.dotnet_root / "dotnet",
        "z3": args.z3, "rustc": args.rustc,
    }.items()}
    assert all(tools[name] == digest for name, digest in historical["tool_sha256"].items())
    sys.path.insert(0, str(args.checkout / prior["TESTS"]))
    commands = {name: Path(shutil.which(name)).resolve(strict=True) for name in NATIVE_TOOLS}
    receipt = {"baseline": BASELINE, "managed_archive_sha256": prior["digest"](pinned),
               "tools_sha256": tools, "path_tools_sha256": {
                   name: prior["file_hash"](path) for name, path in commands.items()
               }, "observations": {}}
    for mode in ("restricted", "managed"):
        with TemporaryDirectory(prefix=f"llmlang-io-{mode}-") as temporary:
            root = Path(temporary)
            path = root / "path"
            path.mkdir()
            for name, command in commands.items():
                (path / name).symlink_to(command)
            scratch = root / "scratch"
            scratch.mkdir()
            discovery = {"PATH": str(path), "TMPDIR": str(scratch), "LC_ALL": "C", "Z3": str(args.z3),
                         "RUSTC": str(args.rustc)}
            if mode == "managed":
                discovery.update(BOOGIE=str(args.boogie), DOTNET_ROOT=str(args.dotnet_root))
            receipt["observations"][mode] = observe(mode, root, args.server, discovery, prior)
    managed = receipt["observations"]["managed"]
    assert managed["authored_impl"] == historical["observations"]["authored"]["implementation"]
    assert managed["verification"][-1]["status"] == historical["observations"]["verification"]["status"]
    for key in managed["profiles"]:
        current = managed["profiles"][key]
        archived = historical["optimizations"][key]
        assert current["elf"]["text_sha256"] == archived["elf"]["text_sha256"]
        assert current["cases"] == archived["cases"]
    print(json.dumps(receipt, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
