"""Author and cold-replay the reviewed Linux I/O packages with the current MCP daemon."""

import argparse
import hashlib
import json
from pathlib import Path
import shutil
import sys
from tempfile import TemporaryDirectory


ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))

from mcp_e2e import local, scope
from unified_cycle_e2e import publish
from unified_duplicates_e2e import create, session
from unified_named_syscall_e2e import BODY, SIGNATURE, TARGET, WRAPPERS
from unified_size_spelling_e2e import apply, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package


REVIEW = ROOT / "draft/reports/implementation-073-075-linux-transfer-review.json"
PLAIN = {"op": "put_contract", "id": "plain", "rules": []}
OPERANDS = {
    "read": (0, "fd, buf, count"),
    "write": (1, "fd, buf, count"),
    "open": (2, "path, flags, mode"),
    "close": (3, "fd"),
    "fcntl": (72, "fd, cmd, arg"),
    "openat": (257, "dfd, path, flags, mode"),
}
HISTORY_FILES = {"verification_runs.dump", "verification_runs.index.pb"}


def require(condition, message):
    """Stop output staging when the replay no longer matches the reviewed inputs."""
    if not condition:
        raise ValueError(message)


def linux_function(package, name, signature, source):
    """Scope the implementation and selected binding together."""
    operations = public_function(package, name, signature, source)
    operations[0] |= TARGET
    operations[-1] |= TARGET
    return operations


def author_builtin(client, reviewed):
    """Recreate the exact reviewed builtin publication through ordinary authoring."""
    operations = [PLAIN, *linux_function("builtin", "syscall", SIGNATURE, BODY)]
    for name, signature in WRAPPERS:
        source = f"{{ builtin__{name}() }}"
        if name == "trap":
            operations.extend(public_function("builtin", name, signature, source))
        else:
            operations.extend(linux_function("builtin", name, signature, source))
    staged = apply(client, create(client, "builtin"), "author-builtin", operations)
    result = publish(client, staged)
    require(result["version_hash"] == reviewed["selected_builtin_version"]
            and staged["identities"]["syscall"] == reviewed["selected_builtin_implementation"]
            and result["imports"] == {}, "authored builtin differs from the reviewed publication")
    return result


def author_syscalls(client, builtin, review):
    """Publish the six reviewed bodies after replaying their exact conditional premises."""
    staged = apply(client, create(client, "syscalls"), "retain-builtin", [
        PLAIN,
        {"op": "put_import", "library": "builtin", "type": "native_package", "version": builtin["version_hash"]},
        {"op": "put_interface", "id": "raw", "name": "builtin.syscall",
         "signature": SIGNATURE, "public_contract": local("plain")},
    ])
    transfers = {name: row["unified_candidate"] for name, row in review["transfers"].items()}
    reviewed = transfers | review["descriptors"]
    require(set(reviewed) == set(OPERANDS), "reviewed Linux operation membership differs")
    operations = [PLAIN]
    for name, (number, args) in OPERANDS.items():
        operations.extend(linux_function(
            "syscalls", name, reviewed[name]["signature"], f"{{ builtin::syscall({number}, {args}) }}",
        ))
    staged = apply(client, staged, "author-syscalls", operations)
    checked = client.call("verify_workspace", scope(staged))["report"]
    require(checked["ok"] and checked["report"]["status"] == "ASSUMPTIONS_RECORDED",
            "the Linux syscall wrappers require their recorded primitive assumptions")
    evidence = checked["report"]["ordinary_transfers"]
    identities = {}
    for name in OPERANDS:
        implementation = staged["identities"][name]
        checked_call = evidence[implementation]
        correspondence = checked_call["correspondence"]
        catalog = review["proposed_catalog" if name in transfers else "descriptor_catalog"]["digest"]
        require(checked_call["status"] == "CONDITIONAL"
                and correspondence["catalog_digest"] == catalog
                and correspondence["reviewed_implementation_hash"] == reviewed[name]["implementation_hash"],
                f"{name}: missing exact conditional correspondence")
        identities[name] = {
            "status": checked_call["status"],
            "implementation_hash": implementation,
            "interface_hash": staged["identities"][f"{name}_api"],
            "obligation_hash": checked_call["obligation_hash"],
            "primitive_contract_hash": checked_call["primitive_contract_hash"],
            "query_hash": checked_call["query_hash"],
        }
    return publish(client, staged), identities


