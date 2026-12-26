"""Cold checks of regenerated ADR-076 indexes over the real selected publications."""
import json
from pathlib import Path
import shutil
import sys
from tempfile import TemporaryDirectory

from unified_active_options import consumer, discover, native, scope, session, FIRST, OPEN_STDLIB, LINUX
from unified_parameter_discovery import exact, TOOL
from rebuild_function_features import INDEX, hashes, snapshot, rebuild


def controls(binary, generated, libm, linux):
    with TemporaryDirectory() as tmp:
        work = Path(tmp)
        try:
            rebuild(binary, [(libm, "0" * 64)], work / "wrong")
        except ValueError as error:
            assert "selection mismatch" in str(error) and not (work / "wrong").exists()
        else:
            raise AssertionError("wrong publication pin accepted")

        damaged = work / "damaged"
        shutil.copytree(libm, damaged)
        (damaged / INDEX).unlink(missing_ok=True)
        # The optional projection cannot stand in for a table index.
        table = damaged / "functions.index.pb"
        table.write_bytes(table.read_bytes()[:-1])
        for store in ("file", "sqlite"):
            with session(binary, work / store, store) as c:
                for source, name in ((libm, "libm"), (linux / "stdlib", "stdlib")):
                    original = source / INDEX
                    if original.exists() and original.read_bytes() != (generated / name / INDEX).read_bytes():
                        failure = c.call("import_package", dict(path=str(source)), succeeds=False)
                        assert "function feature index" in failure["message"], failure
                failure = c.call("import_package", dict(path=str(damaged)), succeeds=False)
                assert failure["code"] == "ValidationFailed" and "Protobuf" in failure["message"]
                assert c.call("inspect_spg", {})["packages"] == []


def replay(binary, generated, libm, linux):
    controls(binary, generated, libm, linux)
    report = json.loads((generated / "report.json").read_text())
    baseline = None
    with TemporaryDirectory() as tmp:
        work = Path(tmp)
        for store in ("file", "sqlite"):
            state = work / store
            with session(binary, state, store) as c:
                packages = []
                for name in ("libm", "builtin", "syscalls", "stdlib"):
                    source = libm if name == "libm" else linux / name
                    staged = work / (store + "-" + name)
                    shutil.copytree(source, staged)
                    index = staged / INDEX
                    data = (generated / name / INDEX).read_bytes()
                    for wrong in (data + b"corrupt", (generated / ("libm" if name != "libm" else "stdlib") / INDEX).read_bytes()):
                        index.write_bytes(wrong)
                        error = c.call("import_package", dict(path=str(staged)), succeeds=False)
                        assert "function feature index" in error["message"], error
                    index.write_bytes(data)
                    pub = c.call("import_package", dict(path=str(staged)))
                    packages.append(pub)
                    actual = snapshot(c, state, pub, report[name]["version_hash"], hashes(source))
                    assert actual == (data, report[name])
                assert packages[-1]["version_hash"] == OPEN_STDLIB
                ws = consumer(c, packages)
                selected = discover(c, scope(ws))
                if baseline is not None:
                    assert baseline == selected
                baseline = selected
                rows, first = selected
                assert first["impl_hash"] == FIRST
                live = state / "packages/stdlib/@unified" / INDEX
                original = live.read_bytes()
                try:
                    live.write_bytes(original[:-1])
                    err = c.call(TOOL, dict(scope=scope(ws), target=LINUX, runtime_profile="auto",
                                           parameters=[exact("U8"), exact("ByteSlice")]), succeeds=False)
                    assert "function feature index" in err["message"], err
                finally:
                    live.write_bytes(original)
                for level in (0, 3):
                    native(c, work, level, rows, first)
                    print(store, level, "1603 observations", flush=True)


if __name__ == "__main__":
    replay(*(Path(x).resolve() for x in sys.argv[1:]))
