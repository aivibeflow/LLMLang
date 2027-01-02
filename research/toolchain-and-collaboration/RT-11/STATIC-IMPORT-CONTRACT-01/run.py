"""Use the prior real MCP harness with a second, statically linked export."""
from pathlib import Path
import json
import runpy
import sys
import tempfile
from time import monotonic_ns

here = Path(__file__).resolve().parent
old = runpy.run_path(str(here.parent / "ORDINARY-COMPILED-ACTION-BOUNDARY-01/run.py"))
prior = runpy.run_path(str(old["PRIOR"]))
from c_import_target import make_archive, binding, declaration, PLAIN, local

server, dest = map(lambda p: Path(p).resolve(), sys.argv[1:])
invoke = old["invoke"]
rustc = Path(invoke("rustup", "which", "rustc"))
base = "d1d19c4e8336fc9198ed859508c5dab35d874704"
assert not invoke("git", "diff", base, "--", "draft", str(old["PRIOR"]),
                  str(here.parent / "ORDINARY-COMPILED-ACTION-BOUNDARY-01"))
fixture = old["FIXTURE"]
assert fixture == json.loads((here / "fixture.json").read_bytes())
del fixture["versions"]["3"]
tools = {tool: invoke(tool, flag) for tool, flag in [
    ("cc", "--version"), ("ar", "--version"), ("ld", "--version"), ("dotnet", "--version"),
    ("boogie", "/version"), ("z3", "--version"), (str(rustc), "-vV")]}
data = dict(base=base, server=old["file_info"](server), compiler=old["file_info"](rustc),
            versions=tools, python=sys.version, rows=[])
original = prior["export"]


def exports(name, package, provided):
    ops = original(name, package, provided)
    if name == "entry":
        ops += [PLAIN, declaration("transform", "transform", "librtprobe.a"),
                *binding("transform", target=True),
                {"op": "put_function", "id": "reenter", "signature": "(value: I32) -> I32",
                 "canonical_body": "{ action_consumer::transform(value) }", "provided_contract": local("plain")},
                *binding("reenter", exported=True)]
    return ops


def verify(client, work, caller, ids, expected):
    return client.call("verify_workspace", prior["scope"](work))


def arm(view, directory, phase, version, role, delta, create):
    client = view[0]
    client.state_dir = directory / "state"
    installed = client.state_dir / "native-libraries/linux-x86_64/librtprobe.a"
    cost = None
    if create:
        start = monotonic_ns()
        archive = make_archive(directory, "rtprobe", f"int transform(int x){{return x+{delta};}}\n")
        cost = monotonic_ns() - start
        client.install_archives(archive)
    row = old["build"](view, data["authored"][version], version, role)
    row.update(phase=phase, archive_ns=cost, archive=old["file_info"](installed),
               mtime=installed.stat().st_mtime_ns, archive_hex=installed.read_bytes().hex(),
               second=invoke(sys.executable, "-c",
                             "import ctypes, sys; print(ctypes.CDLL(sys.argv[1]).llmlang_c_reenter(7))",
                             row["response"]["artifact"]))
    data["rows"].append(row)


def run(root):
    prior.update(export=exports, verify=verify)
    data["authored"] = old["author"](prior, server, rustc, root / "author")
    for subject in data["authored"].values():
        subject["rules"] = old["published_rows"](subject["provider"], ["contract_rules"])
    with old["daemon"](server, rustc, root / "warm") as warm:
        for phase, version, delta in zip(["prime", "edit", "repeat", "replace", "unoptimized"],
                                         "12222", [1, 1, 1, 9, 9], strict=True):
            fixture["build"]["optimize"] = phase != "unoptimized"
            if phase in ("prime", "edit"):
                old["load"](warm[0], data["authored"][version])
            arm(warm, root / "warm", phase, version, "warm", delta, phase in ("prime", "replace"))
            with old["daemon"](server, rustc, root / phase) as fresh:
                old["load"](fresh[0], data["authored"][version])
                arm(fresh, root / phase, phase, version, "fresh", delta, True)
                paths = [Path(row["response"]["artifact"]) for row in data["rows"][-2:]]
                a, b = (path.read_bytes() for path in paths)
                offsets = [i for i, (x, y) in enumerate(zip(a, b)) if x != y]
                data.setdefault("diagnostics", {})[phase] = {
                    "sizes": [len(a), len(b)], "different": len(offsets),
                    "sections": [invoke("readelf", "-SW", path) for path in paths] if a != b else [],
                    "blocks": [[i, a[i:i+160].hex(), b[i:i+160].hex()]
                               for i in sorted({max(0, j // 80 * 80 - 40) for j in offsets})]}
    with old["daemon"](server, rustc, root / "missing") as missing:
        old["load"](missing[0], data["authored"]["2"])
        data["missing"] = missing[0].call("build_package", data["rows"][-1]["request"], succeeds=False)


try:
    with tempfile.TemporaryDirectory(dir=dest.parent) as scratch:
        run(Path(scratch))
except Exception as error:
    data["failure"] = str(error)
    raise
finally:
    dest.write_bytes(old["serial"](data))
