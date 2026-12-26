"""Prepare the supported capacity-128 PC99 profile with PCID disabled for TCG."""

from pathlib import Path
import json
import runpy
import sys
import tarfile

HERE = Path(__file__).resolve().parent
PREV = HERE.parent / "OS-02-ALLOC-01"
sys.path.insert(0, str(PREV))
from prepare import BUILD, PAIR, RT, digest, load
from run import compile_guest, execute, pair

FLAGS = ["-DKernelFastpath=OFF", "-DKernelMaxNumBootinfoUntypedCaps=128",
         "-DKernelSupportPCID=OFF", "-DLibSel4UseThreadLocals=OFF",
         "-DCMAKE_EXPORT_COMPILE_COMMANDS=ON"]


def prepare(src, tools, root):
    prior = load(BUILD / "evidence.json")
    assert digest(src) == prior["source_archive_sha256"]
    helper = runpy.run_path(str(BUILD / "check.py"))
    cmd, env, versions = helper["tools"](tools)
    for name, entry in prior["tools"].items():
        assert versions[name]["sha256"] == entry["sha256"]
    root.mkdir()
    with tarfile.open(src) as tar:
        tar.extractall(root, filter="data")
    source = root / ("seL4-" + prior["upstream_kernel_revision"])
    build = root / "build"
    execute([cmd["cmake"], "-S", source, "-B", build, "-G", "Ninja",
             "-C", source / "configs/X64_verified.cmake", *FLAGS,
             f"-DCMAKE_C_FLAGS=-ffile-prefix-map={root}=/rt38-fixture"], root, env)
    config = build / "gen_config/kernel/gen_config.json"
    old = load(PAIR / "raw-observation.json")["configs"]["128"]
    actual = load(config)
    assert actual == old | {"SUPPORT_PCID": False}, {
        k: (val, actual.get(k)) for k, val in old.items() if actual.get(k) != val}
    execute([cmd["ninja"], "-C", build, "-j2", "kernel.elf",
             "cmake_object_order_depends_target_sel4"], root, env)
    result = dict(archive=digest(src), kernel=digest(build / "kernel.elf"),
                  config=digest(config), tools=versions)
    for count in (32, 10000):
        out = root / str(count)
        out.mkdir()
        result[str(count)] = digest(compile_guest(root, out, count))
    (root / "build.json").write_text(json.dumps(result, indent=2))
    print(json.dumps({k: v for k, v in result.items() if k != "tools"}))


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("requires assertions")
    prepare(*(Path(arg).resolve() for arg in sys.argv[1:]))
