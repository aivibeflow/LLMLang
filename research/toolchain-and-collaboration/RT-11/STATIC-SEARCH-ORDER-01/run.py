"""Collect ordinary MCP static search-order controls in one isolated series."""
from contextlib import contextmanager
import gzip
from hashlib import sha256
import json
import os
from pathlib import Path
import runpy
import shutil
import signal
import sys
from tempfile import TemporaryDirectory
from time import monotonic_ns

HERE = Path(__file__).resolve().parent
PLAN = json.loads((HERE / "inputs.json").read_bytes())
PRIOR = HERE.parent / "PRIMED-ARCHIVE-WITHDRAWAL-01"
helpers = runpy.run_path(str(PRIOR / "run.py"))
ordinary = helpers["old"]
invoke = ordinary["invoke"]
describe = helpers["describe"]
NAME = "librtprobe.a"


def materialize(root, data):
    source = (PRIOR / "first.json.gz").read_bytes()
    assert sha256(source).hexdigest() == PLAN["packages_sha256"]
    fixture = json.loads(gzip.decompress(source))["authored"]["2"]
    packages = {}
    for role in ("provider", "consumer"):
        directory = root / ("action_" + role) / "2"
        directory.mkdir(parents=True)
        for name, contents in fixture[role + "_files"].items():
            assert Path(name).name == name and name not in (".", "..")
            (directory / name).write_bytes(bytes.fromhex(contents))
        data["package_files"][role] = {p.name: sha256(p.read_bytes()).hexdigest()
                                       for p in directory.iterdir()}
        packages[role] = str(directory)
    return packages


@contextmanager
def launch(root, order, packages, server, rustc, data):
    paths = {key: root / key for key in order}
    paths["local"] = root / "state/native-libraries/linux-x86_64"
    search = os.pathsep.join(str(paths[key]) for key in order)
    entry = dict(root=str(root), search=search, imports=[])
    data["sessions"].append(entry)
    os.environ["LIBRARY_PATH"] = search
    try:
        with ordinary["daemon"](server, rustc, root) as view:
            os.environ.pop("LIBRARY_PATH")
            for directory in paths.values():
                directory.mkdir(parents=True, exist_ok=True)
            for role, path in packages.items():
                result = view[0].call("import_package", {"path": path})
                entry["imports"].append([role, path, result])
                expected = PLAN["provider"] if role == "provider" else PLAN["request"]["snapshot_id"]
                assert result["snapshot_id"] == expected
            yield view, paths
    finally:
        os.environ.pop("LIBRARY_PATH", None)


def provision(root, paths, changes, record):
    for slot, label in changes.items():
        destination = paths[slot] / NAME
        if label == "invalid":
            destination.write_text(PLAN["invalid"])
            continue
        work = root / record["phase"] / slot
        work.mkdir(parents=True)
        source = PLAN["sources"][label]
        archive = helpers["make_archive"](work, "rtprobe", source)
        shutil.copyfile(archive, destination)
        main = work / "oracle.c"
        main.write_text(PLAN["oracle"])
        executable = work / "oracle"
        args = ["cc", "-std=c17", str(main), str(destination), "-o", str(executable)]
        invoke(*args)
        record["direct"][slot] = dict(source=(work / "rtprobe.c").read_text(),
                                      argv=args, result=invoke(executable),
                                      file=describe(destination, True))


def inventory(paths):
    return {key: describe(path / NAME, True) if (path / NAME).is_file() else None
            for key, path in paths.items()}


