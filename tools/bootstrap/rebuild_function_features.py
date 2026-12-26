"""Reissue only ADR-076 sidecars through fresh ordinary MCP imports.

Pass unified package directories and expected VersionHashes in dependency
order. Run separately for mutually exclusive package selections.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import shutil
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "draft/build/server/tests"))
from bootstrap_stock_launcher_process_e2e import session

INDEX = "function_features.pb"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def hashes(directory):
    files = {}
    for item in directory.rglob("*"):
        require(not item.is_symlink(), f"unexpected package symlink {item}")
        # Checked-in publication directories also carry repository metadata.
        # These two files are outside the SPG and never copied into state.
        if item.parent == directory and item.name in (".gitattributes", "README.md"):
            continue
        if item.is_file() and item != directory / INDEX:
            files[item.relative_to(directory).as_posix()] = sha256(item.read_bytes()).hexdigest()
    require("package.pb" in files and "functions.dump" in files, f"expected unified package {directory}")
    return files


def snapshot(c, state, package, version, files):
    name = package["package_name"]
    require(package["version_hash"] == version, f"selection mismatch for {name}")
    root = state / "packages" / name / "@unified"
    require(hashes(root) == files, f"non-feature files changed for {name}")
    graph = c.call("inspect_spg", dict(package_name=name, mode="raw"))
    require(graph["version_hash"] == version, f"publication changed for {name}")
    table = c.call("inspect_spg", dict(package_name=name, table="function_features"))
    rows = table["tables"]["function_features"]
    pins = sorted(graph["tables"]["functions"])
    require(sorted(row["impl_hash"] for row in rows.values()) == pins, "incomplete feature projection")
    for key, row in rows.items():
        require(key == row["impl_hash"] + ":" + row["analysis_context_digest"], "incorrect feature context")
        direct = row["direct_features"]
        if row["status"] == "complete":
            require(isinstance(direct, list) and all(isinstance(f, str) and f.isascii() for f in direct)
                    and sorted(set(direct)) == direct and not row["diagnostics"], "invalid feature list")
        else:
            require(row["status"] == "incomplete" and direct is None and row["diagnostics"],
                    "invalid incomplete feature summary")
    data = (root / INDEX).read_bytes()
    return data, dict(version_hash=version, imports=package["imports"], implementations=pins,
                      files=files, index_sha256=sha256(data).hexdigest(), rows=rows)


def rebuild(binary, selections, output):
    require(not output.exists(), "use a new directory for generated indexes")
    with TemporaryDirectory() as tmp:
        work = Path(tmp)
        sources = []
        for i, (source, version) in enumerate(selections):
            require(re.fullmatch("[0-9a-f]{64}", version), "expected exact VersionHash")
            require(not output.resolve().is_relative_to(source.resolve()), "output inside package")
            files = hashes(source)
            copy = work / f"input-{i}"
            shutil.copytree(source, copy)
            # Only an explicit regeneration drops this one reconstructible
            # projection from the private copy. Normal imports validate it.
            (copy / INDEX).unlink(missing_ok=True)
            sources.append((copy, version, files))
        baseline = None
        for store in ("file", "sqlite"):
            state = work / store
            issued = {}
            with session(binary, state, store) as c:
                for copy, version, files in sources:
                    package = c.call("import_package", {"path": str(copy)})
                    name = package["package_name"]
                    require(name not in issued, "run once per package selection")
                    issued[name] = snapshot(c, state, package, version, files)
                    print(store, name, version, issued[name][1]["index_sha256"], flush=True)
            if baseline is None:
                baseline = issued
            else:
                require(issued == baseline, "store-dependent derived index or evidence")
        for (source, _), (_, _, files) in zip(selections, sources):
            require(hashes(source) == files, "package changed during replay")
        output.mkdir(parents=True)
        report = {}
        for name, (data, evidence) in baseline.items():
            target = output / name
            target.mkdir()
            (target / INDEX).write_bytes(data)
            report[name] = evidence
        (output / "report.json").write_text(json.dumps(report, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--package", action="append", nargs=2, required=True, metavar=("DIRECTORY","VERSION"))
    args = parser.parse_args()
    rebuild(args.server.resolve(), [(Path(path), pin) for path, pin in args.package], args.output)