def build(client, publication, optimize, expected=None):
    """Use exact publication and native build pins for one optimization level."""
    args = {
        "package_name": publication["package_name"], "target": "linux-x86_64", "optimize": optimize,
        "expected_version_hash": publication["version_hash"], "expected_imports": publication["imports"],
    }
    if expected is not None:
        args["expected_build_inputs"] = expected
    return client.call("build_package", args)


def archive_files(path):
    """Hash the complete archive file set for independent authoring comparison."""
    return {
        p.relative_to(path).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest()
        for p in sorted(path.rglob("*")) if p.is_file()
    }


def author(server, state, store, archives, review):
    """Author both packages and return the selected identities and build inputs."""
    with session(server, state, store) as client:
        builtin = author_builtin(client, review["descriptor_catalog"])
        syscalls, implementations = author_syscalls(client, builtin, review)
        publications = {}
        history = {}
        for package in (builtin, syscalls):
            name = package["package_name"]
            archive = archives / name
            shutil.copytree(package["package_path"], archive)
            receipts = {level: build(client, package, level == "O3")["build_inputs"] for level in ("O0", "O3")}
            files = archive_files(archive)
            history[name] = {filename: files.pop(filename) for filename in sorted(HISTORY_FILES)}
            publications[name] = {
                "package_name": name, "version_hash": package["version_hash"], "imports": package["imports"],
                "archive_files": files, "build_inputs": receipts,
            }
        return {"publications": publications, "syscall_implementations": implementations}, history


def replay(server, state, store, paths, receipt):
    """Import the generated bytes into an empty catalog and replay every native receipt."""
    with session(server, state, store) as client:
        require(client.call("inspect_spg", {})["packages"] == [], "cold catalog already contains a publication")
        refused = client.call("import_package", {"path": str(paths["syscalls"])}, succeeds=False)
        require(refused["code"] == "MissingDependency", "cold syscall import accepted a missing builtin")
        for name in ("builtin", "syscalls"):
            publication = receipt["publications"][name]
            restored = client.call("import_package", {"path": str(paths[name])})
            require(all(restored[key] == publication[key] for key in ("version_hash", "imports")),
                    f"{name}: cold import changed publication inputs")
            for level, recorded in publication["build_inputs"].items():
                built = build(client, publication, level == "O3", recorded)
                require(built["build_inputs"] == recorded, f"{name}: cold {level} receipt changed")


def regenerate(server, output):
    """Compare publication bytes and replay receipts before exposing the generated archives."""
    review = json.loads(REVIEW.read_text(encoding="utf-8"))
    require(review["target"] == "linux-x86_64", "reviewed Linux target differs")
    require(not output.exists(), f"output already exists: {output}")
    with TemporaryDirectory(dir=output.parent, prefix=".linux-io-") as directory:
        work = Path(directory)
        generated = work / "generated"
        first, file_history = author(server, work / "file-author", "file", generated / "packages", review)
        second, sqlite_history = author(server, work / "sqlite-author", "sqlite", work / "second-packages", review)
        require(first == second, "File and SQLite authoring produced different publication content or build inputs")
        restored = {}
        for name in first["publications"]:
            archive = generated / "packages" / name
            restored[name] = clean_git_package(work / f"{name}-git", {
                "package_name": name, "package_path": archive,
            })
            require(archive_files(restored[name]) == archive_files(archive), f"{name}: Git changed package bytes")
        for store in ("file", "sqlite"):
            replay(server, work / f"{store}-cold", store, restored, first)
        first["schema"] = "llmlang-linux-io-regeneration/v1"
        first["target"] = TARGET
        first["review_sha256"] = hashlib.sha256(REVIEW.read_bytes()).hexdigest()
        first["recipe_sha256"] = hashlib.sha256(Path(__file__).read_bytes()).hexdigest()
        first["server_sha256"] = hashlib.sha256(server.read_bytes()).hexdigest()
        first["archive_authoring_history"] = {"file": file_history, "sqlite": sqlite_history}
        (generated / "replay.json").write_text(json.dumps(first, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        generated.rename(output)
    for name, publication in first["publications"].items():
        print(f"{name} {publication['version_hash']}")
    print(f"Restored File and SQLite build receipts from clean Git. Output {output}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path, help="current llmlang-server built with unified-conformance")
    parser.add_argument("output", type=Path, help="new directory for the reviewed Linux archives and receipts")
    args = parser.parse_args()
    regenerate(args.server.resolve(strict=True), args.output.resolve())