def build(data, session, order, phase, role, changes):
    view, paths = session
    client, temp, timing, proof = view
    root = temp.parent
    request = PLAN["request"]
    row = dict(order=order, phase=phase, role=role, root=str(root), request=request, direct={})
    data["rows"].append(row)
    start = monotonic_ns()
    provision(root, paths, changes, row)
    row["provision_ns"] = monotonic_ns() - start
    row["before"] = inventory(paths)
    t0, p0 = timing.stat().st_size, proof.stat().st_size
    start = monotonic_ns()
    try:
        raw = row["raw"] = client.client.call_tool("build_package", request)
    finally:
        row["rpc_ns"] = monotonic_ns() - start
        row["timing"] = ordinary["read_log"](timing, t0)
        row["proof"] = ordinary["read_log"](proof, p0)
        row["after"] = inventory(paths)
        folder = root / "state/artifacts"
        row["products"] = {str(p): describe(p, p.suffix == ".h")
                           for p in folder.rglob("*") if p.is_file()}
    row["verdict"] = "refusal" if raw.get("isError") else "delivery"
    result = raw.get("structuredContent")
    if result is None:
        result = json.loads(raw["content"][0]["text"])
    if "artifact" in result:
        row["probe"] = helpers["probe"](result["artifact"])
    return {key: Path(result[key]) for key in ("artifact", "header") if key in result}


def series(root, data, server, rustc):
    packages = materialize(root, data)
    for order in PLAN["orders"]:
        directory = root / order[0]
        layout = {}
        with launch(directory / "warm", order, packages, server, rustc, data) as warm:
            for phase, changes in PLAN["phases"]:
                layout.update(changes)
                left = build(data, warm, order, phase, "warm", changes)
                with launch(directory / phase, order, packages, server, rustc, data) as fresh:
                    right = build(data, fresh, order, phase, "fresh", layout)
                    comparison = {}
                    for key in left.keys() & right.keys():
                        a, b = left[key].read_bytes(), right[key].read_bytes()
                        comparison[key] = a == b
                        if a != b:
                            comparison[key + "_difference"] = [a.hex(), b.hex()]
                    data["comparisons"].append(comparison)


def expired(*_):
    raise TimeoutError("300 second series limit")


def main():
    if not __debug__ or len(sys.argv) != 3:
        raise SystemExit("python3 -B run.py SERVER NEW.json.gz")
    server, output = (Path(arg).resolve() for arg in sys.argv[1:])
    os.environ.pop("LIBRARY_PATH", None)
    start = monotonic_ns()
    data = dict(rows=[], comparisons=[], package_files={}, sessions=[], tools={})
    with output.open("xb") as stream:
        signal.signal(signal.SIGALRM, expired)
        signal.alarm(300)
        try:
            data["revision"] = invoke("git", "rev-parse", "HEAD")
            assert not invoke("git", "status", "--porcelain")
            invoke("git", "merge-base", "--is-ancestor", PLAN["baseline"], "HEAD")
            for revision in (PLAN["build_revision"], PLAN["baseline"], "HEAD"):
                assert invoke("git", "rev-parse", revision + ":draft") == PLAN["draft_tree"]
            invoke("git", "diff", "--exit-code", PLAN["baseline"], "--", str(PRIOR),
                   str(ordinary["HERE"]), str(ordinary["PRIOR"]))
            data["scripts"] = {name: sha256((HERE / name).read_bytes()).hexdigest()
                               for name in ("run.py", "audit.py", "inputs.json", "protocol.md")}
            data["server"] = describe(server)
            assert data["server"]["sha256"] == PLAN["server_sha256"]
            rustc = Path(invoke("rustup", "which", "rustc"))
            for name in ("cc", "ar", "objcopy", "ld", "rustc", "python3"):
                tool = Path(shutil.which(name)).resolve()
                if name == "rustc":
                    assert tool == rustc.resolve()
                data["tools"][name] = dict(path=str(tool), version=invoke(tool, "--version"),
                                           sha256=sha256(tool.read_bytes()).hexdigest())
            with TemporaryDirectory(dir=output.parent) as scratch:
                series(Path(scratch), data, server, rustc)
        except BaseException as error:
            data["failure"] = repr(error)
            raise
        finally:
            signal.alarm(0)
            data["elapsed_ns"] = monotonic_ns() - start
            stream.write(ordinary["serial"](data))


if __name__ == "__main__":
    main()
